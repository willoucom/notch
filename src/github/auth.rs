//! Adding a GitHub account with the device flow (design D2, "Adding an
//! account"), and the refresh of an access token.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::core::HSTRING;

use super::graphql::{self, parse, string};
use crate::http::Client;
use crate::oauth::encode;

pub const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
pub const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
/// `repo`: private repositories; `read:org`: the user's teams (design D1).
pub const SCOPES: &str = "repo read:org";

/// Why no account was added; each has its text in the settings panel.
#[derive(Clone, Debug, PartialEq)]
pub enum AddError {
    /// The user declined on GitHub's page.
    Declined,
    /// The code expired before the user typed it.
    Expired,
    /// The sign-in was abandoned: the component stopped.
    Cancelled,
    Failed(String),
}

pub struct Tokens {
    pub access: String,
    pub expires_in: Duration,
    pub refresh: Option<String>,
}

pub struct Added {
    pub login: String,
    pub tokens: Tokens,
}

/// The code the user types on GitHub's page, and that page.
#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub user_code: String,
    pub verification_uri: String,
}

struct Device {
    code: Code,
    device_code: String,
    interval: u64,
    expires_in: u64,
}

/// The whole device flow: `code` gets the code to show as soon as GitHub
/// gives it; the page opens in the default browser; then GitHub is polled
/// until the user accepts, declines, the code expires or `cancel` is set.
pub fn add(client: &Client, client_id: &str, cancel: &AtomicBool, code: impl FnOnce(Code)) -> Result<Added, AddError> {
    if client_id.is_empty() {
        return Err(AddError::Failed("this build has no GitHub client ID".into()));
    }
    let response = client
        .post_form(DEVICE_CODE_URL, &format!("client_id={}&scope={}", encode(client_id), encode(SCOPES)))
        .map_err(|error| AddError::Failed(error.to_string()))?;
    let device = device(response.status, &response.body)?;
    super::open(&device.code.verification_uri);
    code(device.code.clone());
    let tokens = poll(client, client_id, &device, cancel)?;
    let login = graphql::viewer(client, &tokens.access).map_err(|error| AddError::Failed(error.to_string()))?;
    Ok(Added { login, tokens })
}

fn device(status: u32, body: &str) -> Result<Device, AddError> {
    let json = parse(body).ok_or_else(|| AddError::Failed(format!("HTTP {status}, answer not JSON")))?;
    let number = |name: &str| json.GetNamedNumber(&HSTRING::from(name)).unwrap_or(0.0) as u64;
    let device = Device {
        code: Code { user_code: string(&json, "user_code"), verification_uri: string(&json, "verification_uri") },
        device_code: string(&json, "device_code"),
        interval: number("interval").max(1),
        expires_in: number("expires_in").max(1),
    };
    if status != 200 || device.device_code.is_empty() || !super::is_github_link(&device.code.verification_uri) {
        let cause = format!("HTTP {status}: {} {}", string(&json, "error"), string(&json, "error_description"));
        return Err(AddError::Failed(cause.trim_end().to_string()));
    }
    Ok(device)
}

/// What one answer of the token endpoint means while polling.
#[derive(Debug, PartialEq)]
enum Poll {
    Pending,
    SlowDown(u64),
    Done(Result<(String, u64, Option<String>), AddError>),
}

fn poll_answer(status: u32, body: &str) -> Poll {
    let Some(json) = parse(body) else { return Poll::Done(Err(AddError::Failed(format!("HTTP {status}, answer not JSON")))) };
    match string(&json, "error").as_str() {
        "" => {
            let access = string(&json, "access_token");
            if access.is_empty() {
                return Poll::Done(Err(AddError::Failed(format!("HTTP {status}, no access token"))));
            }
            let expires_in = json.GetNamedNumber(&HSTRING::from("expires_in")).unwrap_or(0.0) as u64;
            let refresh = Some(string(&json, "refresh_token")).filter(|token| !token.is_empty());
            Poll::Done(Ok((access, expires_in, refresh)))
        }
        "authorization_pending" => Poll::Pending,
        "slow_down" => Poll::SlowDown(json.GetNamedNumber(&HSTRING::from("interval")).unwrap_or(0.0) as u64),
        "access_denied" => Poll::Done(Err(AddError::Declined)),
        "expired_token" => Poll::Done(Err(AddError::Expired)),
        error => Poll::Done(Err(AddError::Failed(format!("HTTP {status}: {error} {}", string(&json, "error_description"))))),
    }
}

fn poll(client: &Client, client_id: &str, device: &Device, cancel: &AtomicBool) -> Result<Tokens, AddError> {
    let body = format!(
        "client_id={}&device_code={}&grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code",
        encode(client_id),
        encode(&device.device_code)
    );
    let deadline = Instant::now() + Duration::from_secs(device.expires_in);
    let mut interval = device.interval;
    loop {
        // Short sleeps, so that a stop is seen at once; only while signing in (P2).
        let wake = Instant::now() + Duration::from_secs(interval);
        while Instant::now() < wake {
            if cancel.load(Ordering::Relaxed) {
                return Err(AddError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        if Instant::now() > deadline {
            return Err(AddError::Expired);
        }
        let response = client.post_form(TOKEN_URL, &body).map_err(|error| AddError::Failed(error.to_string()))?;
        match poll_answer(response.status, &response.body) {
            Poll::Pending => {}
            Poll::SlowDown(asked) => interval = asked.max(interval + 5),
            Poll::Done(result) => {
                let (access, expires_in, refresh) = result?;
                return Ok(Tokens { access, expires_in: lifetime(expires_in), refresh });
            }
        }
    }
}

/// A token without `expires_in` is treated as valid 8 hours, the lifetime
/// GitHub gives (T1): it is refreshed after an HTTP 401 anyway.
fn lifetime(expires_in: u64) -> Duration {
    Duration::from_secs(if expires_in == 0 { 8 * 3_600 } else { expires_in })
}

#[derive(Debug, PartialEq)]
pub enum RefreshError {
    /// The refresh token expired or was revoked, or the app was removed.
    Refused(String),
    /// With its cause for the log (spec LOG).
    Unavailable(String),
}

/// A new access token and a new refresh token: GitHub rotates them, the old
/// ones are refused at once (T1). No client secret for a device flow token.
pub fn refresh(client: &Client, client_id: &str, refresh_token: &str) -> Result<Tokens, RefreshError> {
    let body = format!("client_id={}&grant_type=refresh_token&refresh_token={}", encode(client_id), encode(refresh_token));
    let response = client.post_form(TOKEN_URL, &body).map_err(|error| RefreshError::Unavailable(error.to_string()))?;
    refreshed(response.status, &response.body)
}

/// GitHub answers HTTP 200 with an `error` member when it refuses (T1).
fn refreshed(status: u32, body: &str) -> Result<Tokens, RefreshError> {
    if status >= 500 || status == 429 {
        return Err(RefreshError::Unavailable(format!("HTTP {status}")));
    }
    let json = parse(body).ok_or_else(|| RefreshError::Unavailable(format!("HTTP {status}, answer not JSON")))?;
    let error = string(&json, "error");
    if !error.is_empty() {
        // The error and its description, never the request (spec LOG).
        return Err(RefreshError::Refused(format!("HTTP {status}: {error}")));
    }
    let access = string(&json, "access_token");
    if access.is_empty() {
        return Err(RefreshError::Unavailable(format!("HTTP {status}, no access token")));
    }
    let expires_in = json.GetNamedNumber(&HSTRING::from("expires_in")).unwrap_or(0.0) as u64;
    let refresh = Some(string(&json, "refresh_token")).filter(|token| !token.is_empty());
    Ok(Tokens { access, expires_in: lifetime(expires_in), refresh })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_code_answer() {
        // GHB AC1: the code to type and GitHub's page.
        let body = r#"{"device_code":"dc","user_code":"ABCD-1234","verification_uri":"https://github.com/login/device","expires_in":899,"interval":5}"#;
        let parsed = device(200, body).unwrap();
        assert_eq!(parsed.code, Code { user_code: "ABCD-1234".into(), verification_uri: "https://github.com/login/device".into() });
        assert_eq!((parsed.interval, parsed.expires_in), (5, 899));
        // Never a page other than GitHub's.
        let elsewhere = body.replace("https://github.com/login/device", "https://example.com/");
        assert!(device_from(&elsewhere).is_err());
        assert!(matches!(device(200, r#"{"error":"unauthorized_client"}"#), Err(AddError::Failed(_))));
    }

    fn device_from(body: &str) -> Result<Device, AddError> {
        device(200, body)
    }

    #[test]
    fn polling_answers() {
        // Design "Adding an account", step 3, as seen in T1.
        assert_eq!(poll_answer(200, r#"{"error":"authorization_pending"}"#), Poll::Pending);
        assert_eq!(poll_answer(200, r#"{"error":"slow_down","interval":10}"#), Poll::SlowDown(10));
        assert_eq!(poll_answer(200, r#"{"error":"access_denied"}"#), Poll::Done(Err(AddError::Declined)));
        assert_eq!(poll_answer(200, r#"{"error":"expired_token"}"#), Poll::Done(Err(AddError::Expired)));
        assert_eq!(
            poll_answer(200, r#"{"access_token":"gho_a","expires_in":28800,"refresh_token":"ghr_b","scope":"read:org,repo"}"#),
            Poll::Done(Ok(("gho_a".into(), 28_800, Some("ghr_b".into()))))
        );
    }

    #[test]
    fn refresh_answers() {
        // Design D2: a refused refresh needs a sign-in; GitHub says so with HTTP 200 (T1).
        assert!(matches!(refreshed(200, r#"{"error":"bad_refresh_token"}"#), Err(RefreshError::Refused(_))));
        assert!(matches!(refreshed(503, ""), Err(RefreshError::Unavailable(_))));
        let tokens = refreshed(200, r#"{"access_token":"gho_c","expires_in":28800,"refresh_token":"ghr_d"}"#).unwrap();
        assert_eq!((tokens.access.as_str(), tokens.refresh.as_deref()), ("gho_c", Some("ghr_d")));
        assert_eq!(tokens.expires_in, Duration::from_secs(28_800));
    }
}
