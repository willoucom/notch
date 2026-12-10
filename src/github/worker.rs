//! `github` worker thread (design "Worker thread"): every account's tokens
//! and rounds, off the UI thread, with one WinHTTP session. It sleeps in
//! `recv_timeout` between rounds. A sign-in runs on a short-lived thread of
//! its own, so that the other accounts keep their rounds meanwhile; the worker
//! alone writes the kept sign-ins.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use super::auth::{self, AddError, Added, Code, RefreshError};
use super::graphql::{self, GqlError, Light, Roles, parse, string};
use super::news::{Item, summarize};
use super::store::{self, Kept};
use super::{CLIENT_ID, iso, parse_repository};
use crate::http::Client;

/// Delay between two rounds (spec "Checking").
const PERIOD: Duration = Duration::from_secs(60);
/// An access token this close to its expiry is refreshed first (design "Worker thread").
const EXPIRY_MARGIN: Duration = Duration::from_secs(300);
/// Pages of 100 read per role search.
const ROLE_PAGES: u32 = 10;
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

struct Account {
    kept: Kept,
    access: Option<(String, Instant)>,
    /// GitHub refused the kept sign-in: no request until it signs in again.
    refused: Option<String>,
    /// The tracked items by node id, with the `updatedAt` their timeline was read at.
    items: HashMap<String, (String, Item)>,
    first_done: bool,
}

impl Account {
    fn new(kept: Kept) -> Self {
        Self { kept, access: None, refused: None, items: HashMap::new(), first_done: false }
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
}

fn run(receiver: Receiver<Message>, sender: Sender<Message>, post: impl Fn(Update) -> bool, mut repos: Vec<String>) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return;
    }
    let cookie = watch_network(sender.clone());
    let mut signing: Option<Arc<AtomicBool>> = None;
    let mut client: Option<Client> = None;
    let mut accounts: Vec<Account> = store::load_all().into_iter().map(Account::new).collect();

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
                    store::delete(&login);
                    crate::log::forget("GitHub", Some(&login));
                    accounts.retain(|account| account.kept.login != login);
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
                        (Some(repo), Some(client)) => find_repository(&mut accounts, client, &repo),
                        (Some(_), None) => Err(RepoError::Unreadable),
                    };
                    post(Update::Repository(result));
                }
                Message::Command(Command::Forget) => {
                    store::delete_all();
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
                    // A failure to keep it only costs a sign-in at the next launch.
                    let _ = store::save(&kept);
                    let mut account = Account::new(kept);
                    account.access = Some((added.tokens.access, Instant::now() + added.tokens.expires_in));
                    insert(&mut accounts, account);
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
            crate::log::check("GitHub", &account.kept.login, result.as_ref().map(|_| ()).map_err(|(_, cause)| cause.clone()));
            let result = result.map_err(|(problem, _)| problem);
            if result.is_ok() {
                any = true;
                if !account.first_done {
                    account.first_done = true;
                    first.push(account.kept.login.clone());
                }
            }
            (account.kept.login.clone(), result)
        })
        .collect();
    // Unreadable only when an account could say so.
    let unreadable = if any { remaining } else { Vec::new() };
    (results, first, unreadable)
}

/// The accounts for the component: login and baseline, never the secret.
fn listed(accounts: &[Account]) -> Update {
    Update::Accounts(accounts.iter().map(|a| (a.kept.login.clone(), iso(a.kept.baseline))).collect())
}

/// Puts an account in its place, sorted; an account added again replaces
/// itself (spec AC3).
fn insert(accounts: &mut Vec<Account>, account: Account) {
    accounts.retain(|other| !other.kept.login.eq_ignore_ascii_case(&account.kept.login));
    let at = accounts.partition_point(|other| other.kept.login < account.kept.login);
    accounts.insert(at, account);
}

/// One account's round, and why it failed (spec LOG).
fn check(account: &mut Account, client: &Client, remaining: &mut Vec<String>) -> Result<Vec<Item>, (Problem, String)> {
    if let Some(cause) = &account.refused {
        return Err((Problem::NeedsSignIn, cause.clone()));
    }
    for attempt in 0..2 {
        let token = access(account, client)?;
        match fetch(account, client, &token, remaining) {
            Ok(items) => return Ok(items),
            Err(GqlError::Unauthorized) if attempt == 0 => account.access = None,
            Err(GqlError::Unauthorized) => {
                let cause = GqlError::Unauthorized.to_string();
                account.refused = Some(cause.clone());
                return Err((Problem::NeedsSignIn, cause));
            }
            Err(error) => return Err((Problem::Unavailable, error.to_string())),
        }
    }
    Err((Problem::Unavailable, GqlError::Unauthorized.to_string()))
}

/// The searches, then the timelines of the new and changed items (design D3).
fn fetch(account: &mut Account, client: &Client, token: &str, remaining: &mut Vec<String>) -> Result<Vec<Item>, GqlError> {
    let login = account.kept.login.clone();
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
        changed.into_iter().zip(timelines).filter_map(|(i, events)| Some((i, events?))).collect();
    let baseline = iso(account.kept.baseline);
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

/// A valid access token, refreshed when needed. The new refresh token is kept
/// before the access token is used (design D2).
fn access(account: &mut Account, client: &Client) -> Result<String, (Problem, String)> {
    if let Some((token, expiry)) = &account.access
        && *expiry > Instant::now() + EXPIRY_MARGIN
    {
        return Ok(token.clone());
    }
    match auth::refresh(client, CLIENT_ID, &account.kept.refresh) {
        Ok(tokens) => {
            if let Some(refresh) = tokens.refresh {
                account.kept.refresh = refresh;
                let _ = store::save(&account.kept);
            }
            account.access = Some((tokens.access.clone(), Instant::now() + tokens.expires_in));
            Ok(tokens.access)
        }
        Err(RefreshError::Refused(cause)) => {
            let cause = format!("sign-in refused: {cause}");
            account.refused = Some(cause.clone());
            Err((Problem::NeedsSignIn, cause))
        }
        Err(RefreshError::Unavailable(cause)) => Err((Problem::Unavailable, cause)),
    }
}

/// The repository's own `owner/name` when an account can read it (spec AC21).
fn find_repository(accounts: &mut [Account], client: &Client, repo: &str) -> Result<String, RepoError> {
    for account in accounts.iter_mut().filter(|account| account.refused.is_none()) {
        let Ok(token) = access(account, client) else { continue };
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

/// Starts a round whenever the internet connection becomes available (spec AC24).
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
    use crate::github::graphql::Kind;
    use crate::github::news::tests::light;

    fn account(login: &str, refresh: &str) -> Account {
        Account::new(Kept { login: login.into(), refresh: refresh.into(), baseline: 0 })
    }

    #[test]
    fn rounds_every_minute() {
        // GHB AC5 to AC8: within 60 seconds.
        assert!(PERIOD <= Duration::from_secs(60));
    }

    #[test]
    fn accounts_listed_without_their_secret() {
        let Update::Accounts(list) = listed(&[account("octo", "ghr_secret")]) else { panic!("accounts") };
        assert_eq!(list, [("octo".to_string(), "1970-01-01T00:00:00Z".to_string())]);
    }

    #[test]
    fn account_added_again_is_listed_once() {
        // GHB AC3; the list stays sorted.
        let mut accounts = Vec::new();
        insert(&mut accounts, account("zed", "1"));
        insert(&mut accounts, account("amy", "2"));
        insert(&mut accounts, account("zed", "3"));
        let logins: Vec<&str> = accounts.iter().map(|a| a.kept.login.as_str()).collect();
        assert_eq!(logins, ["amy", "zed"]);
        assert_eq!(accounts[1].kept.refresh, "3");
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
        let (text, variables) = graphql::timelines_query(&ids);
        let events = graphql::batch_events(&answer(&text, &variables), ids.len());
        let items: Vec<Item> = found
            .into_iter()
            .zip(events)
            .map(|((light, roles), events)| {
                let summary = summarize(&light, roles, &events.unwrap(), GITHUB_USER, "1970-01-01T00:00:00Z");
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
        // `GET /repos/{owner}/{name}`.
        let sources = [include_str!("auth.rs"), include_str!("graphql.rs"), include_str!("worker.rs"), include_str!("mod.rs")];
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
