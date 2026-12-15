//! `gitlab` component (spec GLB): the merge requests of the signed-in GitLab
//! accounts, as a counter in the collapsed island and a board in its tab.
//!
//! The UI thread only draws and reacts; the `gitlab` worker thread signs in,
//! queries GitLab and posts rounds.

mod board;
pub mod columns;

use std::any::Any;
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{E_FAIL, GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::Result;

use super::list::{self, Brushes, Text};
use super::notifications::Notification;
use super::{
    AccountRequest, Component, Descriptor, Extras, Frame, Host, OptionDescriptor, Point, Response, SystemEvent,
    TextDescriptor,
};
use crate::gitlab::auth::{AddError, Entry};
use crate::gitlab::facts::MergeRequest;
use crate::gitlab::store;
use crate::gitlab::worker::{Command, Problem, Update, Worker};
use crate::gitlab::{self as service, CLIENT_ID, GITLAB_COM, MIN_VERSION};
use super::kanban_board::{self, Board, Click};
use board::{ErrorRow, View};
use columns::{Key, Placed};

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "gitlab",
    name: "GitLab",
    // Enabling it signs in: only on the user's request.
    enabled_by_default: false,
    options: &[OptionDescriptor { id: "notify", name: "Notify", default: true }],
    accounts: true,
    extras: Extras {
        texts: &[TextDescriptor { id: "review_command", name: "Review command" }],
        items: Some("Projects"),
        entries: None,
        memory: None,
    },
    create: Gitlab::create,
};
/// Index of the "notify" option.
const NOTIFY: usize = 0;
/// Index of the "review_command" text option.
const REVIEW_COMMAND: usize = 0;
/// "Code" glyph of Segoe Fluent Icons and Segoe MDL2 Assets (design D10).
const GLYPH: u16 = 0xE943;
/// Standard clipboard format of UTF-16 text.
const CF_UNICODETEXT: u32 = 13;
/// How long a Copy button shows "Copied", in ms (design "Component").
const COPIED_MS: u32 = 1_500;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    /// No round yet.
    Waiting,
    Ready,
    Problem(Problem),
}

struct Account {
    /// `username@host`.
    name: String,
    base: String,
    status: Status,
    /// The last round failed (network, GitLab): the merge requests are the last known.
    stale: bool,
    requests: Vec<MergeRequest>,
}

impl Account {
    fn username(&self) -> &str {
        self.name.rsplit_once('@').map_or(self.name.as_str(), |(username, _)| username)
    }
}

struct Gitlab {
    hwnd: HWND,
    timer_id: usize,
    worker: Worker,
    text: Text,
    brushes: Option<Brushes>,
    notify: bool,
    review_command: String,
    ignored: Vec<String>,
    accounts: Vec<Account>,
    /// The merge requests in an action column at the last round (spec "Notifications").
    actions: HashSet<Key>,
    /// Merge requests in the action columns, and the counter's width in DIPs.
    count: usize,
    count_width: f32,
    /// The board's layouts, while the tab is shown.
    board: Option<Board>,
    /// Changes with what the tab shows, so that the board rebuilds its layouts.
    generation: u64,
    /// The merge request whose Copy button shows "Copied".
    copied: Option<String>,
    /// Enabled by the user: with no kept account, "Add account" starts (spec "Disabled").
    add_if_none: bool,
    /// Projects shown again since the last round: what they bring at the next
    /// round is not new (spec AC23).
    shown_again: Vec<String>,
    /// For the settings panel: the result of the last "Add account", and the prompt to open.
    add_result: Option<std::result::Result<(), String>>,
    prompt: Option<(String, bool)>,
    /// The instance of the sign-in started from the tab's "Sign in" row, until it ends.
    signing_in: Option<String>,
}

impl Gitlab {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let poster = host.poster;
        let ignored = host.ignored.clone();
        let worker = Worker::start(move |update: Update| poster.post(Box::new(update)), ignored.clone())
            .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self {
            hwnd: host.hwnd(),
            timer_id: host.timer_id,
            worker,
            text: Text::new(host.scale)?,
            brushes: None,
            notify: host.options.get(NOTIFY).copied().unwrap_or(true),
            review_command: host.texts.get(REVIEW_COMMAND).cloned().unwrap_or_default(),
            ignored,
            accounts: Vec::new(),
            actions: HashSet::new(),
            count: 0,
            count_width: 0.0,
            board: None,
            generation: 0,
            copied: None,
            add_if_none: host.by_user,
            shown_again: Vec::new(),
            add_result: None,
            prompt: None,
            signing_in: None,
        }))
    }

    fn placed(&self) -> Vec<Placed<'_>> {
        placed(&self.accounts, &self.ignored)
    }

    fn errors(&self) -> Vec<ErrorRow> {
        error_rows(&self.accounts)
    }

    fn bases(&self) -> Vec<String> {
        self.accounts.iter().map(|account| account.base.clone()).collect()
    }

    /// Counter and tab after a change of the merge requests.
    fn changed(&mut self) -> Response {
        self.count = columns::count(&self.placed());
        self.count_width = columns::counter(self.count).map_or(0.0, |counter| self.text.label_width(&counter));
        self.generation += 1;
        Response::RELAYOUT
    }

    fn round(&mut self, round: Vec<(String, std::result::Result<Vec<MergeRequest>, Problem>)>, first: Vec<String>) -> Response {
        // An account that comes back from a problem does not notify what it finds (spec AC21).
        let mut quiet = first;
        for (name, result) in round {
            let Some(account) = self.accounts.iter_mut().find(|account| account.name == name) else { continue };
            if apply(account, result) {
                quiet.push(name);
            }
        }
        let placed = placed(&self.accounts, &self.ignored);
        let mut entered = columns::entered(&self.actions, &placed, &quiet);
        entered.retain(|placed| !self.shown_again.contains(&placed.request.light.project_path));
        self.shown_again.clear();
        let notification = notice(self.notify, &entered).map(|notice| self.notification(notice));
        self.actions = columns::actions(&placed);
        Response { notifications: notification.into_iter().collect(), ..self.changed() }
    }

    /// The island's notification for `notice`; a click opens its merge request.
    fn notification(&self, notice: Notice) -> Notification {
        let (link, bases) = (notice.link, self.bases());
        Notification {
            title: notice.title,
            note: notice.note,
            text: notice.text,
            click: Some(Box::new(move || service::open_link(&link, &bases))),
        }
    }

    fn indicator(&self) -> Option<bool> {
        indicator(self.count, &self.accounts)
    }

    /// Opens the settings panel on "Add account" (spec "Accounts and access").
    fn open_prompt(&mut self, address: &str, token: bool) -> Response {
        self.prompt = Some((address.to_string(), token));
        Response { accounts: true, ..Response::NONE }
    }

    fn copy(&mut self, text: String) -> Response {
        if copy_to_clipboard(self.hwnd, &text).is_err() {
            return Response::NONE;
        }
        self.copied = Some(text);
        self.generation += 1;
        unsafe {
            SetTimer(Some(self.hwnd), self.timer_id, COPIED_MS, None);
        }
        Response::REDRAW
    }
}

/// The merge requests on the board, every account together, ignored projects left out.
fn placed<'a>(accounts: &'a [Account], ignored: &[String]) -> Vec<Placed<'a>> {
    accounts
        .iter()
        .flat_map(|account| columns::place(&account.name, account.username(), &account.requests))
        .filter(|placed| !ignored.contains(&placed.request.light.project_path))
        .collect()
}

/// Puts text in the clipboard, as Unicode text (design "Component"). `owner`:
/// opened without a window, `EmptyClipboard` leaves the clipboard without an
/// owner and `SetClipboardData` may fail (`OpenClipboard` documentation).
pub(crate) fn copy_to_clipboard(owner: HWND, text: &str) -> Result<()> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        OpenClipboard(Some(owner))?;
        let result = (|| -> Result<()> {
            EmptyClipboard()?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
            let pointer = GlobalLock(memory) as *mut u16;
            if pointer.is_null() {
                let _ = GlobalFree(Some(memory));
                return Err(E_FAIL.into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
            let _ = GlobalUnlock(memory);
            // On success, the clipboard owns the memory.
            if let Err(error) = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(memory.0))) {
                let _ = GlobalFree(Some(HGLOBAL(memory.0)));
                return Err(error);
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}

/// The "Add account" prompt to open when a sign-in started from the tab's
/// "Sign in" row on `base` could not start: the error is told there (spec AC38).
/// A sign-in the user left on GitLab's page opens nothing.
fn failed_sign_in_prompt(base: &str, error: &AddError) -> Option<(String, bool)> {
    match error {
        AddError::Declined | AddError::TimedOut => None,
        _ => Some((base.to_string(), false)),
    }
}

/// What the settings panel says when an account could not be added (spec
/// "Accounts and access").
fn add_error_text(error: &AddError) -> String {
    match error {
        AddError::NotGitLab => "No GitLab instance answers at this address".into(),
        AddError::OtherAddress(address) => format!("This GitLab instance's address is {address}: use it instead"),
        AddError::UnknownApplication => "This GitLab instance does not know this application ID".into(),
        AddError::BadToken => "This token is not valid or lacks the read_api scope".into(),
        AddError::TooOld => format!("This GitLab instance is too old for Notch: GitLab {MIN_VERSION} or later is needed"),
        AddError::PortInUse => "Another application uses port 7180: close it, then try again".into(),
        AddError::Declined => "Notch was not allowed on GitLab's page".into(),
        AddError::TimedOut => "No answer from the browser: try again".into(),
        AddError::Failed(_) => "Something went wrong: try again".into(),
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
}

impl Component for Gitlab {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = &self.brushes else { return };
        if let Some(with_count) = self.indicator() {
            let dim = dimmed(&self.accounts);
            let count = if with_count { columns::counter(self.count) } else { None };
            self.text.draw_indicator(target, &frame.slot, GLYPH, count.as_deref(), dim, brushes);
        }
    }

    fn row_width(&self) -> f32 {
        match self.indicator() {
            None => 0.0,
            Some(with_count) => list::indicator_width(with_count.then_some(self.count_width)),
        }
    }

    fn on_timer(&mut self) -> Response {
        // The one-shot "Copied".
        unsafe {
            let _ = KillTimer(Some(self.hwnd), self.timer_id);
        }
        self.copied = None;
        self.generation += 1;
        Response::REDRAW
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
        match payload.downcast::<Update>().map(|update| *update) {
            Ok(Update::Accounts(listed)) => {
                if let Some(prompt) = first_prompt(std::mem::take(&mut self.add_if_none), &listed) {
                    self.prompt = Some(prompt);
                }
                let mut previous = std::mem::take(&mut self.accounts);
                self.accounts = listed
                    .into_iter()
                    .map(|(name, base)| match previous.iter().position(|account| account.name == name) {
                        Some(index) => previous.swap_remove(index),
                        None => Account { name, base, status: Status::Waiting, stale: false, requests: Vec::new() },
                    })
                    .collect();
                Response { accounts: true, ..self.changed() }
            }
            Ok(Update::Round { accounts, first }) => self.round(accounts, first),
            Ok(Update::Added(result)) => {
                if let (Some(base), Err(error)) = (self.signing_in.take(), &result)
                    && let Some(prompt) = failed_sign_in_prompt(&base, error)
                {
                    self.prompt = Some(prompt);
                }
                self.add_result = Some(result.map(|_| ()).map_err(|error| add_error_text(&error)));
                Response { accounts: true, ..Response::NONE }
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

    /// Disabling deletes every kept sign-in; quitting keeps them (spec "Disabled").
    fn on_disable(&mut self) {
        // Deleted here, not after the worker's check in progress, so that
        // enabling it again at once finds none (GLB AC31).
        store::delete_all();
        self.worker.send(Command::Forget);
    }

    fn accounts(&self) -> Vec<String> {
        self.accounts.iter().map(|account| account.name.clone()).collect()
    }

    fn add_account(&mut self) -> Response {
        self.open_prompt(GITLAB_COM, false)
    }

    fn add_account_with(&mut self, request: AccountRequest) -> Response {
        self.signing_in = None;
        match entry(request, CLIENT_ID) {
            Ok(entry) => {
                self.worker.send(Command::AddAccount(entry));
                Response::NONE
            }
            Err(error) => {
                self.add_result = Some(Err(error));
                Response { accounts: true, ..Response::NONE }
            }
        }
    }

    fn take_add_result(&mut self) -> Option<std::result::Result<(), String>> {
        self.add_result.take()
    }

    fn take_prompt(&mut self) -> Option<(String, bool)> {
        self.prompt.take()
    }

    fn on_text(&mut self, text: usize, value: &str) -> Response {
        if text == REVIEW_COMMAND {
            self.review_command = value.to_string();
            self.generation += 1;
        }
        Response::REDRAW
    }

    /// The projects that had open merge requests at the last round (spec "Settings").
    fn items(&self) -> Vec<String> {
        let mut projects: Vec<String> = self
            .accounts
            .iter()
            .flat_map(|account| account.requests.iter().map(|request| request.light.project_path.clone()))
            .collect();
        projects.sort();
        projects.dedup();
        projects
    }

    /// Unchecking a project drops its merge requests at once; checking it
    /// again shows them at the next round (spec AC23).
    fn on_ignored(&mut self, ignored: &[String]) -> Response {
        self.shown_again.extend(self.ignored.iter().filter(|project| !ignored.contains(project)).cloned());
        self.ignored = ignored.to_vec();
        self.worker.send(Command::Ignored(self.ignored.clone()));
        self.changed()
    }

    fn remove_account(&mut self, address: &str) -> Response {
        self.worker.send(Command::Remove(address.to_string()));
        Response::NONE
    }

    fn tab_title(&self) -> Option<String> {
        Some(match columns::counter(self.count) {
            None => "GitLab".to_string(),
            Some(counter) => format!("GitLab {counter}"),
        })
    }

    fn tab_size(&self, max: (f32, f32)) -> (f32, f32) {
        let (placed, errors) = (self.placed(), self.errors());
        let view = View { errors: &errors, board: &placed, several: self.accounts.len() > 1, review_command: None, copied: None, now: 0 };
        kanban_board::size(&board::content(&view), max)
    }

    fn draw_tab(&mut self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, scale: f32) {
        if self.board.as_ref().is_none_or(|board| board.scale != scale) {
            self.board = Board::new(scale).ok();
        }
        let errors = self.errors();
        let placed = placed(&self.accounts, &self.ignored);
        let view = View {
            errors: &errors,
            board: &placed,
            several: self.accounts.len() > 1,
            review_command: Some(self.review_command.as_str()).filter(|command| !command.trim().is_empty()),
            copied: self.copied.as_deref(),
            now: now(),
        };
        if let Some(board) = self.board.as_mut() {
            board.draw(target, rect, &board::content(&view), self.generation);
        }
    }

    fn on_tab_click(&mut self, point: Point) -> Response {
        let Some(click) = self.board.as_ref().and_then(|board| board.click(point)) else { return Response::NONE };
        match click {
            Click::Open(link) => service::open_link(&link, &self.bases()),
            Click::Copy(text) => return self.copy(text),
            // The row of that account in the current errors: none when they changed since the draw.
            Click::Error(account) => match error_row(&self.errors(), account.as_deref()) {
                Some(ErrorRow::SignIn(Some(account))) => {
                    self.signing_in = self.accounts.iter().find(|a| a.name == account).map(|a| a.base.clone());
                    self.worker.send(Command::SignIn(account));
                }
                Some(ErrorRow::SignIn(None)) => return self.open_prompt(GITLAB_COM, false),
                Some(ErrorRow::Token(account)) => {
                    let base = self.accounts.iter().find(|a| a.name == account).map(|a| a.base.clone()).unwrap_or_default();
                    return self.open_prompt(&base, true);
                }
                None => {}
            },
        }
        Response::NONE
    }

    fn on_tab_closed(&mut self) {
        self.board = None;
    }

    fn release_device_resources(&mut self) {
        self.brushes = None;
        // The board's brushes go with it; its layouts are made again too.
        self.board = None;
    }
}

/// Disabled while "Copied" shows: its timer stops with the component (CMP AC10).
impl Drop for Gitlab {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), self.timer_id);
        }
    }
}

/// What the settings panel's "Add account" asks the worker to do: a browser
/// sign-in with Notch's own application on GitLab.com (spec AC1), with the
/// administrator's application on a self-managed instance (AC2), or a
/// personal access token (AC33).
fn entry(request: AccountRequest, client_id: &str) -> std::result::Result<Entry, String> {
    match request {
        AccountRequest::SignIn { address } if !client_id.is_empty() => {
            Ok(Entry::Application { base: address, client_id: client_id.into() })
        }
        AccountRequest::SignIn { .. } => Err("This build of Notch cannot sign in to GitLab.com".into()),
        AccountRequest::Application { address, id } => Ok(Entry::Application { base: address, client_id: id }),
        AccountRequest::Token { address, token } => Ok(Entry::Token { base: address, token }),
    }
}

/// The text of a notification and the merge request a click opens.
#[derive(Debug, PartialEq)]
struct Notice {
    title: String,
    note: String,
    text: String,
    link: String,
}

/// The most recent merge request that entered an action column, "and N more"
/// for the others (spec "Notifications", AC19, AC20); nothing when "Notify" is
/// unchecked (AC22).
fn notice(notify: bool, entered: &[Placed]) -> Option<Notice> {
    let latest = entered.first().filter(|_| notify)?;
    let light = &latest.request.light;
    let mut text = format!("!{} {}", light.iid, light.title);
    if entered.len() > 1 {
        text = format!("{text} · and {} more", entered.len() - 1);
    }
    Some(Notice {
        title: latest.column.name().to_string(),
        note: light.project_name.clone(),
        text,
        link: light.web_url.clone(),
    })
}

/// The rows of spec "Errors": "Sign in" when no account is left (AC32), and one
/// per account that needs a sign-in (AC25) or whose token expired (AC35).
fn error_rows(accounts: &[Account]) -> Vec<ErrorRow> {
    if accounts.is_empty() {
        return vec![ErrorRow::SignIn(None)];
    }
    accounts
        .iter()
        .filter_map(|account| match account.status {
            Status::Problem(Problem::NeedsSignIn) => Some(ErrorRow::SignIn(Some(account.name.clone()))),
            Status::Problem(Problem::TokenExpired) => Some(ErrorRow::Token(account.name.clone())),
            _ => None,
        })
        .collect()
}

/// The row of `errors` for `account`, as a click on the board gives it.
fn error_row(errors: &[ErrorRow], account: Option<&str>) -> Option<ErrorRow> {
    errors
        .iter()
        .find(|row| match row {
            ErrorRow::SignIn(name) => name.as_deref() == account,
            ErrorRow::Token(name) => Some(name.as_str()) == account,
        })
        .cloned()
}

/// The collapsed island's indicator: `None`, nothing shown (AC12); `Some(true)`,
/// the icon and the counter; `Some(false)`, the icon alone, for an account
/// with a problem (spec "Collapsed island", AC25).
fn indicator(count: usize, accounts: &[Account]) -> Option<bool> {
    if count > 0 {
        Some(true)
    } else if accounts.iter().any(|account| matches!(account.status, Status::Problem(_))) {
        Some(false)
    } else {
        None
    }
}

/// Enabled by the user with no kept account: "Add account" starts on
/// GitLab.com (spec "Disabled", AC31).
fn first_prompt(by_user: bool, listed: &[(String, String)]) -> Option<(String, bool)> {
    (by_user && listed.is_empty()).then(|| (GITLAB_COM.to_string(), false))
}

/// One account's round result. A failed round (network, GitLab) keeps the
/// last known merge requests (spec AC27). Returns true when the account comes
/// back from a problem or from its first round: what it brings does not notify
/// (spec AC21).
fn apply(account: &mut Account, result: std::result::Result<Vec<MergeRequest>, Problem>) -> bool {
    match result {
        Ok(requests) => {
            let back = account.status != Status::Ready;
            account.status = Status::Ready;
            account.stale = false;
            account.requests = requests;
            back
        }
        Err(Problem::Unavailable) => {
            account.stale = account.status == Status::Ready;
            false
        }
        Err(problem) => {
            account.status = Status::Problem(problem);
            account.stale = false;
            account.requests.clear();
            false
        }
    }
}

/// The icon is dimmed while an account's merge requests are out of date or
/// it has a problem (spec "Errors", AC25, AC27).
fn dimmed(accounts: &[Account]) -> bool {
    accounts.iter().any(|account| account.stale || matches!(account.status, Status::Problem(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitlab::graphql::Light;

    fn request(id: &str) -> MergeRequest {
        MergeRequest { light: Light { id: id.into(), ..Light::default() }, summary: Default::default() }
    }

    fn account(name: &str, status: Status, requests: Vec<MergeRequest>) -> Account {
        Account { name: name.into(), base: "https://gitlab.com".into(), status, stale: false, requests }
    }

    /// A merge request of bob's, to review by "me".
    fn to_review(id: &str, title: &str) -> MergeRequest {
        let light = Light {
            id: id.into(),
            iid: id.into(),
            title: title.into(),
            web_url: format!("https://gitlab.com/group/app/-/merge_requests/{id}"),
            project_path: "group/app".into(),
            project_name: "app".into(),
            author: crate::gitlab::facts::tests::person("bob"),
            created_at: format!("2026-12-0{id}T10:00:00Z"),
            ..Light::default()
        };
        MergeRequest { light, summary: Default::default() }
    }

    #[test]
    fn add_account_entries() {
        // GLB AC1: GitLab.com signs in with Notch's own application, nothing to create.
        let signed = entry(AccountRequest::SignIn { address: GITLAB_COM.into() }, "notch-id");
        assert_eq!(signed, Ok(Entry::Application { base: GITLAB_COM.into(), client_id: "notch-id".into() }));
        // A build without Notch's application ID says so instead of signing in.
        assert!(entry(AccountRequest::SignIn { address: GITLAB_COM.into() }, "").is_err());
        // GLB AC2: a self-managed instance signs in with the administrator's application.
        let application = AccountRequest::Application { address: "https://git.example.com".into(), id: "admin-id".into() };
        assert_eq!(
            entry(application, "notch-id"),
            Ok(Entry::Application { base: "https://git.example.com".into(), client_id: "admin-id".into() })
        );
        // GLB AC33: or with a personal access token, without a browser.
        let token = AccountRequest::Token { address: "https://git.example.com".into(), token: "glpat-x".into() };
        assert_eq!(entry(token, "notch-id"), Ok(Entry::Token { base: "https://git.example.com".into(), token: "glpat-x".into() }));
    }

    #[test]
    fn notification_of_a_merge_request_that_enters_a_column() {
        // GLB AC19: the column's name, the project, the number and title; a
        // click opens the merge request.
        let requests = [to_review("1", "Fix the login")];
        let placed = columns::place("me@gitlab.com", "me", &requests);
        let entered = columns::entered(&HashSet::new(), &placed, &[]);
        assert_eq!(
            notice(true, &entered),
            Some(Notice {
                title: "To review".into(),
                note: "app".into(),
                text: "!1 Fix the login".into(),
                link: "https://gitlab.com/group/app/-/merge_requests/1".into(),
            })
        );
        // GLB AC22: "Notify" unchecked, no notification.
        assert_eq!(notice(false, &entered), None);
        // Nothing entered, nothing to tell.
        assert_eq!(notice(true, &[]), None);
    }

    #[test]
    fn error_rows_and_indicator() {
        // GLB AC32: no account left, "Sign in"; the icon is not shown without a problem.
        assert_eq!(error_rows(&[]), [ErrorRow::SignIn(None)]);
        // GLB AC25, AC35: one row per account with a problem, the others untouched.
        let accounts = [
            account("me@gitlab.com", Status::Problem(Problem::NeedsSignIn), Vec::new()),
            account("me@git.example.com", Status::Problem(Problem::TokenExpired), Vec::new()),
            account("me@other.example.com", Status::Ready, vec![to_review("1", "A")]),
        ];
        assert_eq!(
            error_rows(&accounts),
            [ErrorRow::SignIn(Some("me@gitlab.com".into())), ErrorRow::Token("me@git.example.com".into())]
        );
        // GLB AC25, AC35: a click on a row leads to that account's row; an
        // account no longer in error, to none.
        let rows = error_rows(&accounts);
        assert_eq!(error_row(&rows, Some("me@git.example.com")), Some(ErrorRow::Token("me@git.example.com".into())));
        assert_eq!(error_row(&rows, Some("me@other.example.com")), None);
        assert_eq!(error_row(&error_rows(&[]), None), Some(ErrorRow::SignIn(None)));
        // GLB AC25: the icon dimmed; the counter of the others, or the icon alone.
        assert!(dimmed(&accounts));
        assert_eq!(indicator(1, &accounts), Some(true));
        assert_eq!(indicator(0, &accounts), Some(false));
        // GLB AC12: nothing in an action column and no problem: nothing shown.
        assert_eq!(indicator(0, &accounts[2..]), None);
    }

    #[test]
    fn two_accounts_on_one_board() {
        // GLB AC24: the merge requests of both accounts, the counter sums both.
        let accounts = [
            account("me@gitlab.com", Status::Ready, vec![to_review("1", "A"), to_review("2", "B")]),
            account("me@git.example.com", Status::Ready, vec![to_review("3", "C")]),
        ];
        let board = placed(&accounts, &[]);
        assert_eq!(columns::count(&board), 3);
        let mut owners: Vec<&str> = board.iter().map(|placed| placed.account).collect();
        owners.dedup();
        assert_eq!(owners, ["me@gitlab.com", "me@git.example.com"]);
        // GLB AC23: an ignored project leaves the board and the counter.
        assert_eq!(columns::count(&placed(&accounts, &["group/app".into()])), 0);
    }

    #[test]
    fn enabling_without_an_account_starts_add_account() {
        // GLB AC31: enabled by the user with no kept account: "Add account" on GitLab.com.
        assert_eq!(first_prompt(true, &[]), Some((GITLAB_COM.to_string(), false)));
        // Kept accounts, or enabled at launch: no prompt (AC6).
        assert_eq!(first_prompt(true, &[("me@gitlab.com".into(), GITLAB_COM.into())]), None);
        assert_eq!(first_prompt(false, &[]), None);
    }

    #[test]
    fn network_loss_keeps_the_last_board_dimmed() {
        // GLB AC27: the last merge requests stay with a dimmed icon, and are
        // up to date again at the next round that succeeds.
        let mut accounts = vec![Account {
            name: "me@gitlab.com".into(),
            base: "https://gitlab.com".into(),
            status: Status::Waiting,
            stale: false,
            requests: Vec::new(),
        }];
        assert!(apply(&mut accounts[0], Ok(vec![request("1"), request("2")])));
        assert!(!dimmed(&accounts));

        assert!(!apply(&mut accounts[0], Err(Problem::Unavailable)));
        assert_eq!(accounts[0].requests.len(), 2);
        assert!(dimmed(&accounts));

        // Back: not "coming back from a problem", so new merge requests notify.
        assert!(!apply(&mut accounts[0], Ok(vec![request("1"), request("2"), request("3")])));
        assert_eq!(accounts[0].requests.len(), 3);
        assert!(!dimmed(&accounts));
    }

    #[test]
    fn network_loss_before_the_first_round_is_not_stale() {
        // GLB AC27: nothing known yet, nothing to show as out of date.
        let mut account =
            Account { name: "me@gitlab.com".into(), base: String::new(), status: Status::Waiting, stale: false, requests: Vec::new() };
        apply(&mut account, Err(Problem::Unavailable));
        assert!(!account.stale);
    }

    #[test]
    fn add_errors_are_told() {
        // GLB AC4: the oldest version that works is named.
        assert!(add_error_text(&AddError::TooOld).contains(MIN_VERSION));
        // GLB AC3, AC5, AC34: each failure has its own text.
        let texts = [AddError::NotGitLab, AddError::UnknownApplication, AddError::BadToken].map(|e| add_error_text(&e));
        assert!(texts[0] != texts[1] && texts[1] != texts[2] && texts[0] != texts[2]);
        // GLB AC39: the instance's own address is given.
        let other = add_error_text(&AddError::OtherAddress("https://git.example.com".into()));
        assert!(other.contains("https://git.example.com") && other != texts[0]);
    }

    #[test]
    fn a_sign_in_that_cannot_start_opens_add_account() {
        // GLB AC38: the instance no longer knows the application: "Add account" opens on it.
        let base = "https://git.example.com";
        assert_eq!(failed_sign_in_prompt(base, &AddError::UnknownApplication), Some((base.to_string(), false)));
        assert_eq!(failed_sign_in_prompt(base, &AddError::NotGitLab), Some((base.to_string(), false)));
        // Left on GitLab's page: nothing opens.
        assert_eq!(failed_sign_in_prompt(base, &AddError::Declined), None);
        assert_eq!(failed_sign_in_prompt(base, &AddError::TimedOut), None);
    }
}