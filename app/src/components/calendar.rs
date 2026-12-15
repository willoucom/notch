//! Calendar display shared by the calendar components (spec CAL): the next
//! event on the left of the row when it is about to start or in progress, the
//! next events in the body. Each component gives its icon, its texts and its
//! events; the display depends on no service.
//!
//! A component may be signed in to several accounts (spec CAL, "Several
//! accounts"): the state is kept per account and merged for the display. A
//! component with one account uses an empty address.
//!
//! Between checks, a one-shot timer fires when the indicator or the list
//! changes (spec OTC, design D3).

use windows::Win32::Foundation::{FILETIME, HWND, SYSTEMTIME};
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetCoalescableTimer};
use windows::core::Result;

use super::list::{self, Brushes, Lines, ROW_HEIGHT, Targets, Text};
use super::{Frame, Point, Response, SystemEvent, Urgency};

/// `FILETIME` ticks (100 ns) in a minute.
const MINUTE: u64 = 60 * 10_000_000;
/// Events listed in the expanded island.
const LISTED: usize = 3;
/// An event starting within this delay shows in the collapsed island.
const SOON: u64 = 15 * MINUTE;
/// Lets Windows group the wake-up with other timers.
const TOLERANCE_MS: u32 = 1000;
const EMPTY: &str = "No upcoming events";

/// What differs from one calendar component to another (spec CAL, "What
/// each calendar component provides").
pub struct Labels {
    /// "Segoe Fluent Icons" glyph.
    pub glyph: u16,
    pub sign_in: &'static str,
    pub admin_approval: &'static str,
}

/// One event, already filtered by the component (spec CAL, "Which events").
#[derive(Clone, Debug)]
pub struct Event {
    pub subject: String,
    pub location: String,
    /// UTC `FILETIME` ticks.
    pub start: u64,
    pub end: u64,
    /// Opened by the component on a click.
    pub link: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    NeedsSignIn,
    AdminApproval,
    /// Network unavailable or service error.
    Unavailable,
}

/// The result of one account's check: its events sorted by start, or a problem.
pub type Check = std::result::Result<Vec<Event>, Problem>;

/// What a click asks the component to do.
pub enum Click {
    Open(String),
    /// Sign in again the account with this address (empty: the component's
    /// only account).
    SignIn(String),
    None,
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    /// No answer yet.
    Waiting,
    Ready,
    NeedsSignIn,
    AdminApproval,
}

struct Account {
    address: String,
    status: Status,
    /// The last check failed (network or service): events are the last known.
    stale: bool,
    /// Sorted by start.
    events: Vec<Event>,
}

/// A row of the expanded list.
#[derive(PartialEq, Debug)]
enum Row {
    /// An account that needs a sign-in or an administrator approval.
    Problem { address: String, text: String },
    /// `events[index]` of `accounts[account]`.
    Event { account: usize, index: usize, in_progress: bool },
}

pub struct Calendar {
    labels: Labels,
    hwnd: HWND,
    timer_id: usize,
    text: Text,
    brushes: Option<Brushes>,
    accounts: Vec<Account>,
    rows: Vec<Row>,
    urgency: Option<Urgency>,
    /// Indicator label (`10 min`, `now`) and its width in DIPs.
    label: String,
    label_width: f32,
    /// Text layouts of the event rows, by row, built for `layout_width`.
    layouts: Vec<Option<Lines>>,
    layout_width: f32,
    /// Row index of each clickable area.
    targets: Targets<usize>,
}

impl Calendar {
    /// `hwnd` and `timer_id`: the component's own timer on the island window.
    pub fn new(labels: Labels, hwnd: HWND, timer_id: usize, scale: f32) -> Result<Self> {
        Ok(Self {
            labels,
            hwnd,
            timer_id,
            text: Text::new(scale)?,
            brushes: None,
            accounts: Vec::new(),
            rows: Vec::new(),
            urgency: None,
            label: String::new(),
            label_width: 0.0,
            layouts: Vec::new(),
            layout_width: 0.0,
            targets: Targets::new(),
        })
    }

    /// A component with one account. `events`: sorted by start.
    pub fn update(&mut self, events: Vec<Event>) -> Response {
        self.update_all(vec![(String::new(), Ok(events))])
    }

    /// A component with one account.
    pub fn problem(&mut self, problem: Problem) -> Response {
        self.update_all(vec![(String::new(), Err(problem))])
    }

    /// One round of checks: every account, in the component's order. An
    /// account missing from the round is dropped.
    pub fn update_all(&mut self, round: Vec<(String, Check)>) -> Response {
        let mut previous = std::mem::take(&mut self.accounts);
        for (address, check) in round {
            let mut account = match previous.iter().position(|account| account.address == address) {
                Some(index) => previous.swap_remove(index),
                None => Account { address, status: Status::Waiting, stale: false, events: Vec::new() },
            };
            match check {
                Ok(events) => {
                    account.events = events;
                    account.status = Status::Ready;
                    account.stale = false;
                }
                Err(Problem::Unavailable) => account.stale = account.status == Status::Ready,
                Err(problem) => {
                    account.status = if problem == Problem::NeedsSignIn { Status::NeedsSignIn } else { Status::AdminApproval };
                    account.stale = false;
                    account.events.clear();
                }
            }
            self.accounts.push(account);
        }
        // The data changed even when the rows did not.
        self.rows.clear();
        self.layouts.clear();
        self.refresh().merge(Response::RELAYOUT)
    }

    /// Drops the accounts no longer `listed` at once, without waiting for the
    /// next round (CMP AC19).
    pub fn retain(&mut self, listed: &[String]) -> Response {
        let before = self.accounts.len();
        self.accounts.retain(|account| listed.contains(&account.address));
        if self.accounts.len() == before {
            return Response::NONE;
        }
        self.rows.clear();
        self.layouts.clear();
        self.refresh().merge(Response::RELAYOUT)
    }

    /// Recomputes what the clock changes (indicator, listed events) and arms
    /// the timer for the next change. Called by the component's timer.
    pub fn refresh(&mut self) -> Response {
        let now = now();
        let mut response = Response::NONE;

        let rows = listed(&self.labels, &self.accounts, now);
        if rows != self.rows {
            self.rows = rows;
            self.layouts.clear();
            self.targets.reset_hover();
            response = Response::RELAYOUT;
        }

        let urgency = urgency(&live(&self.accounts), now);
        let label = urgency.map(|urgency| label(urgency, now)).unwrap_or_default();
        if urgency != self.urgency || label != self.label {
            self.urgency = urgency;
            self.label_width = if urgency.is_some() { self.text.label_width(&label) } else { 0.0 };
            self.label = label;
            response = Response::RELAYOUT;
        }

        self.schedule(now);
        response
    }

    fn schedule(&self, now: u64) {
        let events: Vec<&Event> = ready(&self.accounts).flat_map(|account| &account.events).collect();
        unsafe {
            match next_change(&events, now) {
                Some(at) => {
                    let delay = ((at - now) / (MINUTE / 60_000) + 1).min(0x7FFF_FFFF) as u32;
                    SetCoalescableTimer(Some(self.hwnd), self.timer_id, delay, None, TOLERANCE_MS);
                }
                None => {
                    let _ = KillTimer(Some(self.hwnd), self.timer_id);
                }
            }
        }
    }

    /// The indicator to compare with the other calendar components (AC11).
    pub fn urgency(&self) -> Option<Urgency> {
        self.urgency
    }

    pub fn row_width(&self) -> f32 {
        match self.urgency {
            Some(_) => list::indicator_width(Some(self.label_width)),
            None => 0.0,
        }
    }

    pub fn body_height(&self) -> f32 {
        let empty = shows_empty(&self.accounts, &self.rows);
        ROW_HEIGHT * (self.rows.len() + usize::from(empty)) as f32
    }

    pub fn on_event(&mut self, event: SystemEvent) -> Response {
        match event {
            SystemEvent::Resumed => self.refresh(),
            SystemEvent::TimeChanged => {
                // Local times and "today" may have changed.
                self.layouts.clear();
                self.refresh().merge(Response::REDRAW)
            }
            SystemEvent::ScaleChanged(scale) => {
                self.text.rescale(scale);
                self.layout_width = 0.0;
                self.label_width = if self.urgency.is_some() { self.text.label_width(&self.label) } else { 0.0 };
                Response::RELAYOUT
            }
        }
    }

    /// Releases the brushes, made again at the next frame (SKL design D10).
    pub fn release_device_resources(&mut self) {
        self.brushes = None;
    }

    /// The indicator is drawn only in a non-empty slot: another calendar
    /// component may have a more urgent one (AC11).
    pub fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = self.brushes.clone() else { return };
        if self.urgency.is_some() && frame.slot.right > frame.slot.left {
            self.text.draw_indicator(target, &frame.slot, self.labels.glyph, Some(&self.label), false, &brushes);
        }
        self.targets.clear();
        if frame.expanded && frame.body.bottom > frame.body.top {
            self.draw_body(target, frame, &brushes);
        }
    }

    pub fn on_click(&mut self, point: Point) -> Click {
        match self.targets.hit(point).and_then(|row| self.rows.get(row)) {
            Some(Row::Event { account, index, .. }) => Click::Open(self.accounts[*account].events[*index].link.clone()),
            Some(Row::Problem { address, .. }) => Click::SignIn(address.clone()),
            None => Click::None,
        }
    }

    pub fn on_hover(&mut self, point: Option<Point>) -> Response {
        if self.targets.hover(point) { Response::REDRAW } else { Response::NONE }
    }

    /// Rebuilds the text layouts when the body width changed.
    fn prepare(&mut self, width: f32) {
        if width != self.layout_width {
            self.layout_width = width;
            self.layouts.clear();
        }
        if self.layouts.is_empty() && !self.rows.is_empty() {
            let today = unsafe { GetLocalTime() };
            let several = self.accounts.len() > 1;
            self.layouts = self
                .rows
                .iter()
                .map(|row| match row {
                    Row::Event { account, index, in_progress } => {
                        let account = &self.accounts[*account];
                        let event = &account.events[*index];
                        let when = time_text(&local(event.start), &local(event.end), &today, *in_progress);
                        let second = second_line(&event.location, several.then_some(account.address.as_str()));
                        self.text.lines(&event.subject, None, &when, &second, width).ok()
                    }
                    Row::Problem { .. } => None,
                })
                .collect();
        }
    }

    fn draw_body(&mut self, target: &ID2D1RenderTarget, frame: &Frame, brushes: &Brushes) {
        let s = frame.scale;
        let body = frame.body;
        self.prepare(body.right - body.left);
        for (index, row) in self.rows.iter().enumerate() {
            let rect = list::row(&body, index, ROW_HEIGHT, s);
            self.targets.add(target, rect, index, s, brushes);
            match row {
                Row::Problem { text, .. } => self.text.draw_info(target, &rect, text, &brushes.white),
                Row::Event { .. } => {
                    if let Some(Some(lines)) = self.layouts.get(index) {
                        self.text.draw_lines(target, lines, &rect, brushes);
                    }
                }
            }
        }
        if shows_empty(&self.accounts, &self.rows) {
            let rect = list::row(&body, self.rows.len(), ROW_HEIGHT, s);
            self.text.draw_info(target, &rect, EMPTY, &brushes.secondary);
        }
    }
}

impl Drop for Calendar {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), self.timer_id);
        }
    }
}

fn ready(accounts: &[Account]) -> impl Iterator<Item = &Account> {
    accounts.iter().filter(|account| account.status == Status::Ready)
}

/// Events the indicator follows: those of the accounts whose last check
/// succeeded (AC10, AC16).
fn live(accounts: &[Account]) -> Vec<&Event> {
    ready(accounts).filter(|account| !account.stale).flat_map(|account| &account.events).collect()
}

/// One sign-in or approval row per account in error, then the next events of
/// every ready account merged by start, ended ones left out.
fn listed(labels: &Labels, accounts: &[Account], now: u64) -> Vec<Row> {
    let several = accounts.len() > 1;
    let mut rows: Vec<Row> = accounts
        .iter()
        .filter_map(|account| {
            let label = match account.status {
                Status::NeedsSignIn => labels.sign_in,
                Status::AdminApproval => labels.admin_approval,
                Status::Waiting | Status::Ready => return None,
            };
            let text = if several { format!("{label} · {}", account.address) } else { label.to_string() };
            Some(Row::Problem { address: account.address.clone(), text })
        })
        .collect();
    let mut events: Vec<(usize, usize, &Event)> = accounts
        .iter()
        .enumerate()
        .filter(|(_, account)| account.status == Status::Ready)
        .flat_map(|(a, account)| account.events.iter().enumerate().map(move |(i, event)| (a, i, event)))
        .filter(|(_, _, event)| event.end > now)
        .collect();
    // Stable: at the same start, account order, then the calendar's order.
    events.sort_by_key(|(_, _, event)| event.start);
    rows.extend(
        events
            .into_iter()
            .take(LISTED)
            .map(|(account, index, event)| Row::Event { account, index, in_progress: event.start <= now }),
    );
    rows
}

/// "No upcoming events": no event listed while an account is ready (AC8).
fn shows_empty(accounts: &[Account], rows: &[Row]) -> bool {
    !rows.iter().any(|row| matches!(row, Row::Event { .. })) && ready(accounts).next().is_some()
}

/// An event about to start takes precedence over one in progress.
fn urgency(events: &[&Event], now: u64) -> Option<Urgency> {
    let soon = events.iter().filter(|e| e.start > now && e.start - now <= SOON).map(|e| e.start).min();
    match soon {
        Some(start) => Some(Urgency::Soon(start)),
        None => events.iter().any(|e| e.start <= now && now < e.end).then_some(Urgency::Now),
    }
}

/// `10 min`, rounded up to the minute, or `now`.
fn label(urgency: Urgency, now: u64) -> String {
    match urgency {
        Urgency::Soon(start) => format!("{} min", start.saturating_sub(now).div_ceil(MINUTE)),
        Urgency::Now => "now".into(),
    }
}

/// Next instant when the indicator or the list changes: an event entering
/// the 15-minute window, each minute change before its start, a start, an end.
fn next_change(events: &[&Event], now: u64) -> Option<u64> {
    events
        .iter()
        .flat_map(|e| {
            let minute = (e.start > now && e.start - now <= SOON)
                .then(|| e.start - ((e.start - now).div_ceil(MINUTE) - 1) * MINUTE);
            [Some(e.start.saturating_sub(SOON)), minute, Some(e.start), Some(e.end)]
        })
        .flatten()
        .filter(|at| *at > now)
        .min()
}

/// The location, followed by the account's address with several accounts.
fn second_line(location: &str, address: Option<&str>) -> String {
    match address {
        Some(address) if location.is_empty() => address.to_string(),
        Some(address) => format!("{location} · {address}"),
        None => location.to_string(),
    }
}

fn now() -> u64 {
    let time = unsafe { GetSystemTimeAsFileTime() };
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// Local time of UTC ticks (the UTC time itself if the conversion fails).
fn local(ticks: u64) -> SYSTEMTIME {
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut utc = SYSTEMTIME::default();
    let _ = unsafe { FileTimeToSystemTime(&file, &mut utc) };
    let mut local = SYSTEMTIME::default();
    match unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) } {
        Ok(()) => local,
        Err(_) => utc,
    }
}

/// `now–HH:MM` in progress, `HH:MM–HH:MM` today, `dd/MM HH:MM` another day.
fn time_text(start: &SYSTEMTIME, end: &SYSTEMTIME, today: &SYSTEMTIME, in_progress: bool) -> String {
    if in_progress {
        format!("now–{:02}:{:02}", end.wHour, end.wMinute)
    } else if (start.wYear, start.wMonth, start.wDay) == (today.wYear, today.wMonth, today.wDay) {
        format!("{:02}:{:02}–{:02}:{:02}", start.wHour, start.wMinute, end.wHour, end.wMinute)
    } else {
        format!("{:02}/{:02} {:02}:{:02}", start.wDay, start.wMonth, start.wHour, start.wMinute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: u64 = MINUTE / 60;
    const NOW: u64 = 1_000_000 * MINUTE;
    const LABELS: Labels = Labels { glyph: 0, sign_in: "Sign in", admin_approval: "Approval" };

    fn event(start_min: i64, end_min: i64) -> Event {
        let at = |m: i64| (NOW as i64 + m * MINUTE as i64) as u64;
        Event { subject: String::new(), location: String::new(), start: at(start_min), end: at(end_min), link: String::new() }
    }

    fn account(address: &str, status: Status, events: Vec<Event>) -> Account {
        Account { address: address.into(), status, stale: false, events }
    }

    fn local(day: u16, hour: u16, minute: u16) -> SYSTEMTIME {
        SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: day, wHour: hour, wMinute: minute, ..Default::default() }
    }

    fn shown(urgency_of: &[Event], now: u64) -> Option<String> {
        let events: Vec<&Event> = urgency_of.iter().collect();
        urgency(&events, now).map(|urgency| label(urgency, now))
    }

    fn event_rows(rows: &[Row]) -> Vec<(usize, usize, bool)> {
        rows.iter()
            .filter_map(|row| match row {
                Row::Event { account, index, in_progress } => Some((*account, *index, *in_progress)),
                Row::Problem { .. } => None,
            })
            .collect()
    }

    #[test]
    fn indicator_rules() {
        // CAL AC4 (OTC AC6): starts in 10 minutes.
        assert_eq!(shown(&[event(10, 40)], NOW).as_deref(), Some("10 min"));
        // Rounded up: 9 min 30 s left shows 10 min.
        assert_eq!(shown(&[event(10, 40)], NOW + 30 * SECOND).as_deref(), Some("10 min"));
        // CAL AC5 (OTC AC7): in progress, nothing within 15 minutes.
        assert_eq!(shown(&[event(-5, 25), event(20, 30)], NOW).as_deref(), Some("now"));
        // About to start takes precedence over in progress.
        assert_eq!(shown(&[event(-5, 25), event(3, 30)], NOW).as_deref(), Some("3 min"));
        // CAL AC6 (OTC AC8): nothing soon, nothing in progress.
        assert_eq!(shown(&[event(-30, -1), event(16, 30)], NOW), None);
    }

    #[test]
    fn lists_three_next_events() {
        // CAL AC1, AC2 (OTC AC3, AC4): the ended event is left out, the one in progress comes first, 3 at most.
        let events = vec![event(-60, -30), event(-5, 25), event(10, 40), event(60, 90), event(120, 150), event(180, 210)];
        let accounts = [account("", Status::Ready, events)];
        assert_eq!(event_rows(&listed(&LABELS, &accounts, NOW)), [(0, 1, true), (0, 2, false), (0, 3, false)]);
    }

    #[test]
    fn no_upcoming_events() {
        // CAL AC8 (OTC AC11).
        let accounts = [account("", Status::Ready, vec![event(-60, -30)])];
        let rows = listed(&LABELS, &accounts, NOW);
        assert!(rows.is_empty());
        assert!(shows_empty(&accounts, &rows));
        let accounts = [account("", Status::Ready, vec![event(10, 40)])];
        assert!(!shows_empty(&accounts, &listed(&LABELS, &accounts, NOW)));
    }

    #[test]
    fn sign_in_needed() {
        // CAL AC9: the sign-in text alone, no indicator, no "No upcoming events".
        let accounts = [account("", Status::NeedsSignIn, Vec::new())];
        let rows = listed(&LABELS, &accounts, NOW);
        assert_eq!(rows, [Row::Problem { address: String::new(), text: "Sign in".into() }]);
        assert!(!shows_empty(&accounts, &rows));
        assert!(live(&accounts).is_empty());
    }

    #[test]
    fn network_cut_keeps_the_list_and_hides_the_indicator() {
        // CAL AC10.
        let mut accounts = [account("", Status::Ready, vec![event(10, 40)])];
        accounts[0].stale = true;
        assert_eq!(event_rows(&listed(&LABELS, &accounts, NOW)), [(0, 0, false)]);
        assert_eq!(urgency(&live(&accounts), NOW), None);
    }

    #[test]
    fn next_change_instants() {
        let at = |m: u64| NOW + m * MINUTE;
        let next = |events: &[Event], now| next_change(&events.iter().collect::<Vec<_>>(), now);
        // Event 2 hours away: entering the 15-minute window.
        assert_eq!(next(&[event(120, 150)], NOW), Some(at(105)));
        // 10 minutes left: the label changes to 9 min in one minute.
        assert_eq!(next(&[event(10, 40)], NOW), Some(at(1)));
        // 9 min 30 s left (shows 10 min): changes in 30 s.
        assert_eq!(next(&[event(10, 40)], NOW + 30 * SECOND), Some(at(1)));
        // In progress: its end.
        assert_eq!(next(&[event(-5, 25)], NOW), Some(at(25)));
        assert_eq!(next(&[event(-30, -1)], NOW), None);
    }

    #[test]
    fn row_times() {
        let today = local(4, 8, 0);
        assert_eq!(time_text(&local(4, 14, 0), &local(4, 14, 30), &today, false), "14:00–14:30");
        assert_eq!(time_text(&local(5, 9, 0), &local(5, 10, 0), &today, false), "05/12 09:00");
        assert_eq!(time_text(&local(4, 7, 30), &local(4, 9, 15), &today, true), "now–09:15");
    }

    #[test]
    fn accounts_merge_by_start() {
        // CAL AC14: 2 events each, the 3 next of both, sorted by start.
        let accounts = [
            account("a@example.com", Status::Ready, vec![event(10, 20), event(90, 100)]),
            account("b@example.com", Status::Ready, vec![event(5, 15), event(30, 40)]),
        ];
        assert_eq!(event_rows(&listed(&LABELS, &accounts, NOW)), [(1, 0, false), (0, 0, false), (1, 1, false)]);
        assert_eq!(second_line("Room 1", Some("a@example.com")), "Room 1 · a@example.com");
        assert_eq!(second_line("", Some("a@example.com")), "a@example.com");
    }

    #[test]
    fn one_account_shows_no_address() {
        // CAL AC15.
        assert_eq!(second_line("Room 1", None), "Room 1");
        assert_eq!(second_line("", None), "");
    }

    #[test]
    fn indicator_across_accounts() {
        // CAL AC16: the event starting in 10 minutes, whichever account it belongs to.
        let accounts = [
            account("a@example.com", Status::Ready, vec![event(60, 90)]),
            account("b@example.com", Status::Ready, vec![event(10, 40)]),
        ];
        assert_eq!(urgency(&live(&accounts), NOW), Some(Urgency::Soon(NOW + 10 * MINUTE)));
        // The events of an account whose last check failed are left out.
        let mut accounts = accounts;
        accounts[1].stale = true;
        assert_eq!(urgency(&live(&accounts), NOW), None);
    }

    #[test]
    fn one_account_needs_sign_in() {
        // CAL AC18: its sign-in row with its address first, then the other account's events.
        let accounts = [
            account("a@example.com", Status::NeedsSignIn, Vec::new()),
            account("b@example.com", Status::Ready, vec![event(10, 40), event(60, 90)]),
        ];
        let rows = listed(&LABELS, &accounts, NOW);
        assert_eq!(rows[0], Row::Problem { address: "a@example.com".into(), text: "Sign in · a@example.com".into() });
        assert_eq!(event_rows(&rows), [(1, 0, false), (1, 1, false)]);
        assert!(!shows_empty(&accounts, &rows));
    }
}
