//! The OAuth access of the application to the data sources of Google, and what
//! the clients of the APIs of all the data sources share.

use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    thread,
    time::{Duration, Instant},
};

use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet, EndpointSet,
    PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, RefreshToken, RequestTokenError, Scope,
    TokenResponse, TokenUrl,
    basic::{BasicClient, BasicErrorResponseType},
};
use reqwest::{IntoUrl, Url, blocking::Client, redirect::Policy};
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

/// The tokens that the code of an accepted sign-in gives, if they are obtained.
fn exchange(client: &ProviderClient, code: String, verifier: PkceCodeVerifier) -> Option<Tokens> {
    let tokens = client
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(verifier)
        .request(&http_client())
        .ok()?;
    Some(Tokens {
        access_token: tokens.access_token().secret().clone(),
        refresh_token: tokens.refresh_token()?.secret().clone(),
    })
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
