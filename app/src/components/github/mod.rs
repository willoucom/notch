//! `github` component (spec GHB): the issues and pull requests of the
//! signed-in GitHub accounts, as a counter of new items in the collapsed
//! island and three columns in its tab.
//!
//! The UI thread only draws and reacts; the `github` worker thread signs in,
//! queries GitHub and posts rounds.

mod board;
pub mod columns;

use std::any::Any;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

use super::list::{self, Brushes, Text};
use super::notifications::Notification;
use super::{Component, Descriptor, Extras, Frame, Host, ListDescriptor, OptionDescriptor, Point, Poster, Response, SystemEvent};
use crate::github::auth::AddError;
use crate::github::news::{self, Item, Key, Shown};
use crate::github::store;
use crate::github::worker::{Command, Problem, RepoError, Update, Worker};
use crate::github::{self as service, iso};
use board::{Action, Board, SignInRow, View};

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "github",
    name: "GitHub",
    // Enabling it signs in: only on the user's request.
    enabled_by_default: false,
    options: &[OptionDescriptor { id: "notify", name: "Notify", default: true }],
    accounts: true,
    extras: Extras {
        texts: &[],
        items: None,
        entries: Some(ListDescriptor { id: "repos", name: "Watched repositories" }),
        memory: Some("opened"),
    },
    create: Github::create,
};
/// Index of the "notify" option.
const NOTIFY: usize = 0;
/// "Bulleted list" glyph of Segoe Fluent Icons and Segoe MDL2 Assets (design
/// D10); GitHub issues' icon too (spec GHI, design D8).
pub const GLYPH: u16 = 0xE8FD;
/// After the repository in the panel's list (design "Settings").
const UNREADABLE: &str = " (unreadable)";

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Waiting,
    Ready,
    Problem(Problem),
}

struct Account {
    login: String,
    /// ISO time the account was added (design D4).
    baseline: String,
    status: Status,
    /// The last round failed (network, GitHub): the items are the last known.
    stale: bool,
    items: Vec<Item>,
}

/// Posted by a notification's click: the item opened (spec AC17).
struct Opened {
    account: String,
    id: String,
}

struct Github {
    poster: Poster,
    worker: Worker,
    text: Text,
    brushes: Option<Brushes>,
    notify: bool,
    accounts: Vec<Account>,
    /// Watched repositories: `owner/name` and the Unix time each was added.
    repos: Vec<(String, i64)>,
    unreadable: Vec<String>,
    /// Watched-repository issues opened from Notch: `(login, node id)` (spec AC29).
    opened: Vec<(String, String)>,
    /// The new items at the last round and their trigger times (spec "Notifications").
    news: HashMap<Key, String>,
    count: usize,
    count_width: f32,
    board: Option<Board>,
    generation: u64,
    /// Enabled by the user: with no kept account, "Add account" starts (spec AC27).
    add_if_none: bool,
    /// For the settings panel.
    add_result: Option<std::result::Result<(), String>>,
    code: Option<String>,
    entry_result: Option<std::result::Result<(), String>>,
    lists_changed: bool,
}

impl Github {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let repos: Vec<(String, i64)> = host.entries.iter().filter_map(|entry| decode_repo(entry)).collect();
        let opened = host.memory.iter().filter_map(|entry| entry.split_once(':')).map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let poster = host.poster;
        let names = repos.iter().map(|(name, _)| name.clone()).collect();
        let worker = Worker::start(move |update: Update| poster.post(Box::new(update)), names).map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self {
            poster: host.poster,
            worker,
            text: Text::new(host.scale)?,
            brushes: None,
            notify: host.options.get(NOTIFY).copied().unwrap_or(true),
            accounts: Vec::new(),
            repos,
            unreadable: Vec::new(),
            opened,
            news: HashMap::new(),
            count: 0,
            count_width: 0.0,
            board: None,
            generation: 0,
            add_if_none: host.by_user,
            add_result: None,
            code: None,
            entry_result: None,
            lists_changed: false,
        }))
    }

    fn shown(&self) -> Vec<Shown<'_>> {
        shown(&self.accounts, &self.repos, &self.opened)
    }

    fn errors(&self) -> Vec<SignInRow> {
        error_rows(&self.accounts)
    }

    /// Counter and tab after a change of the items.
    fn changed(&mut self) -> Response {
        self.count = news::count(&self.shown());
        self.count_width = news::counter(self.count).map_or(0.0, |counter| self.text.label_width(&counter));
        self.generation += 1;
        Response { lists: std::mem::take(&mut self.lists_changed), ..Response::RELAYOUT }
    }

    fn round(&mut self, round: Vec<(String, std::result::Result<Vec<Item>, Problem>)>, first: Vec<String>, unreadable: Vec<String>) -> Response {
        let mut quiet = first;
        for (login, result) in round {
            let Some(account) = self.accounts.iter_mut().find(|account| account.login == login) else { continue };
            if apply(account, result) {
                quiet.push(login);
            }
        }
        if self.unreadable != unreadable {
            self.unreadable = unreadable;
            self.lists_changed = true;
        }
        // Spec "New items": only the issues still tracked are remembered.
        let before = self.opened.len();
        let accounts = &self.accounts;
        self.opened.retain(|(login, id)| {
            accounts.iter().any(|a| a.login == *login && (a.status != Status::Ready || a.items.iter().any(|item| item.light.id == *id)))
        });
        self.lists_changed |= self.opened.len() != before;
        let shown = self.shown();
        let entered = news::entered(&self.news, &shown, &quiet);
        let notification = notice(self.notify, &entered).map(|notice| self.notification(notice));
        self.news = news::news(&shown);
        Response { notifications: notification.into_iter().collect(), ..self.changed() }
    }

    /// The island's notification for `notice`; a click opens its item, with
    /// the same effect on "new" as a click in the tab.
    fn notification(&self, notice: Notice) -> Notification {
        let (link, poster, account, id, watched) = (notice.link, self.poster, notice.account, notice.id, notice.watched);
        Notification {
            title: notice.title,
            note: notice.note,
            text: notice.text,
            click: Some(Box::new(move || {
                service::open_link(&link);
                if watched {
                    poster.post(Box::new(Opened { account: account.clone(), id: id.clone() }));
                }
            })),
        }
    }

    /// Opened from Notch: an issue only in watched repositories is no longer new (spec AC29).
    fn opened(&mut self, account: String, id: String) -> Response {
        let watched_only = self
            .accounts
            .iter()
            .filter(|a| a.login == account)
            .flat_map(|a| &a.items)
            .any(|item| item.light.id == id && columns::column(&item.roles) == columns::Column::Watched);
        if !watched_only || self.opened.contains(&(account.clone(), id.clone())) {
            return Response::NONE;
        }
        self.opened.push((account, id));
        self.lists_changed = true;
        self.news = news::news(&self.shown());
        self.changed()
    }

    fn indicator(&self) -> Option<bool> {
        indicator(self.count, &self.accounts)
    }

    /// "Add account": the worker starts the device flow; the panel shows the
    /// code once GitHub gives it.
    fn start_sign_in(&mut self) -> Response {
        self.worker.send(Command::AddAccount);
        self.code = Some(String::new());
        Response { accounts: true, ..Response::NONE }
    }
}

/// `owner/name@added`; `None` when unreadable.
fn decode_repo(entry: &str) -> Option<(String, i64)> {
    let (name, added) = entry.rsplit_once('@')?;
    Some((name.to_string(), added.parse().ok()?))
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
}

/// Every account's items with what makes each new (design D4).
fn shown<'a>(accounts: &'a [Account], repos: &[(String, i64)], opened: &[(String, String)]) -> Vec<Shown<'a>> {
    let added: Vec<(&str, String)> = repos.iter().map(|(name, at)| (name.as_str(), iso(*at))).collect();
    accounts
        .iter()
        .flat_map(|account| {
            let added = &added;
            account.items.iter().map(move |item| {
                let repo_added = added.iter().find(|(name, _)| name.eq_ignore_ascii_case(&item.light.repo)).map(|(_, at)| at.as_str());
                let was_opened = opened.iter().any(|(login, id)| *login == account.login && *id == item.light.id);
                let new = news::trigger(item, &account.login, &account.baseline, repo_added, was_opened);
                Shown { account: &account.login, item, new }
            })
        })
        .collect()
}

/// What the settings panel says when an account could not be added.
fn add_error_text(error: &AddError) -> String {
    match error {
        AddError::Declined => "Notch was not allowed on GitHub's page".into(),
        AddError::Expired => "The code has expired: try again".into(),
        AddError::Cancelled | AddError::Failed(_) => "Something went wrong: try again".into(),
    }
}

fn repo_error_text(error: &RepoError) -> String {
    match error {
        RepoError::Format => "Type a repository as owner/name".into(),
        RepoError::Unreadable => "No signed-in account can read this repository".into(),
    }
}

impl Component for Github {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = &self.brushes else { return };
        if let Some(with_count) = self.indicator() {
            let count = if with_count { news::counter(self.count) } else { None };
            self.text.draw_indicator(target, &frame.slot, GLYPH, count.as_deref(), dimmed(&self.accounts), brushes);
        }
    }

    fn row_width(&self) -> f32 {
        match self.indicator() {
            None => 0.0,
            Some(with_count) => list::indicator_width(with_count.then_some(self.count_width)),
        }
    }

    fn on_event(&mut self, event: SystemEvent) -> Response {
        match event {
            SystemEvent::Resumed => {
                self.worker.send(Command::CheckNow);
                Response::NONE
            }
            SystemEvent::ScaleChanged(scale) => {
                self.text.rescale(scale);
                self.board = None;
                self.changed()
            }
            SystemEvent::TimeChanged => Response::NONE,
        }
    }

    fn on_hover(&mut self, point: Option<Point>) -> Response {
        if let Some(board) = self.board.as_mut()
            && board.hover(point)
        {
            return Response::REDRAW;
        }
        Response::NONE
    }

    fn on_message(&mut self, payload: Box<dyn Any + Send>) -> Response {
        let payload = match payload.downcast::<Opened>() {
            Ok(opened) => return self.opened(opened.account, opened.id),
            Err(payload) => payload,
        };
        match payload.downcast::<Update>().map(|update| *update) {
            Ok(Update::Accounts(listed)) => {
                if std::mem::take(&mut self.add_if_none) && listed.is_empty() {
                    let response = self.start_sign_in();
                    self.accounts.clear();
                    return Response { accounts: true, ..response.merge(self.changed()) };
                }
                let mut previous = std::mem::take(&mut self.accounts);
                self.accounts = listed
                    .into_iter()
                    .map(|(login, baseline)| match previous.iter().position(|account| account.login == login && account.baseline == baseline) {
                        Some(index) => previous.swap_remove(index),
                        None => Account { login, baseline, status: Status::Waiting, stale: false, items: Vec::new() },
                    })
                    .collect();
                // Spec "New items": forgotten with the account.
                let before = self.opened.len();
                let accounts = &self.accounts;
                self.opened.retain(|(login, _)| accounts.iter().any(|a| a.login == *login));
                self.lists_changed |= self.opened.len() != before;
                Response { accounts: true, ..self.changed() }
            }
            Ok(Update::Code(code)) => {
                self.code = Some(code.user_code);
                Response { accounts: true, ..Response::NONE }
            }
            Ok(Update::Added(result)) => {
                self.code = None;
                self.add_result = Some(result.map(|_| ()).map_err(|error| add_error_text(&error)));
                Response { accounts: true, ..Response::NONE }
            }
            Ok(Update::Round { accounts, first, unreadable }) => self.round(accounts, first, unreadable),
            Ok(Update::Repository(result)) => {
                match result {
                    Ok(name) => {
                        if !self.repos.iter().any(|(known, _)| known.eq_ignore_ascii_case(&name)) {
                            self.repos.push((name, now()));
                            self.repos.sort_by_key(|(name, _)| name.to_ascii_lowercase());
                            self.worker.send(Command::Repositories(self.repos.iter().map(|(name, _)| name.clone()).collect()));
                        }
                        self.lists_changed = true;
                        self.entry_result = Some(Ok(()));
                    }
                    Err(error) => self.entry_result = Some(Err(repo_error_text(&error))),
                }
                Response { accounts: true, lists: std::mem::take(&mut self.lists_changed), ..Response::NONE }
            }
            Err(_) => Response::NONE,
        }
    }

    fn on_option(&mut self, option: usize, value: bool) -> Response {
        if option == NOTIFY {
            self.notify = value;
        }
        Response::NONE
    }

    /// Disabling deletes every kept sign-in and the opened issues; the watched
    /// repositories stay (spec AC27).
    fn on_disable(&mut self) {
        store::delete_all();
        self.worker.send(Command::Forget);
    }

    fn accounts(&self) -> Vec<String> {
        self.accounts.iter().map(|account| account.login.clone()).collect()
    }

    fn add_account(&mut self) -> Response {
        self.start_sign_in()
    }

    fn remove_account(&mut self, address: &str) -> Response {
        self.worker.send(Command::Remove(address.to_string()));
        Response::NONE
    }

    fn take_add_result(&mut self) -> Option<std::result::Result<(), String>> {
        self.add_result.take()
    }

    fn sign_in_code(&self) -> Option<String> {
        self.code.clone()
    }

    fn entries(&self) -> Vec<(String, String)> {
        self.repos
            .iter()
            .map(|(name, _)| {
                let label = if self.unreadable.contains(name) { format!("{name}{UNREADABLE}") } else { name.clone() };
                (name.clone(), label)
            })
            .collect()
    }

    fn add_entry(&mut self, text: &str) -> Response {
        self.worker.send(Command::AddRepository(text.to_string()));
        Response::NONE
    }

    fn remove_entry(&mut self, entry: &str) -> Response {
        self.repos.retain(|(name, _)| name != entry);
        self.worker.send(Command::Repositories(self.repos.iter().map(|(name, _)| name.clone()).collect()));
        self.lists_changed = true;
        self.changed()
    }

    fn take_entry_result(&mut self) -> Option<std::result::Result<(), String>> {
        self.entry_result.take()
    }

    fn lists(&self) -> (Vec<String>, Vec<String>) {
        (
            self.repos.iter().map(|(name, added)| format!("{name}@{added}")).collect(),
            self.opened.iter().map(|(login, id)| format!("{login}:{id}")).collect(),
        )
    }

    fn tab_title(&self) -> Option<String> {
        Some(match news::counter(self.count) {
            None => "GitHub".to_string(),
            Some(counter) => format!("GitHub {counter}"),
        })
    }

    fn tab_size(&self, max: (f32, f32)) -> (f32, f32) {
        let (shown, errors) = (self.shown(), self.errors());
        board::size(&View { errors: &errors, items: &shown, several: self.accounts.len() > 1, now: 0 }, max)
    }

    fn draw_tab(&mut self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, scale: f32) {
        if self.board.as_ref().is_none_or(|board| board.scale != scale) {
            self.board = Board::new(scale).ok();
        }
        let errors = self.errors();
        let shown = shown(&self.accounts, &self.repos, &self.opened);
        let view = View { errors: &errors, items: &shown, several: self.accounts.len() > 1, now: now() };
        if let Some(board) = self.board.as_mut() {
            board.draw(target, rect, &view, self.generation);
        }
    }

    fn on_tab_click(&mut self, point: Point) -> Response {
        let Some(action) = self.board.as_ref().and_then(|board| board.click(point)) else { return Response::NONE };
        match action {
            Action::Open { account, id, link } => {
                service::open_link(&link);
                self.opened(account, id)
            }
            Action::SignIn(_) => self.start_sign_in(),
        }
    }

    fn on_tab_closed(&mut self) {
        self.board = None;
    }

    fn release_device_resources(&mut self) {
        self.brushes = None;
        self.board = None;
    }
}

/// The text of a notification and the item a click opens.
#[derive(Debug, PartialEq)]
struct Notice {
    title: String,
    note: String,
    text: String,
    link: String,
    account: String,
    id: String,
    /// An issue only in watched repositories: opening it ends "new".
    watched: bool,
}

/// The most recent item that became new, "and N more" for the others (spec
/// AC17, AC18); nothing when "Notify" is unchecked (AC20).
fn notice(notify: bool, entered: &[&Shown]) -> Option<Notice> {
    let latest = entered.first().filter(|_| notify)?;
    let trigger = latest.new.as_ref()?;
    let light = &latest.item.light;
    let mut text = format!("#{} {}", light.number, light.title);
    if entered.len() > 1 {
        text = format!("{text} · and {} more", entered.len() - 1);
    }
    Some(Notice {
        title: trigger.what.text(),
        note: light.repo.clone(),
        text,
        link: trigger.link.clone(),
        account: latest.account.to_string(),
        id: light.id.clone(),
        watched: columns::column(&latest.item.roles) == columns::Column::Watched,
    })
}

/// The rows of spec "Errors": "Sign in" when no account is left (AC4), and
/// one per account that needs a sign-in (AC23).
fn error_rows(accounts: &[Account]) -> Vec<SignInRow> {
    if accounts.is_empty() {
        return vec![SignInRow(None)];
    }
    accounts
        .iter()
        .filter(|account| account.status == Status::Problem(Problem::NeedsSignIn))
        .map(|account| SignInRow(Some(account.login.clone())))
        .collect()
}

/// The collapsed island's indicator: `None`, nothing shown (AC13);
/// `Some(true)`, the icon and the counter; `Some(false)`, the icon alone, for
/// an account with a problem (AC23).
fn indicator(count: usize, accounts: &[Account]) -> Option<bool> {
    if count > 0 {
        Some(true)
    } else if accounts.iter().any(|account| matches!(account.status, Status::Problem(_))) {
        Some(false)
    } else {
        None
    }
}

/// One account's round result. A failed round (network, GitHub) keeps the
/// last known items (spec AC24). Returns true when the account comes back
/// from a problem: what it brings does not notify.
fn apply(account: &mut Account, result: std::result::Result<Vec<Item>, Problem>) -> bool {
    match result {
        Ok(items) => {
            let back = matches!(account.status, Status::Problem(_));
            account.status = Status::Ready;
            account.stale = false;
            account.items = items;
            back
        }
        Err(Problem::Unavailable) => {
            account.stale = account.status == Status::Ready;
            false
        }
        Err(problem) => {
            account.status = Status::Problem(problem);
            account.stale = false;
            account.items.clear();
            false
        }
    }
}

/// The icon is dimmed while an account's items are out of date or it has a
/// problem (spec AC23, AC24).
fn dimmed(accounts: &[Account]) -> bool {
    accounts.iter().any(|account| account.stale || matches!(account.status, Status::Problem(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::graphql::{Kind, Roles};
    use crate::github::news::tests::{BASELINE, light};
    use crate::github::news::{Summary, Trigger, What};

    fn account(login: &str, status: Status, items: Vec<Item>) -> Account {
        Account { login: login.into(), baseline: BASELINE.into(), status, stale: false, items }
    }

    fn reviewed(id: &str, at: &str) -> Item {
        Item {
            light: light(id, Kind::PullRequest, "me", "2026-12-02T10:00:00Z"),
            roles: Roles { author: true, ..Roles::default() },
            summary: Summary { trigger: Some(Trigger { at: at.into(), what: What::Reviewed, link: format!("https://github.com/acme/app/pull/{id}") }), action: None },
        }
    }

    fn watched(id: &str) -> Item {
        Item {
            light: light(id, Kind::Issue, "bob", "2026-12-05T10:00:00Z"),
            roles: Roles { watched: true, ..Roles::default() },
            summary: Summary::default(),
        }
    }

    #[test]
    fn notification_of_what_became_new() {
        // GHB AC17: what made it new, the repository, the number and title.
        let accounts = [account("me", Status::Ready, vec![reviewed("P1", "2026-12-03T10:00:00Z"), reviewed("P2", "2026-12-03T11:00:00Z")])];
        let shown = shown(&accounts, &[], &[]);
        let entered = news::entered(&HashMap::new(), &shown, &[]);
        let notice = notice(true, &entered).unwrap();
        assert_eq!((notice.title.as_str(), notice.note.as_str()), ("reviewed", "acme/app"));
        // GHB AC18: the most recent, and "and 1 more".
        assert_eq!(notice.text, "#7 Fix the login · and 1 more");
        assert_eq!((notice.id.as_str(), notice.watched), ("P2", false));
        // GHB AC20: "Notify" unchecked.
        assert_eq!(super::notice(false, &entered), None);
    }

    #[test]
    fn two_accounts_counted_together() {
        // GHB AC22.
        let accounts = [
            account("me", Status::Ready, vec![reviewed("P1", "2026-12-03T10:00:00Z")]),
            account("work", Status::Ready, vec![reviewed("P2", "2026-12-03T10:00:00Z")]),
        ];
        assert_eq!(news::count(&shown(&accounts, &[], &[])), 2);
    }

    #[test]
    fn watched_issue_opened_from_notch() {
        // GHB AC5, AC29: new until opened; the opened list keeps it so.
        let accounts = [account("me", Status::Ready, vec![watched("I1")])];
        let repos = [("acme/app".to_string(), 0)];
        assert_eq!(news::count(&shown(&accounts, &repos, &[])), 1);
        assert_eq!(news::count(&shown(&accounts, &repos, &[("me".into(), "I1".into())])), 0);
        // No longer watched: not new.
        assert_eq!(news::count(&shown(&accounts, &[], &[])), 0);
    }

    #[test]
    fn error_rows_and_indicator() {
        // GHB AC4: no account left, "Sign in".
        assert_eq!(error_rows(&[]), [SignInRow(None)]);
        // GHB AC23: the account that lost access, the others counted.
        let accounts = [
            account("me", Status::Problem(Problem::NeedsSignIn), Vec::new()),
            account("work", Status::Ready, vec![reviewed("P1", "2026-12-03T10:00:00Z")]),
        ];
        assert_eq!(error_rows(&accounts), [SignInRow(Some("me".into()))]);
        assert!(dimmed(&accounts));
        assert_eq!(indicator(1, &accounts), Some(true));
        assert_eq!(indicator(0, &accounts), Some(false));
        // GHB AC13: nothing new and no problem: nothing shown.
        assert_eq!(indicator(0, &accounts[1..]), None);
    }

    #[test]
    fn network_loss_keeps_the_last_items_dimmed() {
        // GHB AC24.
        let mut accounts = vec![account("me", Status::Waiting, Vec::new())];
        apply(&mut accounts[0], Ok(vec![watched("I1")]));
        assert!(!dimmed(&accounts));
        assert!(!apply(&mut accounts[0], Err(Problem::Unavailable)));
        assert_eq!(accounts[0].items.len(), 1);
        assert!(dimmed(&accounts));
        apply(&mut accounts[0], Ok(vec![watched("I1"), watched("I2")]));
        assert!(!dimmed(&accounts) && accounts[0].items.len() == 2);
    }

    #[test]
    fn repositories_kept_with_their_added_time() {
        // GHB AC21: the list survives a restart.
        assert_eq!(decode_repo("acme/app@1796848305"), Some(("acme/app".into(), 1_796_848_305)));
        assert_eq!(decode_repo("acme/app"), None);
    }

    #[test]
    fn texts_of_failures() {
        assert_eq!(add_error_text(&AddError::Declined), "Notch was not allowed on GitHub's page");
        assert_eq!(add_error_text(&AddError::Expired), "The code has expired: try again");
        assert_eq!(repo_error_text(&RepoError::Unreadable), "No signed-in account can read this repository");
        assert_eq!(repo_error_text(&RepoError::Format), "Type a repository as owner/name");
    }
}
