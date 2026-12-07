//! Google sign-in for a desktop application (spec GML, design "Sign-in"):
//! authorization code with PKCE in the default browser, received on a
//! loopback address, then refresh tokens
//! (<https://developers.google.com/identity/protocols/oauth2/native-app>).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Data::Json::{JsonObject, JsonValueType};
use windows::Win32::Security::Cryptography::{
    BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, BCryptHash,
};
use windows::core::HSTRING;

use super::Service;
use super::http::{Client, Host};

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
/// How long the browser sign-in is waited for.
const SIGN_IN_WAIT: Duration = Duration::from_secs(5 * 60);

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
    let verifier = base64url(&random::<32>()?);
    let challenge = base64url(&sha256(verifier.as_bytes())?);
    let state = base64url(&random::<16>()?);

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

    let code = receive_code(&listener, &state, service.name)?;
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

/// Waits for the browser's redirect with the matching `state`, answers it
/// with a short page naming the service, and returns the code.
fn receive_code(listener: &TcpListener, state: &str, name: &str) -> Result<String, AuthError> {
    let deadline = Instant::now() + SIGN_IN_WAIT;
    // `accept` has no timeout: a short-lived thread wakes it up at the
    // deadline, unless the sign-in ends first (the sender is dropped).
    let (stop, stopped) = mpsc::channel::<()>();
    let address = listener.local_addr().map_err(failed)?;
    std::thread::Builder::new()
        .name("google-sign-in-timeout".into())
        .spawn(move || {
            if let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(SIGN_IN_WAIT) {
                let _ = TcpStream::connect(address);
            }
        })
        .map_err(failed)?;
    let result = loop {
        let (mut stream, _) = listener.accept().map_err(failed)?;
        if Instant::now() >= deadline {
            break Err(AuthError::TimedOut);
        }
        let Some(query) = read_query(&mut stream) else { continue };
        let value = |name: &str| parameter(&query, name);
        if value("state").as_deref() != Some(state) {
            continue;
        }
        let result = match (value("code"), value("error")) {
            (Some(code), _) => Ok(code),
            (None, Some(error)) if error == "access_denied" => Err(AuthError::Declined),
            (None, Some(error)) if error == "admin_policy_enforced" => Err(AuthError::AdminPolicy),
            (None, error) => Err(AuthError::Failed(error.unwrap_or_else(|| "no code".into()))),
        };
        let page = match result {
            Ok(_) => format!("Notch is signed in to {name}. You can close this tab and go back to Notch."),
            Err(_) => format!("Notch could not sign in to {name}. You can close this tab."),
        };
        answer(&mut stream, &page);
        break result;
    };
    drop(stop);
    result
}

/// Query string of the request line `GET /?… HTTP/1.1`.
fn read_query(stream: &mut TcpStream) -> Option<String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut request = Vec::new();
    let mut buffer = [0u8; 2048];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 16 * 1024 {
        let read = stream.read(&mut buffer).ok().filter(|read| *read > 0)?;
        request.extend_from_slice(&buffer[..read]);
    }
    let text = String::from_utf8(request).ok()?;
    let target = text.lines().next()?.strip_prefix("GET ")?.split(' ').next()?;
    Some(target.split_once('?').map(|(_, query)| query.to_string()).unwrap_or_default())
}

fn answer(stream: &mut TcpStream, message: &str) {
    let page = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Notch</title></head><body><p>{message}</p></body></html>");
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = stream.write_all(response.as_bytes());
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

fn random<const N: usize>() -> Result<[u8; N], AuthError> {
    let mut bytes = [0u8; N];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(failed)?;
    Ok(bytes)
}

fn sha256(data: &[u8]) -> Result<[u8; 32], AuthError> {
    let mut hash = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash) }.ok().map_err(failed)?;
    Ok(hash)
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding (RFC 4648, section 5), as PKCE requires.
fn base64url(data: &[u8]) -> String {
    let mut text = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let bits = chunk.iter().enumerate().fold(0u32, |bits, (i, byte)| bits | u32::from(*byte) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            text.push(ALPHABET[(bits >> (18 - 6 * i) & 0x3F) as usize] as char);
        }
    }
    text
}

/// Decodes base64url with or without padding; `None` on any other character.
fn base64url_decode(text: &str) -> Option<Vec<u8>> {
    let mut data = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut count) = (0u32, 0u32);
    for byte in text.trim_end_matches('=').bytes() {
        let value = ALPHABET.iter().position(|c| *c == byte)? as u32;
        bits = bits << 6 | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            data.push((bits >> count) as u8);
        }
    }
    Some(data)
}

/// Percent-encoding of a query value: everything but the unreserved characters.
pub(super) fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Decoded value of `name` in a query string.
fn parameter(query: &str, name: &str) -> Option<String> {
    let raw = query.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))?;
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
                decoded.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                decoded.push(b' ');
                i += 1;
            }
            byte => {
                decoded.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_without_padding() {
        // RFC 4648, section 10, in the URL-safe alphabet.
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64url(&[0xFB, 0xFF]), "-_8");
    }

    #[test]
    fn base64url_round_trip() {
        for data in [&b"f"[..], b"fo", b"foo", b"foobar", &[0xFB, 0xFF]] {
            assert_eq!(base64url_decode(&base64url(data)).as_deref(), Some(data));
        }
        assert_eq!(base64url_decode("Zm8="), Some(b"fo".to_vec()));
        assert_eq!(base64url_decode("Zm+v"), None);
    }

    #[test]
    fn address_from_id_token() {
        // GCL design D2: the `email` claim of the payload, the signature unread.
        let payload = base64url(br#"{"iss":"https://accounts.google.com","email":"ada@example.com"}"#);
        assert_eq!(id_token_email(&format!("e30.{payload}.c2ln")).as_deref(), Some("ada@example.com"));
        assert_eq!(id_token_email(&format!("e30.{}.c2ln", base64url(b"{}"))), None);
        assert_eq!(id_token_email("not a token"), None);
    }

    #[test]
    fn pkce_challenge() {
        // RFC 7636, appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(base64url(&sha256(verifier.as_bytes()).unwrap()), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn query_values() {
        let query = "state=abc&code=4%2F0AX-y&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fgmail.metadata";
        assert_eq!(parameter(query, "code").as_deref(), Some("4/0AX-y"));
        assert_eq!(parameter(query, "state").as_deref(), Some("abc"));
        assert_eq!(parameter(query, "error"), None);
        assert_eq!(encode("http://127.0.0.1:5000"), "http%3A%2F%2F127.0.0.1%3A5000");
    }
}
