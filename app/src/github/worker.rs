//! `github` worker thread (design "Worker thread"): every account's rounds,
//! off the UI thread, with one WinHTTP session. It sleeps in `recv_timeout`
//! between rounds. A sign-in runs on a short-lived thread of its own, so that
//! the other accounts keep their rounds meanwhile; the worker alone adds,
//! removes and forgets the accounts, which `accounts` keeps with their tokens
//! for GitHub issues too (spec GHI, design D1).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use super::accounts;
use super::auth::{self, AddError, Added, Code};
use super::graphql::{self, GqlError, Light, Roles, parse, string};
use super::news::{Item, summarize};
use super::store::Kept;
use super::{CLIENT_ID, iso, parse_repository};
use crate::http::Client;

/// Delay between two rounds (spec "Checking").
pub const PERIOD: Duration = Duration::from_secs(60);
/// Pages of 100 read per role search.
pub const ROLE_PAGES: u32 = 10;
pub const REPOS_URL: &str = "https://api.github.com/repos/";

pub enum Command {
    /// A round now (resumed).
    CheckNow,
    /// "Add account": a device flow sign-in.
    AddAccount,
    /// Sign out an account: its kept sign-in is deleted.
    Remove(String),
    /// The watched repositories changed (`owner/name`).
    Repositories(Vec<String>),
    /// "Add" in the watched repositories field: what the user typed.
    AddRepository(String),
    /// The component is disabled: every kept sign-in is deleted, the thread stops.
    Forget,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    /// Refresh refused, or HTTP 401 after a refresh.
    NeedsSignIn,
    /// Network, rate limit, GitHub error.
    Unavailable,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RepoError {
    /// Not `owner/name` nor its address.
    Format,
    /// No signed-in account can read it, or it does not exist.
    Unreadable,
}

pub enum Update {
    /// The signed-in accounts, sorted: login and baseline (ISO time).
    Accounts(Vec<(String, String)>),
    /// The code to type on GitHub's page.
    Code(Code),
    /// The result of "Add account": the login, or why none.
    Added(Result<String, AddError>),
    /// One round, every account in the order of `Accounts`. `first`: the
    /// accounts whose first round has just ended (no notification, spec
    /// AC19). `unreadable`: watched repositories no account could read.
    Round { accounts: Vec<(String, Result<Vec<Item>, Problem>)>, first: Vec<String>, unreadable: Vec<String> },
    /// The result of "Add" in the watched repositories field.
    Repository(Result<String, RepoError>),
}

enum Message {
    Command(Command),
    NetworkBack,
    Code(Code),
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
    /// gone. `repos`: the watched repositories at start.
    pub fn start(post: impl Fn(Update) -> bool + Send + 'static, repos: Vec<String>) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let own = sender.clone();
        std::thread::Builder::new().name("github".into()).spawn(move || run(receiver, own, post, repos))?;
        Ok(Self { sender })
    }

    pub fn send(&self, command: Command) {
        let _ = self.sender.send(Message::Command(command));
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.sender.send(Message::Stop);
    }
}

/// An account's rounds; its sign-in and tokens are in `accounts`.
struct Account {
    login: String,
    /// Unix seconds: what happened before is not new (spec AC12).
    baseline: i64,
    /// The tracked items by node id, with the `updatedAt` their timeline was read at.
    items: HashMap<String, (String, Item)>,
    first_done: bool,
}

impl Account {
    fn new((login, baseline): (String, i64)) -> Self {
        Self { login, baseline, items: HashMap::new(), first_done: false }
    }
}

/// The worker's accounts after a change of `accounts::list`: those still
/// signed in with the same baseline keep their items.
fn relist(previous: Vec<Account>) -> Vec<Account> {
    let mut previous = previous;
    accounts::list()
        .into_iter()
        .map(|listed| match previous.iter().position(|account| account.login == listed.0 && account.baseline == listed.1) {
            Some(index) => previous.swap_remove(index),
            None => Account::new(listed),
        })
        .collect()
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
}

fn run(receiver: Receiver<Message>, sender: Sender<Message>, post: impl Fn(Update) -> bool, mut repos: Vec<String>) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return;
    }
    let network = sender.clone();
    let cookie = watch_network(move || {
        let _ = network.send(Message::NetworkBack);
    });
    let mut signing: Option<Arc<AtomicBool>> = None;
    let mut client: Option<Client> = None;
    let mut accounts: Vec<Account> = relist(Vec::new());

    post(listed(&accounts));
    let mut due = Instant::now();
    'run: loop {
        if due <= Instant::now() {
            if client.is_none() {
                client = Client::new().ok();
            }
            let (round, first, unreadable) = round(&mut accounts, client.as_ref(), &repos);
            if !post(Update::Round { accounts: round, first, unreadable }) {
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
            match message {
                Message::Command(Command::CheckNow) | Message::NetworkBack => due = Instant::now(),
                Message::Command(Command::AddAccount) => {
                    // A sign-in started again replaces the one waiting.
                    if let Some(old) = signing.take() {
                        old.store(true, Ordering::Relaxed);
                    }
                    let cancel = Arc::new(AtomicBool::new(false));
                    start_adding(sender.clone(), cancel.clone());
                    signing = Some(cancel);
                }
                Message::Command(Command::Remove(login)) => {
                    accounts::remove(&login);
                    crate::log::forget("GitHub", Some(&login));
                    accounts = relist(accounts);
                    post(listed(&accounts));
                    due = Instant::now();
                }
                Message::Command(Command::Repositories(list)) => {
                    repos = list;
                    due = Instant::now();
                }
                Message::Command(Command::AddRepository(text)) => {
                    let result = match (parse_repository(&text), client.as_ref()) {
                        (None, _) => Err(RepoError::Format),
                        (Some(repo), Some(client)) => find_repository(&accounts, client, &repo),
                        (Some(_), None) => Err(RepoError::Unreadable),
                    };
                    post(Update::Repository(result));
                }
                Message::Command(Command::Forget) => {
                    accounts::forget();
                    crate::log::forget("GitHub", None);
                    break 'run;
                }
                Message::Code(code) => {
                    post(Update::Code(code));
                }
                Message::Added(Ok(added)) => {
                    signing = None;
                    let Some(refresh) = added.tokens.refresh.clone() else {
                        post(Update::Added(Err(AddError::Failed("no refresh token".into()))));
                        continue;
                    };
                    // Added again: a new baseline, the new sign-in starts afresh (design D7).
                    let kept = Kept { login: added.login.clone(), refresh, baseline: now() };
                    accounts::add(kept, added.tokens.access, added.tokens.expires_in);
                    accounts = relist(accounts);
                    post(listed(&accounts));
                    post(Update::Added(Ok(added.login)));
                    due = Instant::now();
                }
                Message::Added(Err(error)) => {
                    signing = None;
                    if error != AddError::Cancelled {
                        post(Update::Added(Err(error)));
                    }
                }
                Message::Stop => break 'run,
            }
        }
    }
    if let Some(cancel) = signing {
        cancel.store(true, Ordering::Relaxed);
    }
    if let Some(cookie) = cookie {
        let _ = NetworkInformation::RemoveNetworkStatusChanged(cookie);
    }
    drop(client);
    unsafe { RoUninitialize() };
}

type Round = (Vec<(String, Result<Vec<Item>, Problem>)>, Vec<String>, Vec<String>);

/// One round of every account. Each watched repository is searched with the
/// first account, in the list order, that can read it (design "Worker thread").
fn round(accounts: &mut [Account], client: Option<&Client>, repos: &[String]) -> Round {
    let mut remaining: Vec<String> = repos.to_vec();
    let mut first = Vec::new();
    let mut any = false;
    let results = accounts
        .iter_mut()
        .map(|account| {
            let result = match client {
                Some(client) => check(account, client, &mut remaining),
                None => Err((Problem::Unavailable, "WinHTTP could not start".to_string())),
            };
            // LOG AC4 to AC7: every account's round goes to the log.
            crate::log::check("GitHub", &account.login, result.as_ref().map(|_| ()).map_err(|(_, cause)| cause.clone()));
            let result = result.map_err(|(problem, _)| problem);
            if result.is_ok() {
                any = true;
                if !account.first_done {
                    account.first_done = true;
                    first.push(account.login.clone());
                }
            }
            (account.login.clone(), result)
        })
        .collect();
    // Unreadable only when an account could say so.
    let unreadable = if any { remaining } else { Vec::new() };
    (results, first, unreadable)
}

/// The accounts for the component: login and baseline, never the secret.
fn listed(accounts: &[Account]) -> Update {
    Update::Accounts(accounts.iter().map(|a| (a.login.clone(), iso(a.baseline))).collect())
}

/// Runs `fetch` with the account's access token: refreshed and tried again
/// once after an HTTP 401, then refused until a new sign-in (design D2). Also
/// used by GitHub issues' worker (spec GHI).
pub fn with_token<T>(login: &str, client: &Client, mut fetch: impl FnMut(&str) -> Result<T, GqlError>) -> Result<T, (Problem, String)> {
    for attempt in 0..2 {
        let token = accounts::token(client, login)?;
        match fetch(&token) {
            Ok(found) => return Ok(found),
            Err(GqlError::Unauthorized) if attempt == 0 => accounts::expire(login),
            Err(GqlError::Unauthorized) => {
                let cause = GqlError::Unauthorized.to_string();
                accounts::refuse(login, &cause);
                return Err((Problem::NeedsSignIn, cause));
            }
            Err(error) => return Err((Problem::Unavailable, error.to_string())),
        }
    }
    Err((Problem::Unavailable, GqlError::Unauthorized.to_string()))
}

/// One account's round, and why it failed (spec LOG).
fn check(account: &mut Account, client: &Client, remaining: &mut Vec<String>) -> Result<Vec<Item>, (Problem, String)> {
    let login = account.login.clone();
    with_token(&login, client, |token| fetch(account, client, token, remaining))
}

/// The searches, then the timelines of the new and changed items (design D3).
fn fetch(account: &mut Account, client: &Client, token: &str, remaining: &mut Vec<String>) -> Result<Vec<Item>, GqlError> {
    let login = account.login.clone();
    let mut found: Vec<(Light, Roles)> = Vec::new();
    let add = |found: &mut Vec<(Light, Roles)>, lights: Vec<Light>, roles: Roles| {
        for light in lights {
            match found.iter_mut().find(|(other, _)| other.id == light.id) {
                // Spec AC10: one item, every role.
                Some((_, known)) => *known = known.merge(roles),
                None => found.push((light, roles)),
            }
        }
    };
    for (text, roles) in graphql::role_searches(&login) {
        add(&mut found, graphql::search(client, token, &text, ROLE_PAGES)?, roles);
    }
    if !remaining.is_empty() {
        let readable = graphql::readable(client, token, remaining)?;
        let (mine, others) = split(std::mem::take(remaining), &readable);
        *remaining = others;
        for batch in mine.chunks(graphql::REPO_BATCH) {
            let watched = Roles { watched: true, ..Roles::default() };
            add(&mut found, graphql::search(client, token, &graphql::watched_search(batch), 1)?, watched);
        }
    }
    let changed = changed(&found, &account.items);
    let ids: Vec<String> = changed.iter().map(|&i| found[i].0.id.clone()).collect();
    let timelines = graphql::timelines(client, token, &ids)?;
    let mut read: HashMap<usize, Vec<graphql::Event>> =
        changed.into_iter().zip(timelines).filter_map(|(i, timeline)| Some((i, timeline?.events))).collect();
    let baseline = iso(account.baseline);
    let mut previous = std::mem::take(&mut account.items);
    for (index, (light, roles)) in found.into_iter().enumerate() {
        let entry = match read.remove(&index) {
            Some(events) => {
                let summary = summarize(&light, roles, &events, &login, &baseline);
                (light.updated_at.clone(), Item { light, roles, summary })
            }
            // Not read this round: the last summary, read again at the next round.
            None => match previous.remove(&light.id) {
                Some((read_at, item)) => (read_at, Item { light, roles, summary: item.summary }),
                None => continue,
            },
        };
        account.items.insert(entry.1.light.id.clone(), entry);
    }
    Ok(account.items.values().map(|(_, item)| item.clone()).collect())
}

/// The repositories this account reads, and the others.
fn split(repos: Vec<String>, readable: &[bool]) -> (Vec<String>, Vec<String>) {
    let (mut mine, mut others) = (Vec::new(), Vec::new());
    for (repo, ok) in repos.into_iter().zip(readable.iter().copied().chain(std::iter::repeat(false))) {
        if ok { mine.push(repo) } else { others.push(repo) }
    }
    (mine, others)
}

/// The items whose timeline is read this round, by index: the new ones and
/// those whose `updatedAt` changed (design D3).
fn changed(found: &[(Light, Roles)], previous: &HashMap<String, (String, Item)>) -> Vec<usize> {
    found
        .iter()
        .enumerate()
        .filter(|(_, (light, _))| previous.get(&light.id).is_none_or(|(read_at, _)| *read_at != light.updated_at))
        .map(|(index, _)| index)
        .collect()
}

/// The repository's own `owner/name` when an account can read it (spec AC21).
fn find_repository(accounts: &[Account], client: &Client, repo: &str) -> Result<String, RepoError> {
    for account in accounts {
        let Ok(token) = accounts::token(client, &account.login) else { continue };
        let Ok(response) = client.get(&format!("{REPOS_URL}{repo}"), Some(&token)) else { continue };
        if response.status == 200
            && let Some(name) = parse(&response.body).map(|json| string(&json, "full_name")).filter(|name| !name.is_empty())
        {
            return Ok(name);
        }
    }
    Err(RepoError::Unreadable)
}

/// The cause of a failed sign-in for the log; `None` when the user declined.
fn add_cause(error: &AddError) -> Option<String> {
    Some(match error {
        AddError::Declined | AddError::Cancelled => return None,
        AddError::Expired => "the code expired".into(),
        AddError::Failed(cause) => cause.clone(),
    })
}

/// Signs in on a short-lived thread with its own HTTP client; the code and the
/// result come back as messages, or are dropped if the worker stopped.
fn start_adding(sender: Sender<Message>, cancel: Arc<AtomicBool>) {
    let _ = std::thread::Builder::new().name("github-add-account".into()).spawn(move || {
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let code_sender = sender.clone();
        let result = match &initialized {
            Ok(()) => Client::new().map_err(|error| AddError::Failed(error.to_string())).and_then(|client| {
                auth::add(&client, CLIENT_ID, &cancel, move |code| {
                    let _ = code_sender.send(Message::Code(code));
                })
            }),
            Err(error) => Err(AddError::Failed(error.message())),
        };
        if let Err(error) = &result
            && let Some(cause) = add_cause(error)
        {
            crate::log::event(&format!("GitHub: sign-in failed: {cause}"));
        }
        let _ = sender.send(Message::Added(result));
        if initialized.is_ok() {
            unsafe { RoUninitialize() };
        }
    });
}

/// Calls `back` whenever the internet connection becomes available (spec
/// AC24); also used by GitHub issues' worker (spec GHI). The cookie removes
/// the handler with `NetworkInformation::RemoveNetworkStatusChanged`.
pub fn watch_network(back: impl Fn() + Send + 'static) -> Option<i64> {
    let handler = NetworkStatusChangedEventHandler::new(move |_| {
        if internet_available() {
            back();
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
    use crate::github::graphql::Kind;
    use crate::github::news::tests::light;

    #[test]
    fn rounds_every_minute() {
        // GHB AC5 to AC8: within 60 seconds.
        assert!(PERIOD <= Duration::from_secs(60));
    }

    #[test]
    fn accounts_listed_with_their_baseline() {
        let Update::Accounts(list) = listed(&[Account::new(("octo".into(), 0))]) else { panic!("accounts") };
        assert_eq!(list, [("octo".to_string(), "1970-01-01T00:00:00Z".to_string())]);
    }

    #[test]
    fn timelines_read_only_for_new_or_changed_items() {
        // Design D3, T1: every event changes `updatedAt`.
        let mut moved = light("B", Kind::Issue, "bob", "2026-12-02T10:00:00Z");
        let previous: HashMap<String, (String, Item)> = [light("A", Kind::Issue, "bob", "2026-12-02T10:00:00Z"), moved.clone()]
            .into_iter()
            .map(|light| (light.id.clone(), (light.updated_at.clone(), Item { light, ..Item::default() })))
            .collect();
        moved.updated_at = "2026-12-03T10:00:00Z".into();
        let found = vec![
            (light("A", Kind::Issue, "bob", "2026-12-02T10:00:00Z"), Roles::default()),
            (moved, Roles::default()),
            (light("C", Kind::Issue, "bob", "2026-12-02T10:00:00Z"), Roles::default()),
        ];
        assert_eq!(changed(&found, &previous), [1, 2]);
        assert_eq!(changed(&found, &HashMap::new()), [0, 1, 2]);
    }

    #[test]
    fn fixed_data_has_seven_new_items() {
        // GHB AC25, T6: the measurement's data set, through the parsers.
        use crate::fixed_data::answers::{GITHUB_TOKEN, GITHUB_USER, test_body};
        use crate::github::news::{Shown, count};
        let answer = |query: &str, variables: &str| {
            let body = format!("{{\"query\":{},\"variables\":{variables}}}", graphql::quote(query));
            graphql::data(&parse(&test_body("POST", "/graphql", &body, GITHUB_TOKEN)).unwrap(), 200, true).unwrap()
        };
        let mut found: Vec<(Light, Roles)> = Vec::new();
        for (text, roles) in graphql::role_searches(GITHUB_USER) {
            let data = answer("query { search(type: ISSUE, query: $q) }", &format!("{{\"q\":{}}}", graphql::quote(&text)));
            for light in graphql::search_nodes(&graphql::object(&data, "search").unwrap()) {
                found.push((light, roles));
            }
        }
        let ids: Vec<String> = found.iter().map(|(light, _)| light.id.clone()).collect();
        let (text, variables) = graphql::timelines_query(&ids, false);
        let timelines = graphql::batch_events(&answer(&text, &variables), ids.len());
        let items: Vec<Item> = found
            .into_iter()
            .zip(timelines)
            .map(|((light, roles), timeline)| {
                let summary = summarize(&light, roles, &timeline.unwrap().events, GITHUB_USER, "1970-01-01T00:00:00Z");
                Item { light, roles, summary }
            })
            .collect();
        let shown: Vec<Shown> = items
            .iter()
            .map(|item| Shown { account: GITHUB_USER, item, new: crate::github::news::trigger(item, GITHUB_USER, "1970-01-01T00:00:00Z", None, false) })
            .collect();
        assert_eq!((items.len(), count(&shown)), (7, 7));
    }

    #[test]
    fn repositories_go_to_the_first_account_that_reads_them() {
        let (mine, others) = split(vec!["a/b".into(), "c/d".into(), "e/f".into()], &[true, false]);
        assert_eq!((mine, others), (vec!["a/b".to_string()], vec!["c/d".to_string(), "e/f".to_string()]));
    }

    #[test]
    fn read_only_requests() {
        // GHB AC28, design D1: the only requests of the component are the
        // GraphQL queries, the device flow, the token refresh and
        // `GET /repos/{owner}/{name}`; GHI AC8: GitHub issues' too.
        let sources = [
            include_str!("accounts.rs"),
            include_str!("auth.rs"),
            include_str!("graphql.rs"),
            include_str!("worker.rs"),
            include_str!("mod.rs"),
            include_str!("../github_issues/issues.rs"),
            include_str!("../github_issues/worker.rs"),
        ];
        let allowed = [graphql::ENDPOINT, auth::DEVICE_CODE_URL, auth::TOKEN_URL, REPOS_URL];
        for source in sources {
            let code = source.split("#[cfg(test)]").next().unwrap_or_default();
            for (index, _) in code.match_indices("\"https://api.github.com").chain(code.match_indices("\"https://github.com/login")) {
                let literal = code[index + 1..].split('"').next().unwrap_or_default();
                assert!(allowed.contains(&literal), "request to {literal}");
            }
            // GraphQL: queries only.
            assert!(!code.contains("mutation"), "a GraphQL mutation");
            // HTTP: no method but GET and POST, POST only to the allowed endpoints.
            for method in ["put(", "patch(", "delete("] {
                assert!(!code.contains(&format!(".{method}")), "HTTP {method}");
            }
            for (index, _) in code.match_indices(".post_json(") {
                assert!(code[index..].starts_with(".post_json(ENDPOINT"), "post_json elsewhere");
            }
            for (index, _) in code.match_indices(".post_form(") {
                let call = &code[index..];
                assert!(call.starts_with(".post_form(DEVICE_CODE_URL") || call.starts_with(".post_form(TOKEN_URL"), "post_form elsewhere");
            }
            for (index, _) in code.match_indices("client.get(") {
                assert!(code[index..].starts_with("client.get(&format!(\"{REPOS_URL}"), "GET elsewhere");
            }
        }
    }
}
