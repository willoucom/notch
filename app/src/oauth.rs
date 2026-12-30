//! The OAuth access of the application to the data sources of Google, of GitHub
//! and of GitLab, and what the clients of the APIs of all the data sources share.

use std::{
    collections::{BTreeMap, HashMap},
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, DeviceAuthorizationUrl,
    DeviceCodeErrorResponseType, EndpointNotSet, EndpointSet, HttpClientError, HttpRequest,
    HttpResponse, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, RefreshToken,
    RequestTokenError, Scope, StandardDeviceAuthorizationResponse, SyncHttpClient, TokenResponse,
    TokenUrl,
    basic::{BasicClient, BasicErrorResponseType, BasicTokenResponse},
};
use reqwest::{IntoUrl, StatusCode, Url, blocking::Client, redirect::Policy};
use serde_json::Value;

use crate::{SignIn, credentials::Access};

/// How long the application waits for the answer of a sign-in page.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// The time between two looks at the port of a sign-in.
const ACCEPT_INTERVAL: Duration = Duration::from_millis(100);

/// How long the browser has to send its request, once connected: it can open a
/// connection without using it.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(1);

/// The longest request that the application reads, in bytes.
const REQUEST_LIMIT: usize = 64 * 1024;

/// The OAuth client of the application for a data source, and what it asks of
/// it.
pub struct Provider {
    pub client_id: &'static str,
    pub client_secret: &'static str,
    pub authorization_url: &'static str,
    pub token_url: &'static str,
    pub scope: &'static str,
}

/// The tokens that an accepted sign-in gives.
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
}

/// Why an access is not renewed.
pub enum RenewalError {
    /// The kept sign-in has expired or is revoked.
    Refused,
    Failed,
}

type ProviderClient =
    BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

impl Provider {
    /// Google, asked for the access `scope`.
    pub const fn google(scope: &'static str) -> Self {
        Self {
            client_id: env!("NOTCH_GOOGLE_CLIENT_ID"),
            // The documentation of Google calls it optional for a desktop
            // application, but its token endpoint refuses a request without it.
            client_secret: env!("NOTCH_GOOGLE_CLIENT_SECRET"),
            authorization_url: "https://accounts.google.com/o/oauth2/v2/auth",
            token_url: "https://oauth2.googleapis.com/token",
            scope,
        }
    }

    /// The URL of the sign-in page, with these parameters besides the ones of
    /// OAuth. Once the user has answered on it, `answered` receives, in
    /// another thread, the tokens, or `None` when they declined. It is not
    /// called when they do not answer in time, or when the tokens cannot be
    /// obtained.
    pub fn sign_in_page(
        &self,
        parameters: &[(&'static str, &str)],
        answered: impl FnOnce(Option<Tokens>) + Send + 'static,
    ) -> Url {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .expect("Windows gives a port to the application");
        // `accept` has no timeout: the application looks at the port at
        // intervals instead.
        listener
            .set_nonblocking(true)
            .expect("Windows lets the application look at the port");
        let port = listener
            .local_addr()
            .expect("the listener has an address")
            .port();
        let redirect_url = RedirectUrl::new(format!("http://127.0.0.1:{port}"))
            .expect("the redirect URL is valid");
        let client = self.client().set_redirect_uri(redirect_url);
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let mut request = client
            .authorize_url(CsrfToken::new_random)
            .add_scope(Scope::new(self.scope.into()))
            .set_pkce_challenge(challenge);
        for (name, value) in parameters {
            request = request.add_extra_param(*name, *value);
        }
        let (url, state) = request.url();
        let deadline = Instant::now() + ANSWER_TIMEOUT;
        thread::spawn(move || {
            let Some(mut answer) = wait_for_answer(listener, &state, deadline) else {
                return;
            };
            match answer.remove("code") {
                None => answered(None),
                Some(code) => {
                    if let Some(tokens) = exchange(&client, code, verifier) {
                        answered(Some(tokens));
                    }
                }
            }
        });
        url
    }

    /// A new access token, from the refresh token of an accepted sign-in.
    pub fn renew(&self, http: &Client, sign_in: &SignIn) -> Result<String, RenewalError> {
        let Access::RefreshToken(refresh_token) = &sign_in.access else {
            unreachable!("a sign-in to a data source of Google is a refresh token");
        };
        let answer = self
            .client()
            .exchange_refresh_token(&RefreshToken::new(refresh_token.clone()))
            .request(http);
        match answer {
            Ok(tokens) => Ok(tokens.access_token().secret().clone()),
            Err(RequestTokenError::ServerResponse(answer))
                if *answer.error() == BasicErrorResponseType::InvalidGrant =>
            {
                Err(RenewalError::Refused)
            }
            Err(_) => Err(RenewalError::Failed),
        }
    }

    fn client(&self) -> ProviderClient {
        BasicClient::new(ClientId::new(self.client_id.into()))
            .set_client_secret(ClientSecret::new(self.client_secret.into()))
            .set_auth_uri(
                AuthUrl::new(self.authorization_url.into())
                    .expect("the authorization URL is valid"),
            )
            .set_token_uri(TokenUrl::new(self.token_url.into()).expect("the token URL is valid"))
    }
}

/// An OAuth client of GitHub or of an instance of GitLab, and what the
/// application asks of it.
pub struct DeviceProvider {
    client_id: String,
    device_authorization_url: String,
    token_url: String,
    scopes: &'static [&'static str],
    /// The errors with which a renewal tells that the kept sign-in has expired or
    /// is revoked.
    renewal_refusals: &'static [&'static str],
}

/// Why no code is given for a sign-in.
pub enum CodeError {
    /// The OAuth client is unknown, or cannot be used for this sign-in.
    ClientRefused,
    Failed,
}

/// The answer of the user on the sign-in page of the device flow.
pub enum Answer {
    Accepted(Tokens),
    Declined,
}

type DeviceClient =
    BasicClient<EndpointNotSet, EndpointSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

impl DeviceProvider {
    /// GitHub, asked for the access `scopes`.
    pub fn github(scopes: &'static [&'static str]) -> Self {
        Self {
            client_id: env!("NOTCH_GITHUB_CLIENT_ID").into(),
            device_authorization_url: "https://github.com/login/device/code".into(),
            token_url: "https://github.com/login/oauth/access_token".into(),
            scopes,
            // GitHub gives the second one for a sign-in that the user has
            // revoked.
            renewal_refusals: &["bad_refresh_token", "incorrect_client_credentials"],
        }
    }

    /// The instance of GitLab of this address, asked for the access `scopes`
    /// with this OAuth client.
    pub fn gitlab(instance: &str, client_id: &str, scopes: &'static [&'static str]) -> Self {
        Self {
            client_id: client_id.into(),
            device_authorization_url: format!("{instance}/oauth/authorize_device"),
            token_url: format!("{instance}/oauth/token"),
            scopes,
            renewal_refusals: &["invalid_grant", "invalid_client"],
        }
    }

    /// A new code for one sign-in.
    pub fn sign_in_code(
        &self,
        http: &Client,
    ) -> Result<StandardDeviceAuthorizationResponse, CodeError> {
        let scopes = self.scopes.iter().map(|scope| Scope::new((*scope).into()));
        let answer = self
            .client()
            .exchange_device_code()
            .add_scopes(scopes)
            .request(&with_error_status(http));
        match answer {
            Ok(code) => Ok(code),
            Err(RequestTokenError::ServerResponse(answer))
                // GitLab gives the second one for an application that does not
                // allow the device flow, and the third one for an application
                // that does not have the scopes.
                if ["invalid_client", "access_denied", "invalid_scope"]
                    .contains(&answer.error().as_ref()) =>
            {
                Err(CodeError::ClientRefused)
            }
            Err(_) => Err(CodeError::Failed),
        }
    }

    /// Waits for the user to answer on the sign-in page with this code. Returns
    /// `None` when they do not answer in time, or when the tokens cannot be
    /// obtained.
    pub fn wait_for_answer(
        &self,
        http: &Client,
        code: &StandardDeviceAuthorizationResponse,
    ) -> Option<Answer> {
        let answer = self.client().exchange_device_access_token(code).request(
            &with_error_status(http),
            thread::sleep,
            None,
        );
        match answer {
            Ok(answer) => Some(Answer::Accepted(tokens(&answer)?)),
            Err(RequestTokenError::ServerResponse(answer))
                if *answer.error() == DeviceCodeErrorResponseType::AccessDenied =>
            {
                Some(Answer::Declined)
            }
            Err(_) => None,
        }
    }

    /// New tokens, from the refresh token of an accepted sign-in, which GitHub
    /// and GitLab then no longer accept.
    pub fn renew(&self, http: &Client, refresh_token: &str) -> Result<Tokens, RenewalError> {
        let answer = self
            .client()
            .exchange_refresh_token(&RefreshToken::new(refresh_token.into()))
            .request(&with_error_status(http));
        match answer {
            Ok(answer) => tokens(&answer).ok_or(RenewalError::Failed),
            Err(RequestTokenError::ServerResponse(answer))
                if self.renewal_refusals.contains(&answer.error().as_ref()) =>
            {
                Err(RenewalError::Refused)
            }
            Err(_) => Err(RenewalError::Failed),
        }
    }

    fn client(&self) -> DeviceClient {
        BasicClient::new(ClientId::new(self.client_id.clone()))
            .set_device_authorization_url(
                DeviceAuthorizationUrl::new(self.device_authorization_url.clone())
                    .expect("the device authorization URL is valid"),
            )
            .set_token_uri(TokenUrl::new(self.token_url.clone()).expect("the token URL is valid"))
    }
}

/// The access tokens of the accounts of GitHub, or of GitLab, by the refresh
/// token that gave them and by the one given with them.
pub struct AccessTokens(Mutex<BTreeMap<String, String>>);

impl AccessTokens {
    pub const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    pub fn add(&self, tokens: Tokens) {
        self.lock()
            .insert(tokens.refresh_token, tokens.access_token);
    }

    /// The access token of this refresh token. When there is none, or only the
    /// one that the data source has refused, `renew` gives new tokens, once their
    /// refresh token is kept in place of this one.
    pub fn get(
        &self,
        refresh_token: &str,
        refused: Option<&str>,
        renew: impl FnOnce() -> Result<Tokens, RenewalError>,
    ) -> Result<String, RenewalError> {
        // Held during the renewal: two checks can overlap, and a refresh token is
        // accepted only once.
        let mut access_tokens = self.lock();
        if let Some(known) = access_tokens.get(refresh_token)
            && refused != Some(known)
        {
            return Ok(known.clone());
        }
        let tokens = renew()?;
        access_tokens.retain(|_, known| refused != Some(known));
        access_tokens.insert(refresh_token.into(), tokens.access_token.clone());
        access_tokens.insert(tokens.refresh_token, tokens.access_token.clone());
        Ok(tokens.access_token)
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, String>> {
        self.0
            .lock()
            .expect("no thread panics with the access tokens")
    }
}

/// The client `http`, which gives the errors of OAuth the status that `oauth2`
/// expects: GitHub sends them with the status 200. A failure of the server is an
/// error of the client, after which `oauth2` goes on waiting for the answer of
/// the user.
fn with_error_status(
    http: &Client,
) -> impl Fn(HttpRequest) -> Result<HttpResponse, HttpClientError<reqwest::Error>> {
    move |request| {
        let mut response = http.call(request)?;
        if response.status().is_server_error() {
            return Err(HttpClientError::Other(response.status().to_string()));
        }
        let is_error = serde_json::from_slice::<Value>(response.body())
            .is_ok_and(|answer| answer.get("error").is_some());
        if is_error {
            *response.status_mut() = StatusCode::BAD_REQUEST;
        }
        Ok(response)
    }
}

/// The parameters of a sign-in page of Google, for the account of this address,
/// or for the one that the user chooses.
pub fn google_parameters(address: Option<&str>) -> Vec<(&'static str, &str)> {
    // Google gives a refresh token each time the user consents.
    let mut parameters = vec![("access_type", "offline")];
    match address {
        Some(address) => parameters.extend([("prompt", "consent"), ("login_hint", address)]),
        None => parameters.push(("prompt", "select_account consent")),
    }
    parameters
}

/// The answer of an API to a request with this access token, or `None` when the
/// request fails.
pub fn get(
    http: &Client,
    access_token: &str,
    url: impl IntoUrl,
    parameters: &[(&str, &str)],
) -> Option<Value> {
    http.get(url)
        .query(parameters)
        .bearer_auth(access_token)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()
}

/// The client of the HTTP requests. It follows no redirection, which could
/// send the tokens elsewhere.
pub fn http_client() -> Client {
    Client::builder()
        .redirect(Policy::none())
        .build()
        .expect("the HTTP client is created")
}

/// The tokens of this answer, or `None` when it has no refresh token.
fn tokens(answer: &BasicTokenResponse) -> Option<Tokens> {
    Some(Tokens {
        access_token: answer.access_token().secret().clone(),
        refresh_token: answer.refresh_token()?.secret().clone(),
    })
}

/// The tokens that the code of an accepted sign-in gives, if they are obtained.
fn exchange(client: &ProviderClient, code: String, verifier: PkceCodeVerifier) -> Option<Tokens> {
    let answer = client
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(verifier)
        .request(&http_client())
        .ok()?;
    tokens(&answer)
}

/// Waits for the browser to come back from the sign-in page, and returns the
/// parameters of the answer, or `None` when there is none before the deadline.
/// Closes the port in both cases.
fn wait_for_answer(
    listener: TcpListener,
    state: &CsrfToken,
    deadline: Instant,
) -> Option<HashMap<String, String>> {
    while Instant::now() < deadline {
        let Ok((mut connection, _)) = listener.accept() else {
            thread::sleep(ACCEPT_INTERVAL);
            continue;
        };
        let request_deadline = deadline.min(Instant::now() + REQUEST_TIMEOUT);
        let answer = read_parameters(&mut connection, request_deadline).unwrap_or_default();
        // Any other request does not come from the sign-in page.
        if answer.get("state") != Some(state.secret()) {
            respond(&mut connection, "404 Not Found", "");
            continue;
        }
        drop(listener);
        respond(
            &mut connection,
            "200 OK",
            "You can close this page and go back to Notch.",
        );
        return Some(answer);
    }
    None
}

/// The parameters of the URL that the browser asks for, or `None` when its
/// request is not received whole before the deadline.
fn read_parameters(
    connection: &mut TcpStream,
    deadline: Instant,
) -> Option<HashMap<String, String>> {
    // On Windows, a connection takes the mode of its listener.
    connection.set_nonblocking(false).ok()?;
    let mut request = Vec::new();
    let mut part = [0; 4096];
    // Windows resets a connection closed before its request is read whole.
    while !request.ends_with(b"\r\n\r\n") {
        // Once the deadline has passed, the timeout is zero, which is refused.
        let timeout = deadline.saturating_duration_since(Instant::now());
        connection.set_read_timeout(Some(timeout)).ok()?;
        let length = connection.read(&mut part).ok()?;
        if length == 0 || request.len() + length > REQUEST_LIMIT {
            return None;
        }
        request.extend_from_slice(&part[..length]);
    }
    let request = String::from_utf8(request).ok()?;
    let target = request.split(' ').nth(1)?;
    let url = Url::parse("http://127.0.0.1").ok()?.join(target).ok()?;
    Some(url.query_pairs().into_owned().collect())
}

fn respond(connection: &mut TcpStream, status: &str, text: &str) {
    // The browser can have closed the connection: the page is then not
    // displayed, and the sign-in goes on.
    let _ = write!(
        connection,
        "HTTP/1.1 {status}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n\
         {text}",
        text.len()
    );
}
