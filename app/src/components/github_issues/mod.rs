//! `github_issues` component (spec GHI): the GitHub issues that concern the
//! user, as the first source of the issues display (spec ISS): a counter in
//! the collapsed island and the "GitHub issues" tab. It has no account of its
//! own: it reads those signed in under GitHub (design D1).
//!
//! The UI thread only draws and reacts; the `github_issues` worker thread
//! queries GitHub and posts rounds.

use std::any::Any;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

use super::issues::{self, Column, Issue, Sets, Source};
use super::kanban_board::{self, Click};
use super::list::{self, Brushes, Text};
use super::notifications::Notification;
use super::{Component, Descriptor, Extras, Frame, Host, OptionDescriptor, Point, Response, SystemEvent};
use crate::github::open_link;
use crate::github::worker::Problem;
use crate::github_issues::worker::{Command, Update, Worker};

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "github_issues",
    name: "GitHub issues",
    // Reads GitHub's accounts: only on the user's request, as GitHub.
    enabled_by_default: false,
    options: &[OptionDescriptor { id: "notify", name: "Notify", default: true }, issues::MY_ISSUES, issues::COMMENTED, issues::MENTIONED],
    // The accounts are GitHub's (spec "Accounts").
    accounts: false,
    extras: Extras::NONE,
    create: GithubIssues::create,
};
/// Indices of the options.
const NOTIFY: usize = 0;
const MY_ISSUES: usize = 1;
const COMMENTED: usize = 2;
const MENTIONED: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Waiting,
    Ready,
    Problem(Problem),
}

struct Account {
    login: String,
    status: Status,
    /// The last round failed (network, GitHub): the issues are the last known.
    stale: bool,
    issues: Vec<Issue>,
}

struct GithubIssues {
    worker: Worker,
    text: Text,
    brushes: Option<Brushes>,
    notify: bool,
    sets: Sets,
    accounts: Vec<Account>,
    /// The action column of each issue at the last round (ISS "Notifications").
    columns: HashMap<issues::Key, Column>,
    /// The tab at the last change, debug builds only (spec LOG, design D8).
    seen: issues::Seen,
    count: usize,
    count_width: f32,
    board: Option<kanban_board::Board>,
    generation: u64,
}

impl GithubIssues {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let option = |index: usize| host.options.get(index).copied().unwrap_or(true);
        let sets = Sets { mine: option(MY_ISSUES), commented: option(COMMENTED), mentioned: option(MENTIONED) };
        let poster = host.poster;
        let worker = Worker::start(move |update: Update| poster.post(Box::new(update)), sets).map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self {
            worker,
            text: Text::new(host.scale)?,
            brushes: None,
            notify: option(NOTIFY),
            sets,
            accounts: Vec::new(),
            columns: HashMap::new(),
            seen: issues::Seen::new(),
            count: 0,
            count_width: 0.0,
            board: None,
            generation: 0,
        }))
    }

    /// The counter and the tab after a change of the issues.
    fn changed(&mut self) -> Response {
        let list = placed(&self.accounts, self.sets);
        self.count = issues::count(&list);
        // LOG AC17, AC18: what changed in the tab, debug builds only.
        if cfg!(debug_assertions) {
            let (lines, seen) = issues::changes(DESCRIPTOR.name, &self.seen, &list);
            lines.iter().for_each(|line| crate::log::debug(line));
            self.seen = seen;
        }
        self.count_width = issues::counter(self.count).map_or(0.0, |counter| self.text.label_width(&counter));
        self.generation += 1;
        Response::RELAYOUT
    }

    fn round(&mut self, round: Vec<(String, std::result::Result<Vec<Issue>, Problem>)>, first: Vec<String>) -> Response {
        let mut quiet = first;
        for (login, result) in round {
            let Some(account) = self.accounts.iter_mut().find(|account| account.login == login) else { continue };
            if apply(account, result) {
                quiet.push(login);
            }
        }
        let notification = self.notification(&quiet);
        Response { notifications: notification.into_iter().collect(), ..self.changed() }
    }

    /// The notification of the issues entering an action column (ISS
    /// "Notifications"); a click opens the issue.
    fn notification(&mut self, quiet: &[String]) -> Option<Notification> {
        let list = placed(&self.accounts, self.sets);
        let entered = issues::entered(&self.columns, &list, quiet);
        let notice = issues::notice(self.notify, &entered);
        if cfg!(debug_assertions)
            && notice.is_some()
            && let Some(line) = issues::notice_line(DESCRIPTOR.name, &entered)
        {
            crate::log::debug(&line);
        }
        self.columns = issues::columns(&list);
        let notice = notice?;
        let url = notice.url;
        Some(Notification { title: notice.title, note: notice.note, text: notice.text, click: Some(Box::new(move || open_link(&url))) })
    }

    /// The icon and the counter are shown only with issues in the action
    /// columns, even when an account has a problem (ISS AC12, AC19).
    fn shown(&self) -> bool {
        self.sets.any() && self.count > 0
    }

    fn content(&self, now: i64) -> kanban_board::Content {
        let (placed, errors) = (placed(&self.accounts, self.sets), errors(&self.accounts));
        issues::content(&issues::View { errors: &errors, placed: &placed, several: self.accounts.len() > 1, now })
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
}

/// Every account's issues of the checked sets, in their columns.
fn placed(accounts: &[Account], sets: Sets) -> Vec<issues::Placed<'_>> {
    let sources: Vec<Source> = accounts.iter().map(|account| Source { account: &account.login, me: &account.login, issues: &account.issues }).collect();
    issues::place(&sources, sets)
}

/// The error rows of the tab: one with no account when GitHub has none (spec
/// "Accounts"), else one per account that needs a sign-in (ISS AC21).
fn errors(accounts: &[Account]) -> Vec<Option<String>> {
    if accounts.is_empty() {
        return vec![None];
    }
    accounts.iter().filter(|account| account.status == Status::Problem(Problem::NeedsSignIn)).map(|account| Some(account.login.clone())).collect()
}

/// One account's round result. A failed round (network, GitHub) keeps the
/// last known issues (ISS AC22). Returns true when the account comes back
/// from a problem: what it brings does not notify.
fn apply(account: &mut Account, result: std::result::Result<Vec<Issue>, Problem>) -> bool {
    match result {
        Ok(issues) => {
            let back = matches!(account.status, Status::Problem(_));
            account.status = Status::Ready;
            account.stale = false;
            account.issues = issues;
            back
        }
        Err(Problem::Unavailable) => {
            account.stale = account.status == Status::Ready;
            false
        }
        Err(problem) => {
            account.status = Status::Problem(problem);
            account.stale = false;
            account.issues.clear();
            false
        }
    }
}

/// The icon is dimmed while an account's issues are out of date or it has a
/// problem (ISS "Errors").
fn dimmed(accounts: &[Account]) -> bool {
    accounts.iter().any(|account| account.stale || matches!(account.status, Status::Problem(_)))
}

impl Component for GithubIssues {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = self.brushes.as_ref().filter(|_| self.shown()) else { return };
        let count = issues::counter(self.count);
        issues::draw_indicator(&self.text, target, &frame.slot, super::github::GLYPH, count.as_deref(), dimmed(&self.accounts), brushes, frame.scale);
    }

    fn row_width(&self) -> f32 {
        if self.shown() { list::indicator_width(Some(self.count_width)) } else { 0.0 }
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
        if self.board.as_mut().is_some_and(|board| board.hover(point)) { Response::REDRAW } else { Response::NONE }
    }

    fn on_message(&mut self, payload: Box<dyn Any + Send>) -> Response {
        match payload.downcast::<Update>().map(|update| *update) {
            // GHI AC3: an account removed under GitHub leaves at once.
            Ok(Update::Accounts(listed)) => {
                let mut previous = std::mem::take(&mut self.accounts);
                self.accounts = listed
                    .into_iter()
                    .map(|login| match previous.iter().position(|account| account.login == login) {
                        Some(index) => previous.swap_remove(index),
                        None => Account { login, status: Status::Waiting, stale: false, issues: Vec::new() },
                    })
                    .collect();
                self.columns.retain(|(login, _), _| self.accounts.iter().any(|account| account.login == *login));
                self.changed()
            }
            Ok(Update::Round { accounts, first }) => self.round(accounts, first),
            Err(_) => Response::NONE,
        }
    }

    fn on_option(&mut self, option: usize, value: bool) -> Response {
        match option {
            NOTIFY => {
                self.notify = value;
                Response::NONE
            }
            MY_ISSUES | COMMENTED | MENTIONED => {
                match option {
                    MY_ISSUES => self.sets.mine = value,
                    COMMENTED => self.sets.commented = value,
                    _ => self.sets.mentioned = value,
                }
                // Unchecked: its issues leave at once (ISS AC18); checked:
                // they come back at the next round, not notified (ISS AC23).
                self.worker.send(Command::Sets(self.sets));
                self.changed()
            }
            _ => Response::NONE,
        }
    }

    /// "GitHub issues", followed by the counter when it is not 0; no tab with
    /// no set checked (ISS AC19).
    fn tab_title(&self) -> Option<String> {
        if !self.sets.any() {
            return None;
        }
        Some(match issues::counter(self.count) {
            None => DESCRIPTOR.name.to_string(),
            Some(counter) => format!("{} {counter}", DESCRIPTOR.name),
        })
    }

    fn tab_size(&self, max: (f32, f32)) -> (f32, f32) {
        kanban_board::size(&self.content(0), max)
    }

    fn draw_tab(&mut self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, scale: f32) {
        if self.board.as_ref().is_none_or(|board| board.scale != scale) {
            self.board = kanban_board::Board::new(scale).ok();
        }
        let content = self.content(now());
        if let Some(board) = self.board.as_mut() {
            board.draw(target, rect, &content, self.generation);
        }
    }

    fn on_tab_click(&mut self, point: Point) -> Response {
        match self.board.as_ref().and_then(|board| board.click(point)) {
            Some(Click::Open(url)) => {
                open_link(&url);
                Response::NONE
            }
            // Design D3: GitHub's "Add account", GitHub enabled first.
            Some(Click::Error(_)) => Response { sign_in: Some("github"), ..Response::NONE },
            Some(Click::Copy(_)) | None => Response::NONE,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::issues::tests::issue;

    const CREATED: &str = "2026-12-01T10:00:00Z";

    fn account(login: &str, status: Status) -> Account {
        Account { login: login.into(), status, stale: false, issues: Vec::new() }
    }

    #[test]
    fn sign_in_rows() {
        // GHI AC4: no account under GitHub, one row with no account.
        assert_eq!(errors(&[]), [None]);
        // ISS AC21: the account that lost access, the others counted.
        let accounts = [account("me", Status::Problem(Problem::NeedsSignIn)), account("work", Status::Ready)];
        assert_eq!(errors(&accounts), [Some("me".to_string())]);
        assert!(dimmed(&accounts));
    }

    #[test]
    fn network_loss_keeps_the_last_issues_dimmed() {
        // ISS AC22.
        let mut accounts = vec![account("me", Status::Waiting)];
        apply(&mut accounts[0], Ok(vec![issue("1", "me", CREATED)]));
        assert!(!dimmed(&accounts));
        assert!(!apply(&mut accounts[0], Err(Problem::Unavailable)));
        assert_eq!(accounts[0].issues.len(), 1);
        assert!(dimmed(&accounts));
        // ISS AC21: a refused sign-in drops them.
        apply(&mut accounts[0], Err(Problem::NeedsSignIn));
        assert!(accounts[0].issues.is_empty());
        // Back from a problem: what it brings does not notify.
        assert!(apply(&mut accounts[0], Ok(Vec::new())));
    }

    #[test]
    fn issues_of_the_checked_sets_counted() {
        // ISS AC12, AC20: the action columns of every account; AC19: no set, nothing.
        let mut accounts = vec![account("me", Status::Ready), account("work", Status::Ready)];
        let mut mine = issue("1", "me", CREATED);
        mine.comments.push(("bob".into(), "2026-12-02T10:00:00Z".into()));
        accounts[0].issues = vec![mine];
        let mut assigned = issue("2", "bob", CREATED);
        (assigned.assigned, assigned.sets.mine) = (true, true);
        accounts[1].issues = vec![assigned];
        let all = Sets { mine: true, commented: true, mentioned: true };
        assert_eq!(issues::count(&placed(&accounts, all)), 2);
        assert!(placed(&accounts, Sets::default()).is_empty());
    }
}
