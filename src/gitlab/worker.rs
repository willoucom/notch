//! `gitlab` worker thread (design "Worker thread"): every account's tokens
//! and rounds, off the UI thread, with one WinHTTP session. It sleeps in
//! `recv_timeout` between rounds. An account is added on a short-lived thread
//! of its own, so that the other accounts keep their rounds meanwhile; the
//! worker alone writes the kept sign-ins.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use super::auth::{self, AddError, Added, Entry, RefreshError};
use super::facts::{MergeRequest, Summary, summarize};
use super::graphql::{self, GqlError, Light, Signals};
use crate::http::Client;
use super::store::{self, Kept, Way};
use super::REDIRECT_PORT;
use crate::oauth;

/// Delay between two rounds (spec "Checking").
const PERIOD: Duration = Duration::from_secs(60);
/// An access token this close to its expiry is refreshed first.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);
/// The groups are listed again every so many rounds (design "Queries").
const GROUPS_EVERY: u32 = 10;
/// Merge requests per page of the light query.
const PAGE: u32 = 100;

pub enum Command {
    /// A round now (resumed).
    CheckNow,
    /// Add an account (the "Add account" prompt).
    AddAccount(Entry),
    /// Sign in again the account `username@host` (browser sign-in only).
    SignIn(String),
    /// Sign out an account: its kept sign-in is deleted.
    Remove(String),
    /// The ignored projects changed (spec AC23).
    Ignored(Vec<String>),
    /// The component is disabled: every kept sign-in is deleted, the thread stops.
    Forget,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    /// Refresh refused, or HTTP 401 after a refresh.
    NeedsSignIn,
    /// HTTP 401 with a personal access token.
    TokenExpired,
    /// Network, rate limit, GitLab error.
    Unavailable,
}

pub enum Update {
    /// The signed-in accounts (`username@host`, sorted) and their base addresses.
    Accounts(Vec<(String, String)>),
    /// One round, every account in the order of `Accounts`. `first`: the
    /// accounts whose first round has just ended (no notification for them,
    /// spec AC21).
    Round { accounts: Vec<(String, Result<Vec<MergeRequest>, Problem>)>, first: Vec<String> },
    /// The result of an "Add account" prompt: the account, or why none.
    Added(Result<String, AddError>),
}

enum Message {
    Command(Command),
    /// The internet connection came back.
    NetworkBack,
    /// An account was added, or could not be.
    Added(Result<Added, AddError>),
    Stop,
}

/// The component's handle on the thread. Dropping it stops the thread without
/// waiting for a request in progress.
pub struct Worker {
    sender: Sender<Message>,
}

impl Worker {
    /// `post` hands an update to the component and returns false once it is
    /// gone. `ignored`: the ignored projects at start.
    pub fn start(post: impl Fn(Update) -> bool + Send + 'static, ignored: Vec<String>) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let own = sender.clone();
        std::thread::Builder::new().name("gitlab".into()).spawn(move || run(receiver, own, post, ignored))?;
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

struct Account {
    kept: Kept,
    access: Option<(String, Option<Instant>)>,
    /// GitLab refused the kept sign-in: no request until it signs in again.
    /// With the cause GitLab gave, for the log (spec LOG, AC6).
    refused: Option<(Problem, String)>,
    username: Option<String>,
    groups: Vec<String>,
    rounds: u32,
    /// The open merge requests by id, with the signals their notes were read at.
    requests: HashMap<String, (Signals, MergeRequest)>,
    first_done: bool,
}

impl Account {
    fn new(kept: Kept) -> Self {
        Self {
            kept,
            access: None,
            refused: None,
            username: None,
            groups: Vec::new(),
            rounds: 0,
            requests: HashMap::new(),
            first_done: false,
        }
    }
}

fn run(receiver: Receiver<Message>, sender: Sender<Message>, post: impl Fn(Update) -> bool, mut ignored: Vec<String>) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return;
    }
    let cookie = watch_network(sender.clone());
    // Ends the browser sign-ins still waiting when the worker stops, so that
    // the loopback port is freed at once.
    let cancel = Arc::new(AtomicBool::new(false));
    let mut adding = 0usize;
    let mut client: Option<Client> = None;
    let mut accounts: Vec<Account> = store::load_all().into_iter().map(Account::new).collect();

    post(listed(&accounts));
    let mut due = Instant::now();
    'run: loop {
        if due <= Instant::now() {
            if client.is_none() {
                client = Client::new().ok();
            }
            let mut first = Vec::new();
            let round = accounts
                .iter_mut()
                .map(|account| {
                    let result = match client.as_ref() {
                        Some(client) => check(account, client, &ignored),
                        None => Err((Problem::Unavailable, "WinHTTP could not start".to_string())),
                    };
                    // LOG AC4 to AC7: every account's round goes to the log.
                    crate::log::check("GitLab", &account.kept.account, result.as_ref().map(|_| ()).map_err(|(_, cause)| cause.clone()));
                    let result = result.map_err(|(problem, _)| problem);
                    if result.is_ok() && !account.first_done {
                        account.first_done = true;
                        first.push(account.kept.account.clone());
                    }
                    (account.kept.account.clone(), result)
                })
                .collect();
            if !post(Update::Round { accounts: round, first }) {
                break;
            }
            due = Instant::now() + PERIOD;
            // What the round freed goes back to Windows (spec SKL, design D15).
            crate::memory::give_back();
        }
        let message = match receiver.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(message) => message,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        // Messages queued meanwhile are applied together: one round follows them all.
        for message in std::iter::once(message).chain(std::iter::from_fn(|| receiver.try_recv().ok())) {
            if checks_now(&message) {
                due = Instant::now();
            }
            match message {
                Message::Command(Command::CheckNow) | Message::NetworkBack => {}
                Message::Command(Command::AddAccount(entry)) => {
                    adding += 1;
                    start_adding(entry, sender.clone(), cancel.clone());
                }
                Message::Command(Command::SignIn(name)) => {
                    if let Some(Account { kept: Kept { base, way: Way::OAuth { client_id }, .. }, .. }) =
                        accounts.iter().find(|account| account.kept.account == name)
                    {
                        adding += 1;
                        let entry = Entry::Application { base: base.clone(), client_id: client_id.clone() };
                        start_adding(entry, sender.clone(), cancel.clone());
                    }
                }
                Message::Command(Command::Remove(name)) => {
                    store::delete(&name);
                    // LOG design D3: no failure left behind.
                    crate::log::forget("GitLab", Some(&name));
                    accounts.retain(|account| account.kept.account != name);
                    post(listed(&accounts));
                    due = Instant::now();
                }
                Message::Command(Command::Ignored(projects)) => {
                    ignored = projects;
                    due = Instant::now();
                }
                Message::Command(Command::Forget) => {
                    store::delete_all();
                    crate::log::forget("GitLab", None);
                    break 'run;
                }
                Message::Added(Ok(added)) => {
                    adding = adding.saturating_sub(1);
                    // A failure to keep it only costs a sign-in at the next launch.
                    let _ = store::save(&added.kept);
                    let name = added.kept.account.clone();
                    let mut account = Account::new(added.kept);
                    account.access = Some((added.access, added.expires_in.map(|lifetime| Instant::now() + lifetime)));
                    account.username = Some(added.username);
                    insert(&mut accounts, account);
                    post(listed(&accounts));
                    post(Update::Added(Ok(name)));
                    due = Instant::now();
                }
                Message::Added(Err(error)) => {
                    adding = adding.saturating_sub(1);
                    post(Update::Added(Err(error)));
                }
                Message::Stop => break 'run,
            }
        }
    }
    if adding > 0 {
        oauth::wake(&cancel, REDIRECT_PORT);
    }
    if let Some(cookie) = cookie {
        let _ = NetworkInformation::RemoveNetworkStatusChanged(cookie);
    }
    drop(client);
    unsafe { RoUninitialize() };
}

/// The accounts for the settings panel: name and address, never the secret
/// (spec AC37).
fn listed(accounts: &[Account]) -> Update {
    Update::Accounts(accounts.iter().map(|a| (a.kept.account.clone(), a.kept.base.clone())).collect())
}

/// The messages after which a round is made at once, without waiting for the
/// periodic check: the network coming back (spec AC27) and "check now".
fn checks_now(message: &Message) -> bool {
    matches!(message, Message::Command(Command::CheckNow) | Message::NetworkBack)
}

/// Puts an account in its place, sorted; an account added again replaces
/// itself (spec AC26).
fn insert(accounts: &mut Vec<Account>, account: Account) {
    accounts.retain(|other| other.kept.account != account.kept.account);
    let at = accounts.partition_point(|other| other.kept.account < account.kept.account);
    accounts.insert(at, account);
}

/// One account's round (design "Queries"), and why it failed (spec LOG,
/// design D5).
fn check(account: &mut Account, client: &Client, ignored: &[String]) -> Result<Vec<MergeRequest>, (Problem, String)> {
    if let Some(refused) = &account.refused {
        return Err(refused.clone());
    }
    for attempt in 0..2 {
        let token = access(account, client)?;
        match fetch(account, client, &token, ignored) {
            Ok(requests) => return Ok(requests),
            Err(GqlError::Unauthorized) if attempt == 0 && matches!(account.kept.way, Way::OAuth { .. }) => {
                account.access = None;
            }
            Err(GqlError::Unauthorized) => {
                let refused = (refused(&account.kept.way), GqlError::Unauthorized.to_string());
                account.refused = Some(refused.clone());
                return Err(refused);
            }
            Err(error) => return Err((Problem::Unavailable, error.to_string())),
        }
    }
    Err((Problem::Unavailable, GqlError::Unauthorized.to_string()))
}

fn fetch(account: &mut Account, client: &Client, token: &str, ignored: &[String]) -> Result<Vec<MergeRequest>, GqlError> {
    let base = account.kept.base.clone();
    if account.username.is_none() {
        account.username = Some(graphql::username(client, &base, token)?);
    }
    let me = account.username.clone().unwrap_or_default();
    if account.rounds.is_multiple_of(GROUPS_EVERY) || account.groups.is_empty() {
        account.groups = graphql::groups(client, &base, token)?;
    }
    account.rounds = account.rounds.wrapping_add(1);

    let mut lights: Vec<Light> = Vec::new();
    for group in &account.groups {
        for light in graphql::open_merge_requests(client, &base, token, group, PAGE)? {
            if !ignored.contains(&light.project_path) && !lights.iter().any(|other| other.id == light.id) {
                lights.push(light);
            }
        }
    }
    let changed = changed(&lights, &account.requests);
    let wanted: Vec<(String, String)> =
        changed.iter().map(|&i| (lights[i].project_path.clone(), lights[i].iid.clone())).collect();
    let notes = graphql::notes(client, &base, token, &wanted)?;
    let summaries: HashMap<usize, Summary> =
        changed.into_iter().zip(notes).filter_map(|(i, notes)| Some((i, summarize(&notes?, &me)))).collect();
    account.requests = merge(lights, summaries, std::mem::take(&mut account.requests));
    Ok(account.requests.values().map(|(_, request)| request.clone()).collect())
}

/// The open merge requests after a round, by id. A merge request whose notes
/// were not read this round, unchanged or because GitLab could not give
/// them, keeps its summary and the signals it was read at: if they changed,
/// its notes are read again at the next round. A new one without notes waits
/// for the next round.
fn merge(
    lights: Vec<Light>,
    mut summaries: HashMap<usize, Summary>,
    mut previous: HashMap<String, (Signals, MergeRequest)>,
) -> HashMap<String, (Signals, MergeRequest)> {
    let mut requests = HashMap::with_capacity(lights.len());
    for (index, light) in lights.into_iter().enumerate() {
        let (signals, summary) = match summaries.remove(&index) {
            Some(summary) => (light.signals.clone(), summary),
            None => match previous.remove(&light.id) {
                Some((signals, request)) => (signals, request.summary),
                None => continue,
            },
        };
        requests.insert(light.id.clone(), (signals, MergeRequest { light, summary }));
    }
    requests
}

/// The merge requests whose notes are read this round, by index: the new ones
/// and those whose signals changed (design D3).
fn changed(lights: &[Light], previous: &HashMap<String, (Signals, MergeRequest)>) -> Vec<usize> {
    lights
        .iter()
        .enumerate()
        .filter(|(_, light)| previous.get(&light.id).is_none_or(|(signals, _)| *signals != light.signals))
        .map(|(index, _)| index)
        .collect()
}

/// What GitLab refusing a kept sign-in (HTTP 401) means (spec "Errors").
fn refused(way: &Way) -> Problem {
    match way {
        Way::OAuth { .. } => Problem::NeedsSignIn,
        Way::Token => Problem::TokenExpired,
    }
}

/// A valid access token:the personal access token, or a browser sign-in's,
/// refreshed when needed. A rotated refresh token is kept before use (T1).
fn access(account: &mut Account, client: &Client) -> Result<String, (Problem, String)> {
    let client_id = match &account.kept.way {
        Way::Token => return Ok(account.kept.secret.clone()),
        Way::OAuth { client_id } => client_id.clone(),
    };
    if let Some((token, expiry)) = &account.access
        && expiry.is_some_and(|expiry| expiry > Instant::now() + EXPIRY_MARGIN)
    {
        return Ok(token.clone());
    }
    match auth::refresh(client, &account.kept.base, &client_id, &account.kept.secret) {
        Ok(tokens) => {
            if let Some(refresh) = tokens.refresh {
                account.kept.secret = refresh;
                let _ = store::save(&account.kept);
            }
            account.access = Some((tokens.access.clone(), Some(Instant::now() + tokens.expires_in)));
            Ok(tokens.access)
        }
        Err(RefreshError::Refused(cause)) => {
            let refused = (Problem::NeedsSignIn, format!("sign-in refused: {cause}"));
            account.refused = Some(refused.clone());
            Err(refused)
        }
        Err(RefreshError::Unavailable(cause)) => Err((Problem::Unavailable, cause)),
    }
}

/// The cause of a failed "Add account" for the log; `None` when the user
/// declined on GitLab's page (spec LOG, design D6).
fn add_cause(error: &AddError) -> Option<String> {
    Some(match error {
        AddError::Declined => return None,
        AddError::NotGitLab => "no GitLab instance answered at this address".into(),
        AddError::OtherAddress(issuer) => format!("the instance's own address is {issuer}"),
        AddError::UnknownApplication => "the instance does not know the application ID".into(),
        AddError::BadToken => "token refused or without the read_api scope".into(),
        AddError::TooOld => "the instance does not know a field Notch reads".into(),
        AddError::PortInUse => format!("port {REDIRECT_PORT} is in use"),
        AddError::TimedOut => "no answer from the browser in time".into(),
        AddError::Failed(cause) => cause.clone(),
    })
}

/// Adds an account on a short-lived thread with its own HTTP client; the
/// result comes back as `Message::Added`, or is dropped if the worker stopped.
fn start_adding(entry: Entry, sender: Sender<Message>, cancel: Arc<AtomicBool>) {
    let _ = std::thread::Builder::new().name("gitlab-add-account".into()).spawn(move || {
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let result = match &initialized {
            Ok(()) => Client::new()
                .map_err(|error| AddError::Failed(error.to_string()))
                .and_then(|client| auth::add(&client, &entry, &cancel)),
            Err(error) => Err(AddError::Failed(error.message())),
        };
        // LOG design D6: a sign-in that fails; one the user declines is not a failure.
        if let Err(error) = &result
            && let Some(cause) = add_cause(error)
        {
            crate::log::event(&format!("GitLab, {}: sign-in failed: {cause}", entry.base()));
        }
        let _ = sender.send(Message::Added(result));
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

    fn account(name: &str, secret: &str) -> Account {
        Account::new(Kept { account: name.into(), base: "https://gitlab.com".into(), way: Way::Token, secret: secret.into() })
    }

    fn light(id: &str, notes: u32) -> Light {
        Light {
            id: id.into(),
            signals: Signals { updated_at: "2026-12-01T10:00:00Z".into(), user_notes: notes, ..Default::default() },
            ..Default::default()
        }
    }

    #[test]
    fn network_back_checks_at_once() {
        // GLB AC27: up to date within 60 seconds of the network coming back,
        // without waiting for the next periodic check.
        assert!(checks_now(&Message::NetworkBack));
        assert!(!checks_now(&Message::Stop));
    }

    #[test]
    fn accounts_listed_without_their_secret() {
        // GLB AC37: the panel gets the account and its address, not the token.
        let Update::Accounts(list) = listed(&[account("me@git.example.com", "glpat-secret")]) else { panic!("accounts") };
        assert_eq!(list, [("me@git.example.com".to_string(), "https://gitlab.com".to_string())]);
    }

    #[test]
    fn rounds_every_minute() {
        // GLB AC28: a comment shows within 60 seconds.
        assert!(PERIOD <= Duration::from_secs(60));
    }

    #[test]
    fn notes_are_read_only_for_new_or_changed_merge_requests() {
        // GLB AC28, design D3: an approval or a resolved thread leaves `updatedAt`, so
        // every signal counts.
        let previous: HashMap<String, (Signals, MergeRequest)> = [light("1", 2), light("2", 0), light("3", 1)]
            .into_iter()
            .map(|light| (light.id.clone(), (light.signals.clone(), MergeRequest { light, summary: Default::default() })))
            .collect();
        let mut resolved = light("3", 1);
        resolved.signals.resolved = 1;
        let now = [light("1", 2), light("2", 1), resolved, light("4", 0)];
        assert_eq!(changed(&now, &previous), [1, 2, 3]);
        // The first round reads them all.
        assert_eq!(changed(&now, &HashMap::new()), [0, 1, 2, 3]);
    }

    #[test]
    fn notes_not_given_are_read_again() {
        // GLB AC28, design D3: "1" changed but GitLab did not give its notes,
        // "2" is new without notes, "3" was read this round.
        let previous: HashMap<String, (Signals, MergeRequest)> = [light("1", 1)]
            .into_iter()
            .map(|light| (light.id.clone(), (light.signals.clone(), MergeRequest { light, summary: Default::default() })))
            .collect();
        let read = Summary { my_last_comment: Some("t1".into()), ..Default::default() };
        let now = vec![light("1", 2), light("2", 0), light("3", 0)];
        let merged = merge(now.clone(), HashMap::from([(2, read.clone())]), previous);
        // "1" keeps its old signals and summary: still changed at the next round.
        assert_eq!(merged["1"].0, light("1", 1).signals);
        assert_eq!(merged["1"].1.light, now[0]);
        assert!(!merged.contains_key("2"));
        assert_eq!(merged["3"].1.summary, read);
        let previous = merged;
        assert_eq!(changed(&now, &previous), [0, 1]);
    }

    #[test]
    fn refused_sign_in_tells_its_way() {
        // GLB AC25: a browser sign-in needs a sign-in again; GLB AC35: a
        // personal access token has expired.
        assert_eq!(refused(&Way::OAuth { client_id: "id".into() }), Problem::NeedsSignIn);
        assert_eq!(refused(&Way::Token), Problem::TokenExpired);
    }

    #[test]
    fn account_added_again_is_listed_once() {
        // GLB AC26; the list stays sorted.
        let mut accounts = Vec::new();
        insert(&mut accounts, account("b@gitlab.com", "1"));
        insert(&mut accounts, account("a@gitlab.com", "2"));
        insert(&mut accounts, account("b@gitlab.com", "3"));
        let names: Vec<&str> = accounts.iter().map(|a| a.kept.account.as_str()).collect();
        assert_eq!(names, ["a@gitlab.com", "b@gitlab.com"]);
        assert_eq!(accounts[1].kept.secret, "3");
    }
}
