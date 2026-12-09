//! Adding a GitLab account (design "Adding an account"): instance check,
//! application ID check, browser sign-in with PKCE on the loopback port or
//! personal access token check, then the account's username; and the refresh
//! of an access token.

use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use windows::core::HSTRING;

use super::graphql::{self, GqlError, parse, string};
use super::http::Client;
use super::store::{Kept, Way};
use super::{REDIRECT_PORT, REDIRECT_URI, host, is_link_of, normalize_address};
use crate::oauth::{CodeError, Pkce, encode, receive_code};

/// What the user entered in the "Add account" prompt.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// Browser sign-in with this application ID (Notch's own on GitLab.com).
    Application { base: String, client_id: String },
    /// A personal access token.
    Token { base: String, token: String },
}

impl Entry {
    pub fn base(&self) -> &str {
        match self {
            Self::Application { base, .. } | Self::Token { base, .. } => base,
        }
    }
}

/// Why no account was added; each has its text in the settings panel.
#[derive(Clone, Debug, PartialEq)]
pub enum AddError {
    /// No answer, or not a GitLab instance (spec AC5).
    NotGitLab,
    /// The instance's own address is this other one (spec AC39).
    OtherAddress(String),
    /// The instance does not know the application ID (spec AC3).
    UnknownApplication,
    /// The token is not valid or lacks the `read_api` scope (spec AC34).
    BadToken,
    /// GitLab refused Notch's query (spec AC4, design D12).
    TooOld,
    /// The loopback port is taken (design D8).
    PortInUse,
    /// The user declined on GitLab's page.
    Declined,
    /// No answer from the browser in time.
    TimedOut,
    Failed(String),
}

pub struct Tokens {
    pub access: String,
    pub expires_in: Duration,
    pub refresh: Option<String>,
}

/// A new account, ready to be kept.
pub struct Added {
    pub kept: Kept,
    pub username: String,
    /// The access token: the browser sign-in's, or the personal access token.
    pub access: String,
    /// `None` for a personal access token, which does not expire this way.
    pub expires_in: Option<Duration>,
}

/// Adds the account of `entry`. Blocks until the browser comes back for a
/// browser sign-in, or until `cancel` ends the wait (`oauth::wake`).
pub fn add(client: &Client, entry: &Entry, cancel: &AtomicBool) -> Result<Added, AddError> {
    let base = entry.base();
    let endpoints = discover(client, base)?;
    let (access, expires_in, way, secret) = match entry {
        Entry::Application { client_id, .. } => {
            check_application(client, &endpoints.token, client_id)?;
            let tokens = sign_in(client, &endpoints, client_id, cancel)?;
            let refresh = tokens.refresh.ok_or_else(|| AddError::Failed("no refresh token".into()))?;
            (tokens.access, Some(tokens.expires_in), Way::OAuth { client_id: client_id.clone() }, refresh)
        }
        Entry::Token { token, .. } => {
            check_token(client, base, token)?;
            (token.clone(), None, Way::Token, token.clone())
        }
    };
    let username = graphql::username(client, base, &access).map_err(query_error)?;
    // A first page of one merge request with every field Notch reads (design D12).
    if let Some(group) = graphql::groups(client, base, &access).map_err(query_error)?.first() {
        graphql::open_merge_requests(client, base, &access, group, 1).map_err(query_error)?;
    }
    let kept = Kept { account: format!("{username}@{}", host(base)), base: base.to_string(), way, secret };
    Ok(Added { kept, username, access, expires_in })
}

fn query_error(error: GqlError) -> AddError {
    match error {
        GqlError::Schema => AddError::TooOld,
        GqlError::Unauthorized => AddError::BadToken,
        error @ (GqlError::Unavailable(_) | GqlError::TooComplex) => AddError::Failed(error.to_string()),
    }
}

struct Endpoints {
    authorize: String,
    token: String,
}

/// The OAuth endpoints of the instance, from its OpenID Connect discovery
/// document (spec AC5).
fn discover(client: &Client, base: &str) -> Result<Endpoints, AddError> {
    let response = client.get(&format!("{base}/.well-known/openid-configuration"), None).map_err(|_| AddError::NotGitLab)?;
    endpoints(base, response.status, &response.body)
}

/// The OAuth endpoints named by a discovery document, both `https://` links of
/// the instance's own address, its `issuer`: the sign-in page is opened in the
/// default browser and the code sent to the token endpoint. Anything else is
/// not a GitLab instance (spec AC5). An `issuer` other than `base`: the
/// instance was reached at another address than its own (spec AC39).
fn endpoints(base: &str, status: u32, body: &str) -> Result<Endpoints, AddError> {
    let json = parse(body).filter(|_| status == 200).ok_or(AddError::NotGitLab)?;
    let issuer = normalize_address(&string(&json, "issuer")).ok_or(AddError::NotGitLab)?;
    let authorize = string(&json, "authorization_endpoint");
    let token = string(&json, "token_endpoint");
    if !is_link_of(&authorize, &issuer) || !is_link_of(&token, &issuer) {
        return Err(AddError::NotGitLab);
    }
    if issuer != base {
        return Err(AddError::OtherAddress(issuer));
    }
    Ok(Endpoints { authorize, token })
}

/// A code exchange with a dummy code: `invalid_client` means the instance does
/// not know the application ID (spec AC3, checked in T1).
fn check_application(client: &Client, token_url: &str, client_id: &str) -> Result<(), AddError> {
    let body = format!(
        "client_id={}&code=notch-check&grant_type=authorization_code&redirect_uri={}&code_verifier={}",
        encode(client_id),
        encode(REDIRECT_URI),
        "0".repeat(43)
    );
    let response = client.post_form(token_url, &body).map_err(|_| AddError::NotGitLab)?;
    application_answer(&response.body)
}

/// The answer to the dummy code exchange: `invalid_client` for an unknown
/// application ID; `invalid_grant` (the dummy code) for a known one (T1).
fn application_answer(body: &str) -> Result<(), AddError> {
    let error = parse(body).map(|json| string(&json, "error")).unwrap_or_default();
    if error == "invalid_client" { Err(AddError::UnknownApplication) } else { Ok(()) }
}

/// Browser sign-in with PKCE, the code received on the loopback port.
fn sign_in(client: &Client, endpoints: &Endpoints, client_id: &str, cancel: &AtomicBool) -> Result<Tokens, AddError> {
    let pkce = Pkce::new().map_err(AddError::Failed)?;
    let listener = TcpListener::bind(("127.0.0.1", REDIRECT_PORT)).map_err(|_| AddError::PortInUse)?;
    super::open(&authorize_url(endpoints, client_id, &pkce.challenge, &pkce.state));
    let code = receive_code(&listener, &pkce.state, "GitLab", "gitlab-sign-in-timeout", cancel).map_err(|error| match error {
        CodeError::TimedOut => AddError::TimedOut,
        // Notch stopped while waiting: not a failure (spec LOG, design D6).
        CodeError::Cancelled => AddError::Declined,
        CodeError::Refused(error) if error == "access_denied" => AddError::Declined,
        error => AddError::Failed(error.to_string()),
    })?;
    let body = format!(
        "client_id={}&code={}&code_verifier={}&grant_type=authorization_code&redirect_uri={}",
        encode(client_id),
        encode(&code),
        pkce.verifier,
        encode(REDIRECT_URI)
    );
    token_request(client, &endpoints.token, &body).map_err(|error| match error {
        RefreshError::Refused(cause) | RefreshError::Unavailable(cause) => AddError::Failed(cause),
    })
}

/// The instance's sign-in page for `client_id`: the code comes back on the
/// loopback port, for the `read_api` scope, with PKCE (spec AC1, AC2; design D8).
fn authorize_url(endpoints: &Endpoints, client_id: &str, challenge: &str, state: &str) -> String {
    format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope=read_api&code_challenge={challenge}&code_challenge_method=S256&state={state}",
        endpoints.authorize,
        encode(client_id),
        encode(REDIRECT_URI),
    )
}

#[derive(Debug, PartialEq)]
pub enum RefreshError {
    /// The refresh token expired or was revoked, or the application was removed.
    Refused(String),
    /// With its cause for the log (spec LOG, design D5).
    Unavailable(String),
}

/// A new access token, and a new refresh token: GitLab rotates them, the old
/// one is refused at once (T1).
pub fn refresh(client: &Client, base: &str, client_id: &str, refresh_token: &str) -> Result<Tokens, RefreshError> {
    let body = format!("client_id={}&grant_type=refresh_token&refresh_token={}", encode(client_id), encode(refresh_token));
    token_request(client, &format!("{base}/oauth/token"), &body)
}

fn token_request(client: &Client, url: &str, body: &str) -> Result<Tokens, RefreshError> {
    let response = client.post_form(url, body).map_err(|error| RefreshError::Unavailable(error.to_string()))?;
    tokens(response.status, &response.body)
}

/// The tokens of an answer of the token endpoint: GitLab refuses a refresh
/// token that expired or was revoked, or an application removed (spec AC25).
fn tokens(status: u32, body: &str) -> Result<Tokens, RefreshError> {
    let json = parse(body).ok_or_else(|| RefreshError::Unavailable(format!("HTTP {status}, answer not JSON")))?;
    if status != 200 {
        let error = string(&json, "error");
        // The error and its description, never the request (spec LOG, design D5).
        let cause = format!("HTTP {status}: {error} {}", string(&json, "error_description")).trim_end().to_string();
        return Err(match error.as_str() {
            "invalid_grant" | "invalid_client" | "unauthorized_client" => RefreshError::Refused(cause),
            _ => RefreshError::Unavailable(cause),
        });
    }
    let access = string(&json, "access_token");
    if access.is_empty() {
        return Err(RefreshError::Unavailable(format!("HTTP {status}, no access token")));
    }
    let expires_in = json.GetNamedNumber(&HSTRING::from("expires_in")).unwrap_or(0.0);
    let refresh = Some(string(&json, "refresh_token")).filter(|token| !token.is_empty());
    Ok(Tokens { access, expires_in: Duration::from_secs(expires_in as u64), refresh })
}

/// A personal access token is valid and has `read_api` or `api` (spec AC33,
/// AC34).
fn check_token(client: &Client, base: &str, token: &str) -> Result<(), AddError> {
    let response = client
        .get(&format!("{base}/api/v4/personal_access_tokens/self"), Some(token))
        .map_err(|_| AddError::NotGitLab)?;
    if response.status == 401 || response.status == 403 {
        return Err(AddError::BadToken);
    }
    let json = parse(&response.body).filter(|_| response.status == 200).ok_or(AddError::BadToken)?;
    if token_allows(&json) { Ok(()) } else { Err(AddError::BadToken) }
}

/// The answer of `personal_access_tokens/self` names `read_api` or `api`
/// among its scopes, and the token is active.
fn token_allows(json: &windows::Data::Json::JsonObject) -> bool {
    let active = json.GetNamedBoolean(&HSTRING::from("active")).unwrap_or(true);
    let scopes = json.GetNamedArray(&HSTRING::from("scopes"));
    let scoped = scopes.is_ok_and(|scopes| {
        (0..scopes.Size().unwrap_or(0))
            .filter_map(|i| scopes.GetStringAt(i).ok())
            .any(|scope| scope == "read_api" || scope == "api")
    });
    active && scoped
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://git.example.com";
    const DISCOVERY: &str = r#"{"issuer":"https://git.example.com","authorization_endpoint":"https://git.example.com/oauth/authorize","token_endpoint":"https://git.example.com/oauth/token"}"#;

    #[test]
    fn instance_check() {
        // GLB AC2: a GitLab instance names its OAuth endpoints (T1).
        let found = endpoints(BASE, 200, DISCOVERY).unwrap();
        assert_eq!(found.authorize, "https://git.example.com/oauth/authorize");
        assert_eq!(found.token, "https://git.example.com/oauth/token");
        // GLB AC5: anything else is not a GitLab instance.
        assert_eq!(endpoints(BASE, 404, DISCOVERY).err(), Some(AddError::NotGitLab));
        assert_eq!(endpoints(BASE, 200, "<html>Welcome</html>").err(), Some(AddError::NotGitLab));
        assert_eq!(endpoints(BASE, 200, r#"{"issuer":"https://example.com"}"#).err(), Some(AddError::NotGitLab));
    }

    #[test]
    fn endpoints_outside_the_instance_are_refused() {
        // GLB AC5: the sign-in page opened in the browser and the token
        // endpoint are `https://` links of the instance itself.
        let token = "https://git.example.com/oauth/token";
        for authorize in ["file:///C:/Windows/System32/calc.exe", "ms-settings:", "http://git.example.com/oauth/authorize", "https://evil.example.org/oauth/authorize"] {
            assert_eq!(endpoints(BASE, 200, &document(BASE, authorize, token)).err(), Some(AddError::NotGitLab), "{authorize}");
        }
        let authorize = "https://git.example.com/oauth/authorize";
        let foreign_token = document(BASE, authorize, "https://evil.example.org/oauth/token");
        assert_eq!(endpoints(BASE, 200, &foreign_token).err(), Some(AddError::NotGitLab));
        // An instance under a sub-path keeps its endpoints under it.
        let sub = document("https://example.com/gitlab", "https://example.com/gitlab/oauth/authorize", "https://example.com/gitlab/oauth/token");
        assert!(endpoints("https://example.com/gitlab", 200, &sub).is_ok());
        // Endpoints outside the instance's own address, whatever the address typed.
        let elsewhere = document("https://example.com/other", "https://example.com/gitlab/oauth/authorize", "https://example.com/gitlab/oauth/token");
        assert_eq!(endpoints("https://example.com/other", 200, &elsewhere).err(), Some(AddError::NotGitLab));
        // An issuer that is not an `https://` address.
        assert_eq!(endpoints(BASE, 200, &document("http://git.example.com", authorize, token)).err(), Some(AddError::NotGitLab));
    }

    #[test]
    fn another_address_of_the_instance() {
        // GLB AC39: an old domain or a short name of the instance: its own
        // address is given back, no account is added.
        let own = document("https://git.example.com", "https://git.example.com/oauth/authorize", "https://git.example.com/oauth/token");
        assert_eq!(
            endpoints("https://git-old.example.com", 200, &own).err(),
            Some(AddError::OtherAddress("https://git.example.com".into()))
        );
        // The same address, differing only by case or a trailing `/`: the instance itself.
        let typed = normalize_address("HTTPS://Git.Example.com/").unwrap();
        assert!(endpoints(&typed, 200, &document("https://git.example.com/", "https://git.example.com/oauth/authorize", "https://git.example.com/oauth/token")).is_ok());
    }

    /// A discovery document naming `issuer` and the two endpoints.
    fn document(issuer: &str, authorize: &str, token: &str) -> String {
        format!(r#"{{"issuer":"{issuer}","authorization_endpoint":"{authorize}","token_endpoint":"{token}"}}"#)
    }

    #[test]
    fn application_id_check() {
        // GLB AC3: answers of a code exchange with a dummy code (T1).
        assert_eq!(application_answer(r#"{"error":"invalid_client","error_description":"Client authentication failed"}"#), Err(AddError::UnknownApplication));
        assert_eq!(application_answer(r#"{"error":"invalid_grant","error_description":"The provided authorization grant is invalid"}"#), Ok(()));
    }

    #[test]
    fn sign_in_page_of_the_instance() {
        // GLB AC2: the instance's own page, the administrator's application,
        // the loopback redirect, `read_api` and PKCE.
        let url = authorize_url(&endpoints(BASE, 200, DISCOVERY).unwrap(), "admin-id", "CHALLENGE", "STATE");
        assert_eq!(
            url,
            "https://git.example.com/oauth/authorize?client_id=admin-id&redirect_uri=http%3A%2F%2F127.0.0.1%3A7180%2Fcallback\
             &response_type=code&scope=read_api&code_challenge=CHALLENGE&code_challenge_method=S256&state=STATE"
        );
    }

    #[test]
    fn token_answers() {
        // GLB AC2, AC6: an access token, its lifetime and the refresh token kept for the next launch (T1).
        let answer = r#"{"access_token":"a1","token_type":"Bearer","expires_in":7200,"refresh_token":"r2","scope":"read_api"}"#;
        let tokens = tokens(200, answer).unwrap();
        assert_eq!((tokens.access.as_str(), tokens.expires_in.as_secs(), tokens.refresh.as_deref()), ("a1", 7200, Some("r2")));
        // GLB AC25: a refresh token refused, the access withdrawn: a sign-in again.
        // LOG AC6: with the cause GitLab gave.
        let refused = r#"{"error":"invalid_grant","error_description":"The provided authorization grant is invalid"}"#;
        assert_eq!(
            super::tokens(400, refused).err(),
            Some(RefreshError::Refused("HTTP 400: invalid_grant The provided authorization grant is invalid".into()))
        );
        assert_eq!(super::tokens(503, "<html>").err(), Some(RefreshError::Unavailable("HTTP 503, answer not JSON".into())));
    }

    #[test]
    fn token_causes_keep_no_request() {
        // LOG AC10: only the status and the error fields, never the rest of the answer.
        let answer = r#"{"error":"invalid_request","error_description":"Missing parameter","access_token":"secret-token","code":"secret-code"}"#;
        let cause = match super::tokens(400, answer) {
            Err(RefreshError::Unavailable(cause)) => cause,
            other => panic!("{:?}", other.err()),
        };
        assert_eq!(cause, "HTTP 400: invalid_request Missing parameter");
    }

    #[test]
    fn query_refusals() {
        // GLB AC4: a field the instance does not know: too old for Notch.
        assert_eq!(query_error(GqlError::Schema), AddError::TooOld);
        // GLB AC34: a token GitLab refuses.
        assert_eq!(query_error(GqlError::Unauthorized), AddError::BadToken);
        // GLB AC2: a query the instance finds too complex is a failure, not a refusal.
        assert!(matches!(query_error(GqlError::TooComplex), AddError::Failed(_)));
    }

    #[test]
    fn token_scopes() {
        // GLB AC33, AC34: shapes of `personal_access_tokens/self` (T1).
        let allows = |text: &str| token_allows(&parse(text).unwrap());
        assert!(allows(r#"{"scopes":["read_api"],"active":true,"expires_at":"2027-01-07"}"#));
        assert!(allows(r#"{"scopes":["api","read_user"],"active":true}"#));
        assert!(!allows(r#"{"scopes":["read_user"],"active":true}"#));
        assert!(!allows(r#"{"scopes":["read_repository","read_registry"],"active":true}"#));
        assert!(!allows(r#"{"scopes":["read_api"],"active":false}"#));
        assert!(!allows(r#"{"active":true}"#));
    }
}
