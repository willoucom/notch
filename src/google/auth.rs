//! Google sign-in for a desktop application (spec GML, design "Sign-in"):
//! authorization code with PKCE in the default browser, received on a
//! loopback address, then refresh tokens
//! (<https://developers.google.com/identity/protocols/oauth2/native-app>).

use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use windows::Data::Json::{JsonObject, JsonValueType};
use windows::core::HSTRING;

use super::Service;
use super::http::{Client, Host};
pub(super) use crate::oauth::encode;
use crate::oauth::{CodeError, Pkce, base64url_decode, receive_code};

/// Notch's OAuth client, registered once by its author
/// (`docs/maintainer/gmail-registration.md`), decrypted by `build.rs` (design
/// D6). Empty in a build without the key: Google then refuses the sign-in.
pub const CLIENT_ID: &str = match option_env!("NOTCH_GOOGLE_CLIENT_ID") {
    Some(id) => id,
    None => "",
};
/// Required by Google's token endpoint even for a desktop client. Not
/// confidential: "Desktop apps are public clients and cannot keep secrets
/// confidential" (<https://developers.google.com/identity/protocols/oauth2/native-app>).
const CLIENT_SECRET: &str = match option_env!("NOTCH_GOOGLE_CLIENT_SECRET") {
    Some(secret) => secret,
    None => "",
};
const AUTHORIZE_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_PATH: &str = "/token";

#[derive(Debug)]
pub enum AuthError {
    /// The user declined on Google's page (`access_denied`).
    Declined,
    /// The user's Google Workspace organization blocks Notch (`admin_policy_enforced`).
    AdminPolicy,
    /// The refresh token expired or was revoked (`invalid_grant`).
    InvalidGrant,
    /// No answer from the browser in time.
    TimedOut,
    Failed(String),
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Declined => f.write_str("declined"),
            Self::AdminPolicy => f.write_str("blocked by the organization"),
            Self::InvalidGrant => f.write_str("sign-in expired or revoked"),
            Self::TimedOut => f.write_str("no answer from the browser"),
            Self::Failed(message) => f.write_str(message),
        }
    }
}

pub struct Tokens {
    pub access: String,
    /// Lifetime of the access token.
    pub expires_in: Duration,
    /// Always returned by the code exchange for installed applications.
    pub refresh: Option<String>,
    /// Returned by the code exchange when the `openid` scope is requested.
    pub id_token: Option<String>,
}

/// A signed-in account.
pub struct SignedIn {
    pub address: String,
    pub refresh: String,
    pub tokens: Tokens,
}

/// Signs in to `service` through Google's page in the default browser,
/// exchanges the code and reads the account's address. `login_hint`: the
/// address of the account to sign in again, offered by Google's page. Blocks
/// until the browser comes back to Notch, or `SIGN_IN_WAIT`.
pub fn sign_in(client: &Client, service: &Service, login_hint: Option<&str>) -> Result<SignedIn, AuthError> {
    let Pkce { verifier, challenge, state } = Pkce::new().map_err(AuthError::Failed)?;

    let listener = TcpListener::bind("127.0.0.1:0").map_err(failed)?;
    let port = listener.local_addr().map_err(failed)?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}");
    let mut url = format!(
        "{AUTHORIZE_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&code_challenge={challenge}&code_challenge_method=S256&state={state}",
        encode(CLIENT_ID),
        encode(&redirect_uri),
        encode(service.scopes),
    );
    if let Some(address) = login_hint {
        url.push_str(&format!("&login_hint={}", encode(address)));
    }
    super::open(&url);

    // A Google sign-in is never given up: its port is chosen by Windows.
    let never = AtomicBool::new(false);
    let code = receive_code(&listener, &state, service.name, "google-sign-in-timeout", &never).map_err(|error| match error {
        CodeError::TimedOut => AuthError::TimedOut,
        CodeError::Refused(error) if error == "access_denied" => AuthError::Declined,
        CodeError::Refused(error) if error == "admin_policy_enforced" => AuthError::AdminPolicy,
        error => AuthError::Failed(error.to_string()),
    })?;
    let body = format!(
        "client_id={}&client_secret={}&code={}&code_verifier={verifier}&grant_type=authorization_code&redirect_uri={}",
        encode(CLIENT_ID),
        encode(CLIENT_SECRET),
        encode(&code),
        encode(&redirect_uri),
    );
    let mut tokens = token_request(client, &body)?;
    let refresh = tokens.refresh.take().ok_or_else(|| AuthError::Failed("no refresh token".into()))?;
    let address = (service.address)(client, &tokens)?;
    Ok(SignedIn { address, refresh, tokens })
}

/// The account's address from Gmail (`GET /profile`,
/// <https://developers.google.com/workspace/gmail/api/reference/rest/v1/users/getProfile>).
pub fn gmail_address(client: &Client, tokens: &Tokens) -> Result<String, AuthError> {
    let response = client
        .get(Host::Gmail, "/gmail/v1/users/me/profile", &tokens.access)
        .map_err(|e| AuthError::Failed(e.to_string()))?;
    if response.status != 200 {
        return Err(AuthError::Failed(format!("profile: HTTP {}", response.status)));
    }
    let json = JsonObject::Parse(&HSTRING::from(&response.body)).map_err(|e| AuthError::Failed(e.message()))?;
    Some(string(&json, "emailAddress"))
        .filter(|address| !address.is_empty())
        .ok_or_else(|| AuthError::Failed("profile: no address".into()))
}

/// The account's address from the `email` claim of the ID token (spec GCL,
/// design D2). The token comes straight from Google's token endpoint over
/// HTTPS: its signature is not checked.
pub fn id_token_address(_client: &Client, tokens: &Tokens) -> Result<String, AuthError> {
    tokens.id_token.as_deref().and_then(id_token_email).ok_or_else(|| AuthError::Failed("ID token: no address".into()))
}

/// `email` claim of a JWT: the payload is its second part, in base64url.
fn id_token_email(id_token: &str) -> Option<String> {
    let payload = String::from_utf8(base64url_decode(id_token.split('.').nth(1)?)?).ok()?;
    let json = JsonObject::Parse(&HSTRING::from(payload)).ok()?;
    Some(string(&json, "email")).filter(|address| !address.is_empty())
}

/// A new access token from the kept refresh token.
pub fn refresh(client: &Client, refresh_token: &str) -> Result<Tokens, AuthError> {
    let body = format!(
        "client_id={}&client_secret={}&grant_type=refresh_token&refresh_token={}",
        encode(CLIENT_ID),
        encode(CLIENT_SECRET),
        encode(refresh_token)
    );
    token_request(client, &body)
}

fn token_request(client: &Client, body: &str) -> Result<Tokens, AuthError> {
    let response = client.post_form(Host::OAuth, TOKEN_PATH, body).map_err(|e| AuthError::Failed(e.to_string()))?;
    let json = JsonObject::Parse(&HSTRING::from(&response.body)).map_err(|e| AuthError::Failed(e.message()))?;
    if response.status != 200 {
        let error = string(&json, "error");
        return Err(match error.as_str() {
            "invalid_grant" => AuthError::InvalidGrant,
            "admin_policy_enforced" => AuthError::AdminPolicy,
            _ => AuthError::Failed(format!(
                "HTTP {} {error}: {}",
                response.status,
                string(&json, "error_description")
            )),
        });
    }
    let access = string(&json, "access_token");
    if access.is_empty() {
        return Err(AuthError::Failed("no access token".into()));
    }
    let expires_in = json.GetNamedNumber(&HSTRING::from("expires_in")).unwrap_or(0.0);
    let refresh = Some(string(&json, "refresh_token")).filter(|token| !token.is_empty());
    let id_token = Some(string(&json, "id_token")).filter(|token| !token.is_empty());
    Ok(Tokens { access, expires_in: Duration::from_secs(expires_in as u64), refresh, id_token })
}

fn string(object: &JsonObject, name: &str) -> String {
    match object.GetNamedValue(&HSTRING::from(name)) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::String) => {
            value.GetString().map(|s| s.to_string()).unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn failed(error: impl std::fmt::Display) -> AuthError {
    AuthError::Failed(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::base64url;

    #[test]
    fn address_from_id_token() {
        // GCL design D2: the `email` claim of the payload, the signature unread.
        let payload = base64url(br#"{"iss":"https://accounts.google.com","email":"ada@example.com"}"#);
        assert_eq!(id_token_email(&format!("e30.{payload}.c2ln")).as_deref(), Some("ada@example.com"));
        assert_eq!(id_token_email(&format!("e30.{}.c2ln", base64url(b"{}"))), None);
        assert_eq!(id_token_email("not a token"), None);
    }
}
