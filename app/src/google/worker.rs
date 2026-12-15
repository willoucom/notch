//! `google` worker thread of one Google component (spec GML, design "Worker
//! thread"; spec GCL, design D3): every account's tokens and checks, off the
//! UI thread, with one
//! WinHTTP session. It sleeps in `recv_timeout` between rounds of checks.
//! Each sign-in waits for the browser on a short-lived thread of its own, so
//! that the other accounts keep their checks meanwhile; the worker alone
//! writes the kept sign-ins.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use super::Service;
use super::auth::{self, AuthError, SignedIn};
use super::http::Client;
use super::store;

/// An access token this close to its expiry is refreshed first.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

pub enum Command {
    /// Check every account now (resumed).
    CheckNow,
    /// Sign in one more account ("Add account", or the sign-in text with no account).
    AddAccount,
    /// Sign in again the account with this address.
    SignIn(String),
    /// Sign out an account: its kept sign-in is deleted.
    Remove(String),
    /// The component is disabled: every kept sign-in is deleted, the thread stops.
    Forget,
}

pub enum Update<T> {
    /// The signed-in accounts, sorted by address.
    Accounts(Vec<String>),
    /// One round of checks, every account in the order of `Accounts`. With no
    /// account, one entry with an empty address. `signed_in`: the account
    /// that has just signed in.
    Round { accounts: Vec<(String, Result<T, Problem>)>, signed_in: Option<String> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    NeedsSignIn,
    AdminApproval,
    /// Network unavailable or service error.
    Unavailable,
}

/// Why a request of the service's API gave no data.
pub enum FetchError {
    /// HTTP 401: the access token is no longer valid.
    Unauthorized,
    /// Network, service error, rate limit, with its cause for the log (spec
    /// LOG, design D5).
    Unavailable(String),
}

/// The requests of one account (blocking), given its previous result to
/// reuse what did not change.
pub type Fetch<T> = fn(&Client, &str, Option<&T>) -> Result<T, FetchError>;

enum Message {
    Command(Command),
    /// The internet connection came back.
    NetworkBack,
    /// A sign-in thread ended.
    SignedIn(Result<SignedIn, AuthError>),
    Stop,
}

/// The component's handle on the thread. Dropping it stops the thread without
/// waiting for a request in progress.
pub struct Worker {
    sender: Sender<Message>,
}

impl Worker {
    /// `post` hands an update to the component and returns false once it is
    /// gone. `sign_in`: enabled by the user, so with no kept sign-in the
    /// browser opens at once (GML AC1).
    pub fn start<T: Clone + Send + 'static>(
        post: impl Fn(Update<T>) -> bool + Send + 'static,
        sign_in: bool,
        service: &'static Service,
        fetch: Fetch<T>,
    ) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let own = sender.clone();
        std::thread::Builder::new()
            .name("google".into())
            .spawn(move || run(receiver, own, post, sign_in, service, fetch))?;
        Ok(Self { sender })
    }

    pub fn send(&self, command: Command) {
        let _ = self.sender.send(Message::Command(command));
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // The network handler and the sign-in threads hold senders too: stop explicitly.
        let _ = self.sender.send(Message::Stop);
    }
}

struct Account<T> {
    address: String,
    refresh: String,
    access: Option<(String, Instant)>,
    /// Google refused the refresh token: no request until it signs in again
    /// (design, decision on `invalid_grant`). The cause, for the log (spec LOG, AC6).
    refused: Option<String>,
    last: Option<T>,
}

impl<T> Account<T> {
    fn new(address: String, refresh: String) -> Self {
        Self { address, refresh, access: None, refused: None, last: None }
    }
}

fn run<T: Clone>(
    receiver: Receiver<Message>,
    sender: Sender<Message>,
    post: impl Fn(Update<T>) -> bool,
    sign_in: bool,
    service: &'static Service,
    fetch: Fetch<T>,
) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return;
    }
    let cookie = watch_network(sender.clone());
    let mut client: Option<Client> = None;
    let mut accounts: Vec<Account<T>> =
        store::load_all(service.prefix).into_iter().map(|(address, refresh)| Account::new(address, refresh)).collect();
    let addresses = |accounts: &[Account<T>]| accounts.iter().map(|account| account.address.clone()).collect();
    post(Update::Accounts(addresses(&accounts)));
    if sign_in && accounts.is_empty() {
        start_sign_in(service, None, sender.clone());
    }
    let mut signed_in: Option<String> = None;
    // What a component with no account shows: the sign-in text, or the
    // approval text after a sign-in blocked by the organization.
    let mut alone = Problem::NeedsSignIn;
    let mut due = Instant::now();
    'run: loop {
        if due <= Instant::now() {
            let round = if accounts.is_empty() {
                vec![(String::new(), Err(alone))]
            } else {
                check_all(&mut accounts, &mut client, service, fetch)
            };
            if !post(Update::Round { accounts: round, signed_in: signed_in.take() }) {
                break;
            }
            due = Instant::now() + service.period;
            // What the round freed goes back to Windows (spec SKL, design D15).
            crate::memory::give_back();
        }
        let first = match receiver.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(message) => message,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        // Messages queued meanwhile are applied together: one round follows them all.
        for message in std::iter::once(first).chain(std::iter::from_fn(|| receiver.try_recv().ok())) {
            match message {
                Message::Command(Command::CheckNow) | Message::NetworkBack => due = Instant::now(),
                Message::Command(Command::AddAccount) => start_sign_in(service, None, sender.clone()),
                Message::Command(Command::SignIn(address)) => {
                    start_sign_in(service, Some(address).filter(|address| !address.is_empty()), sender.clone())
                }
                Message::Command(Command::Remove(address)) => {
                    store::delete(service.prefix, &address);
                    // LOG design D3: no failure left behind.
                    crate::log::forget(service.name, Some(&address));
                    accounts.retain(|account| account.address != address);
                    post(Update::Accounts(addresses(&accounts)));
                    due = Instant::now();
                }
                Message::Command(Command::Forget) => {
                    store::delete_all(service.prefix);
                    crate::log::forget(service.name, None);
                    break 'run;
                }
                Message::SignedIn(Ok(new)) => {
                    // A failure to keep it only costs a sign-in at the next launch.
                    let _ = store::save(service.prefix, &new.address, &new.refresh);
                    let expiry = Instant::now() + new.tokens.expires_in;
                    let mut account = Account::new(new.address.clone(), new.refresh);
                    account.access = Some((new.tokens.access, expiry));
                    insert(&mut accounts, account);
                    signed_in = Some(new.address);
                    alone = Problem::NeedsSignIn;
                    post(Update::Accounts(addresses(&accounts)));
                    due = Instant::now();
                }
                // With accounts, a declined, closed or blocked sign-in changes nothing for them.
                Message::SignedIn(Err(error)) if accounts.is_empty() => {
                    alone =
                        if matches!(error, AuthError::AdminPolicy) { Problem::AdminApproval } else { Problem::NeedsSignIn };
                    due = Instant::now();
                }
                Message::SignedIn(Err(_)) => {}
                Message::Stop => break 'run,
            }
        }
    }
    if let Some(cookie) = cookie {
        let _ = NetworkInformation::RemoveNetworkStatusChanged(cookie);
    }
    drop(client);
    unsafe { RoUninitialize() };
}

/// Puts a signed-in account in its place, sorted by address; an account
/// signed in again replaces itself.
fn insert<T>(accounts: &mut Vec<Account<T>>, account: Account<T>) {
    accounts.retain(|other| other.address != account.address);
    let at = accounts.partition_point(|other| other.address < account.address);
    accounts.insert(at, account);
}

/// One round: every account in turn.
fn check_all<T: Clone>(
    accounts: &mut [Account<T>],
    client: &mut Option<Client>,
    service: &Service,
    fetch: Fetch<T>,
) -> Vec<(String, Result<T, Problem>)> {
    if client.is_none() {
        *client = Client::new().ok();
    }
    accounts
        .iter_mut()
        .map(|account| {
            let result = match client.as_ref() {
                Some(client) => check(account, client, fetch),
                None => Err((Problem::Unavailable, "WinHTTP could not start".to_string())),
            };
            // LOG AC5 to AC7: every account's check goes to the log.
            crate::log::check(service.name, &account.address, result.as_ref().map(|_| ()).map_err(|(_, cause)| cause.clone()));
            (account.address.clone(), result.map_err(|(problem, _)| problem))
        })
        .collect()
}

/// One account's check, and why it failed (spec LOG, design D5).
fn check<T: Clone>(account: &mut Account<T>, client: &Client, fetch: Fetch<T>) -> Result<T, (Problem, String)> {
    if let Some(cause) = &account.refused {
        return Err((Problem::NeedsSignIn, cause.clone()));
    }
    for attempt in 0..2 {
        let token = access(account, client)?;
        match fetch(client, &token, account.last.as_ref()) {
            Ok(data) => {
                account.last = Some(data.clone());
                return Ok(data);
            }
            // Expired or revoked: one more try with a fresh token.
            Err(FetchError::Unauthorized) if attempt == 0 => account.access = None,
            Err(FetchError::Unauthorized) => return Err((Problem::NeedsSignIn, "sign-in refused (HTTP 401)".into())),
            Err(FetchError::Unavailable(cause)) => return Err((Problem::Unavailable, cause)),
        }
    }
    Err((Problem::Unavailable, "sign-in refused (HTTP 401)".into()))
}

/// A valid access token, refreshed when needed.
fn access<T>(account: &mut Account<T>, client: &Client) -> Result<String, (Problem, String)> {
    if let Some((token, expiry)) = &account.access
        && *expiry > Instant::now() + EXPIRY_MARGIN
    {
        return Ok(token.clone());
    }
    match auth::refresh(client, &account.refresh) {
        Ok(tokens) => {
            account.access = Some((tokens.access.clone(), Instant::now() + tokens.expires_in));
            Ok(tokens.access)
        }
        Err(error) => {
            let failed = refresh_failure(&error);
            if matches!(error, AuthError::InvalidGrant) {
                account.refused = Some(failed.1.clone());
            }
            Err(failed)
        }
    }
}

/// What a refresh that fails shows, and its cause for the log (spec LOG, AC6).
fn refresh_failure(error: &AuthError) -> (Problem, String) {
    match error {
        AuthError::InvalidGrant => (Problem::NeedsSignIn, format!("sign-in refused: {error}")),
        AuthError::AdminPolicy => (Problem::AdminApproval, format!("sign-in refused: {error}")),
        error => (Problem::Unavailable, error.to_string()),
    }
}

/// Signs in on a short-lived thread with its own HTTP client; the result
/// comes back as `Message::SignedIn`, or is dropped if the worker stopped.
fn start_sign_in(service: &'static Service, hint: Option<String>, sender: Sender<Message>) {
    let _ = std::thread::Builder::new().name("google-sign-in".into()).spawn(move || {
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let result = match &initialized {
            Ok(()) => Client::new()
                .map_err(|error| AuthError::Failed(error.to_string()))
                .and_then(|client| auth::sign_in(&client, service, hint.as_deref())),
            Err(error) => Err(AuthError::Failed(error.message())),
        };
        // LOG design D6: a sign-in that fails; one the user declines is not a failure.
        if let Err(error) = &result
            && !matches!(error, AuthError::Declined)
        {
            let account = hint.as_deref().map(|address| format!(", {address}")).unwrap_or_default();
            crate::log::event(&format!("{}{account}: sign-in failed: {error}", service.name));
        }
        let _ = sender.send(Message::SignedIn(result));
        if initialized.is_ok() {
            unsafe { RoUninitialize() };
        }
    });
}

/// Starts a round whenever the internet connection becomes available.
fn watch_network(sender: Sender<Message>) -> Option<i64> {
    let handler = NetworkStatusChangedEventHandler::new(move |_| {
        if internet_available() {
            let _ = sender.send(Message::NetworkBack);
        }
        Ok(())
    });
    NetworkInformation::NetworkStatusChanged(&handler).ok()
}

fn internet_available() -> bool {
    NetworkInformation::GetInternetConnectionProfile()
        .and_then(|profile| profile.GetNetworkConnectivityLevel())
        .is_ok_and(|level| level == NetworkConnectivityLevel::InternetAccess)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addresses(accounts: &[Account<()>]) -> Vec<&str> {
        accounts.iter().map(|account| account.address.as_str()).collect()
    }

    #[test]
    fn refused_sign_in_tells_why() {
        // LOG AC6: a kept sign-in Google no longer accepts, with its cause.
        assert_eq!(
            refresh_failure(&AuthError::InvalidGrant),
            (Problem::NeedsSignIn, "sign-in refused: sign-in expired or revoked".into())
        );
        assert_eq!(refresh_failure(&AuthError::Failed("HTTP 500".into())), (Problem::Unavailable, "HTTP 500".into()));
    }

    #[test]
    fn account_signed_in_again_is_listed_once() {
        // GML AC19; the list stays sorted by address (GML AC17).
        let mut accounts: Vec<Account<()>> = Vec::new();
        insert(&mut accounts, Account::new("b@x".into(), "1".into()));
        insert(&mut accounts, Account::new("a@x".into(), "2".into()));
        insert(&mut accounts, Account::new("b@x".into(), "3".into()));
        assert_eq!(addresses(&accounts), ["a@x", "b@x"]);
        assert_eq!(accounts[1].refresh, "3");
    }
}
