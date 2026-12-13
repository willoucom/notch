//! `github_issues` worker thread (spec GHI, design D4): every account's
//! issues, off the UI thread, with one WinHTTP session. It sleeps in
//! `recv_timeout` between rounds. The accounts and their tokens are GitHub's
//! (`crate::github::accounts`, design D1), which tells it of every change
//! (design D2).

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Instant;

use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use super::issues::issue;
use crate::components::issues::{Issue, Sets};
use crate::github::accounts;
use crate::github::graphql::{self, GqlError, Kind, Light, Timeline};
use crate::github::worker::{PERIOD, Problem, ROLE_PAGES, watch_network, with_token};
use crate::http::Client;

pub enum Command {
    /// A round now (resumed).
    CheckNow,
    /// The sets checked in the settings panel.
    Sets(Sets),
}

pub enum Update {
    /// The accounts signed in under GitHub, sorted by login.
    Accounts(Vec<String>),
    /// One round, every account in the order of `Accounts`. `first`: the
    /// accounts whose first round has just ended (no notification, ISS AC16).
    Round { accounts: Vec<(String, Result<Vec<Issue>, Problem>)>, first: Vec<String> },
}

enum Message {
    Command(Command),
    NetworkBack,
    AccountsChanged,
    Stop,
}

/// The component's handle on the thread. Dropping it stops the thread without
/// waiting for a request in progress.
pub struct Worker {
    sender: Sender<Message>,
}

impl Worker {
    /// `post` hands an update to the component and returns false once it is
    /// gone. `sets`: the checked sets at start.
    pub fn start(post: impl Fn(Update) -> bool + Send + 'static, sets: Sets) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let own = sender.clone();
        std::thread::Builder::new().name("github_issues".into()).spawn(move || run(receiver, own, post, sets))?;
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
    login: String,
    /// The issues by node id, with the `updatedAt` they were read at.
    issues: HashMap<String, (String, Issue)>,
    first_done: bool,
}

/// The worker's accounts after a change of GitHub's: those still signed in
/// keep their issues.
fn relist(previous: Vec<Account>) -> Vec<Account> {
    let mut previous = previous;
    accounts::list()
        .into_iter()
        .map(|(login, _)| match previous.iter().position(|account| account.login == login) {
            Some(index) => previous.swap_remove(index),
            None => Account { login, issues: HashMap::new(), first_done: false },
        })
        .collect()
}

fn listed(accounts: &[Account]) -> Update {
    Update::Accounts(accounts.iter().map(|account| account.login.clone()).collect())
}

fn run(receiver: Receiver<Message>, sender: Sender<Message>, post: impl Fn(Update) -> bool, mut sets: Sets) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return;
    }
    let network = sender.clone();
    let cookie = watch_network(move || {
        let _ = network.send(Message::NetworkBack);
    });
    let watcher = sender.clone();
    let watched = accounts::watch(Box::new(move || watcher.send(Message::AccountsChanged).is_ok()));
    let mut client: Option<Client> = None;
    let mut accounts = relist(Vec::new());
    post(listed(&accounts));
    let mut due = Instant::now();
    // A set was checked again: the next round, run with it, notifies nothing (ISS AC23).
    let mut rechecked = false;
    'run: loop {
        // With no set checked, no issue is read (ISS AC19).
        if due <= Instant::now() && sets.any() {
            if client.is_none() {
                client = Client::new().ok();
            }
            let (round, mut first) = round(&mut accounts, client.as_ref(), sets);
            if std::mem::take(&mut rechecked) {
                first = accounts.iter().map(|account| account.login.clone()).collect();
            }
            if !post(Update::Round { accounts: round, first }) {
                break;
            }
            due = Instant::now() + PERIOD;
            // What the round freed goes back to Windows (spec SKL, design D15).
            crate::memory::give_back();
        } else if due <= Instant::now() {
            due = Instant::now() + PERIOD;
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
                Message::Command(Command::Sets(checked)) => {
                    rechecked |= rechecks(sets, checked);
                    sets = checked;
                    due = Instant::now();
                }
                // GHI AC3: a removed account leaves at once, an added one is read now.
                Message::AccountsChanged => {
                    accounts = relist(accounts);
                    post(listed(&accounts));
                    due = Instant::now();
                }
                Message::Stop => break 'run,
            }
        }
    }
    accounts::unwatch(watched);
    if let Some(cookie) = cookie {
        let _ = NetworkInformation::RemoveNetworkStatusChanged(cookie);
    }
    drop(client);
    unsafe { RoUninitialize() };
}

/// Whether `checked` checks a set again that `previous` had unchecked.
fn rechecks(previous: Sets, checked: Sets) -> bool {
    (checked.mine && !previous.mine) || (checked.commented && !previous.commented) || (checked.mentioned && !previous.mentioned)
}

type Round =(Vec<(String, Result<Vec<Issue>, Problem>)>, Vec<String>);

fn round(accounts: &mut [Account], client: Option<&Client>, sets: Sets) -> Round {
    let mut first = Vec::new();
    let results = accounts
        .iter_mut()
        .filter_map(|account| {
            let login = account.login.clone();
            let result = match client {
                Some(client) => with_token(&login, client, |token| fetch(account, client, token, sets)),
                None => Err((Problem::Unavailable, "WinHTTP could not start".to_string())),
            };
            // Removed under GitHub meanwhile: it leaves with the next list (design D2).
            if result.is_err() && !accounts::list().iter().any(|(listed, _)| *listed == login) {
                return None;
            }
            // LOG AC4 to AC7: every account's round goes to the log.
            crate::log::check("GitHub issues", &login, result.as_ref().map(|_| ()).map_err(|(_, cause)| cause.clone()));
            let result = result.map_err(|(problem, _)| problem);
            if result.is_ok() && !account.first_done {
                account.first_done = true;
                first.push(login.clone());
            }
            Some((login, result))
        })
        .collect();
    (results, first)
}

/// The searches of the checked sets, with the set each gives (design D4).
fn searches(login: &str, checked: Sets) -> Vec<(String, Sets)> {
    let mut searches = Vec::new();
    if checked.mine {
        let mine = Sets { mine: true, ..Sets::default() };
        searches.push((format!("is:issue is:open author:{login}"), mine));
        searches.push((format!("is:issue is:open assignee:{login}"), mine));
    }
    if checked.commented {
        searches.push((format!("is:issue is:open commenter:{login}"), Sets { commented: true, ..Sets::default() }));
    }
    if checked.mentioned {
        searches.push((format!("is:issue is:open mentions:{login}"), Sets { mentioned: true, ..Sets::default() }));
    }
    searches
}

/// The searches, then the issues new or changed since they were read (design D4).
fn fetch(account: &mut Account, client: &Client, token: &str, sets: Sets) -> Result<Vec<Issue>, GqlError> {
    let mut found: Vec<(Light, Sets)> = Vec::new();
    for (text, set) in searches(&account.login, sets) {
        add_issues(&mut found, graphql::search_issues(client, token, &text, ROLE_PAGES)?, set);
    }
    let ids: Vec<String> = changed(&found, &account.issues);
    let timelines = graphql::issue_timelines(client, token, &ids)?;
    let read: HashMap<String, Timeline> = ids.into_iter().zip(timelines).filter_map(|(id, timeline)| Some((id, timeline?))).collect();
    Ok(merge(account, found, &read))
}

/// The issues of one search: only issues reach the display (ISS AC7).
fn add_issues(found: &mut Vec<(Light, Sets)>, lights: Vec<Light>, set: Sets) {
    for light in lights.into_iter().filter(|light| light.kind == Kind::Issue) {
        add(found, light, set);
    }
}

/// An issue found by several searches is kept once, with every set (ISS AC6).
fn add(found: &mut Vec<(Light, Sets)>, light: Light, set: Sets) {
    match found.iter_mut().find(|(known, _)| known.id == light.id) {
        Some((_, known)) => {
            known.mine |= set.mine;
            known.commented |= set.commented;
            known.mentioned |= set.mentioned;
        }
        None => found.push((light, set)),
    }
}

/// The issues read again this round: the new ones and those whose `updatedAt`
/// changed (GHB design D3).
fn changed(found: &[(Light, Sets)], previous: &HashMap<String, (String, Issue)>) -> Vec<String> {
    found
        .iter()
        .filter(|(light, _)| previous.get(&light.id).is_none_or(|(read_at, _)| *read_at != light.updated_at))
        .map(|(light, _)| light.id.clone())
        .collect()
}

/// The account's issues after a round: read again when their timeline was,
/// else the last known with their sets of this round; an issue no longer
/// found was closed (ISS AC8).
fn merge(account: &mut Account, found: Vec<(Light, Sets)>, read: &HashMap<String, Timeline>) -> Vec<Issue> {
    let mut previous = std::mem::take(&mut account.issues);
    for (light, sets) in found {
        let entry = match (read.get(&light.id), previous.remove(&light.id)) {
            (Some(timeline), _) => (light.updated_at.clone(), issue(&light, sets, timeline, &account.login)),
            (None, Some((read_at, known))) => (read_at, Issue { sets, ..known }),
            (None, None) => continue,
        };
        account.issues.insert(light.id, entry);
    }
    account.issues.values().map(|(_, issue)| issue.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::news::tests::light;

    #[test]
    fn a_set_checked_again_quiets_the_next_round() {
        // ISS AC23: only a set checked again quiets the next round.
        let mine = Sets { mine: true, ..Sets::default() };
        let both = Sets { commented: true, ..mine };
        assert!(rechecks(mine, both));
        assert!(!rechecks(both, mine));
        assert!(!rechecks(both, both));
    }

    #[test]
    fn searches_of_the_checked_sets_only() {
        // Design D4, ISS AC19.
        let all = Sets { mine: true, commented: true, mentioned: true };
        let texts: Vec<String> = searches("octo", all).into_iter().map(|(text, _)| text).collect();
        assert_eq!(
            texts,
            ["is:issue is:open author:octo", "is:issue is:open assignee:octo", "is:issue is:open commenter:octo", "is:issue is:open mentions:octo"]
        );
        let commented: Vec<String> = searches("octo", Sets { commented: true, ..Sets::default() }).into_iter().map(|(text, _)| text).collect();
        assert_eq!(commented, ["is:issue is:open commenter:octo"]);
        assert!(searches("octo", Sets::default()).is_empty());
    }

    #[test]
    fn fixed_data_fills_every_column() {
        // GHI AC6, T7: `99+` on the counter and "N more" at the bottom of
        // every column of the "GitHub issues" tab.
        use crate::components::issues::{self, Column, Source};
        use crate::components::kanban_board::MAX_ROWS;
        use crate::fixed_data::answers::{GITHUB_TOKEN, GITHUB_USER, test_body};
        let answer = |query: &str, variables: &str| {
            let body = format!("{{\"query\":{},\"variables\":{variables}}}", graphql::quote(query));
            graphql::data(&graphql::parse(&test_body("POST", "/graphql", &body, GITHUB_TOKEN)).unwrap(), 200, true).unwrap()
        };
        let all = Sets { mine: true, commented: true, mentioned: true };
        let mut found: Vec<(Light, Sets)> = Vec::new();
        for (text, set) in searches(GITHUB_USER, all) {
            let data = answer("query { search(type: ISSUE, query: $q) }", &format!("{{\"q\":{}}}", graphql::quote(&text)));
            add_issues(&mut found, graphql::search_nodes(&graphql::object(&data, "search").unwrap()), set);
        }
        let ids: Vec<String> = found.iter().map(|(light, _)| light.id.clone()).collect();
        let (text, variables) = graphql::timelines_query(&ids, true);
        let read: HashMap<String, Timeline> =
            ids.into_iter().zip(graphql::batch_events(&answer(&text, &variables), found.len())).map(|(id, timeline)| (id, timeline.unwrap())).collect();
        let mut account = Account { login: GITHUB_USER.into(), issues: HashMap::new(), first_done: false };
        let list = merge(&mut account, found, &read);
        let placed = issues::place(&[Source { account: GITHUB_USER, me: GITHUB_USER, issues: &list }], all);
        assert_eq!(issues::counter(issues::count(&placed)).as_deref(), Some("99+"));
        for column in Column::ALL {
            assert!(issues::ordered(&placed, column).len() > MAX_ROWS, "{}", column.name());
        }
    }

    #[test]
    fn the_scenario_round_by_round() {
        // SKL AC67, AC68, LOG AC17: the scenario's rounds give the lines
        // `scripts/scenario.ps1` expects, without the island.
        use crate::components::issues::{self, Seen, Source};
        use crate::fixed_data::answers::{DataSet, GITHUB_TOKEN, GITHUB_USER, TEST_LAUNCH};
        let data = DataSet::new(TEST_LAUNCH, "1.0.0").scenario();
        let answer = |query: &str, variables: &str| {
            let body = format!("{{\"query\":{},\"variables\":{variables}}}", graphql::quote(query));
            let text = data.answer("POST", "/graphql", &body, GITHUB_TOKEN).expect("an answer").body;
            graphql::data(&graphql::parse(&text).unwrap(), 200, true).unwrap()
        };
        let all = Sets { mine: true, commented: true, mentioned: true };
        let mut account = Account { login: GITHUB_USER.into(), issues: HashMap::new(), first_done: false };
        let (mut seen, mut columns) = (Seen::new(), HashMap::new());
        let mut rounds = Vec::new();
        for round in 1..=5 {
            let mut found: Vec<(Light, Sets)> = Vec::new();
            for (text, set) in searches(GITHUB_USER, all) {
                let data = answer("query { search(type: ISSUE, query: $q) }", &format!("{{\"q\":{}}}", graphql::quote(&text)));
                add_issues(&mut found, graphql::search_nodes(&graphql::object(&data, "search").unwrap()), set);
            }
            let ids = changed(&found, &account.issues);
            let (text, variables) = graphql::timelines_query(&ids, true);
            let read: HashMap<String, Timeline> = if ids.is_empty() {
                HashMap::new()
            } else {
                ids.iter().cloned().zip(graphql::batch_events(&answer(&text, &variables), ids.len())).map(|(id, timeline)| (id, timeline.unwrap())).collect()
            };
            let list = merge(&mut account, found, &read);
            let placed = issues::place(&[Source { account: GITHUB_USER, me: GITHUB_USER, issues: &list }], all);
            let quiet = if round == 1 { vec![GITHUB_USER.to_string()] } else { Vec::new() };
            let entered = issues::entered(&columns, &placed, &quiet);
            let mut lines: Vec<String> = issues::notice_line("GitHub issues", &entered).into_iter().collect();
            let (changes, now) = issues::changes("GitHub issues", &seen, &placed);
            lines.extend(changes);
            lines.sort();
            columns = issues::columns(&placed);
            seen = now;
            rounds.push(lines);
        }
        let line = |text: &str| format!("GitHub issues, someone: {text}");
        assert_eq!(rounds[0], [line("acme/app #1 enters Waiting"), line("acme/app #3 enters Waiting")]);
        assert_eq!(rounds[1], [line("acme/app #1 moves from Waiting to Reply expected"), line("notification Reply expected, acme/app #1")]);
        assert_eq!(
            rounds[2],
            [line("acme/app #2 enters Reply expected"), line("acme/app #3 moves from Waiting to Reply expected"), line("notification Reply expected, acme/app #2, and 1 more")]
        );
        assert_eq!(rounds[3], [line("acme/app #1 moves from Reply expected to Waiting")]);
        assert_eq!(rounds[4], [line("acme/app #3 leaves the tab")]);
        assert!(rounds.iter().flatten().all(|line| !line.contains("#4")));
    }

    #[test]
    fn only_issues_are_kept() {
        // ISS AC7: a pull request found by a search is left out.
        let mut found = Vec::new();
        let mine = Sets { mine: true, ..Sets::default() };
        add_issues(&mut found, vec![light("P1", Kind::PullRequest, "me", "2026-12-02T10:00:00Z"), light("I1", Kind::Issue, "me", "2026-12-02T10:00:00Z")], mine);
        assert_eq!(found.iter().map(|(light, _)| light.id.as_str()).collect::<Vec<_>>(), ["I1"]);
    }

    #[test]
    fn found_twice_kept_once_with_both_sets() {
        // ISS AC6.
        let mut found = Vec::new();
        let one = light("I1", Kind::Issue, "me", "2026-12-02T10:00:00Z");
        add(&mut found, one.clone(), Sets { mine: true, ..Sets::default() });
        add(&mut found, one, Sets { commented: true, ..Sets::default() });
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, Sets { mine: true, commented: true, mentioned: false });
    }

    #[test]
    fn read_again_only_when_changed_and_gone_when_closed() {
        // Design D4: an issue not read again keeps its facts with the sets of
        // this round; ISS AC8: an issue no longer found leaves.
        let mut account = Account { login: "me".into(), issues: HashMap::new(), first_done: false };
        let mine = Sets { mine: true, ..Sets::default() };
        let (one, two) = (light("I1", Kind::Issue, "me", "2026-12-02T10:00:00Z"), light("I2", Kind::Issue, "bob", "2026-12-02T10:00:00Z"));
        let found = vec![(one.clone(), mine), (two, mine)];
        assert_eq!(changed(&found, &account.issues), ["I1", "I2"]);
        let read: HashMap<String, Timeline> = [("I1".to_string(), Timeline::default()), ("I2".to_string(), Timeline::default())].into();
        assert_eq!(merge(&mut account, found, &read).len(), 2);
        let commented = Sets { commented: true, ..mine };
        let found = vec![(one, commented)];
        assert!(changed(&found, &account.issues).is_empty());
        let kept = merge(&mut account, found, &HashMap::new());
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].id.as_str(), kept[0].sets), ("I1", commented));
    }
}
