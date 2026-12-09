//! Mailbox display shared by the mail components (spec MBX): unread counter
//! in the row, latest unread messages in the body, island notification on new
//! mail (spec NTF). Each component gives its icon, its texts and its messages;
//! the display depends on no service.
//!
//! A component may be signed in to several accounts (spec MBX, "Several
//! accounts"): the state is kept per account and merged for the display. A
//! component with one account uses an empty address.

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
use windows::core::Result;

use super::list::{self, Brushes, Lines, ROW_HEIGHT, Targets, Text};
use super::notifications::Notification;
use super::{Frame, Point, Response};

/// Rows of the expanded list (spec MBX).
const LISTED: usize = 5;

/// What differs from one mail component to another (spec MBX, "What each
/// mail component provides").
pub struct Labels {
    /// "Segoe Fluent Icons" glyph.
    pub glyph: u16,
    pub empty: &'static str,
    pub sign_in: &'static str,
    pub admin_approval: &'static str,
    /// Opens a message link, with the component's own link check; called by
    /// a click on a notification.
    pub open: fn(&str),
}

/// One unread message.
#[derive(Clone, Debug)]
pub struct Mail {
    pub id: String,
    pub sender: String,
    pub subject: String,
    /// UTC.
    pub received: SYSTEMTIME,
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

/// The result of one account's check: unread count and latest unread
/// messages, newest first, or a problem.
pub type Check = std::result::Result<(u32, Vec<Mail>), Problem>;

/// What a click asks the component to do.
pub enum Click {
    Open(String),
    /// Sign in again the account with this address (empty: the component's
    /// only account, or a new one).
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

impl Status {
    fn is_problem(self) -> bool {
        matches!(self, Status::NeedsSignIn | Status::AdminApproval)
    }
}

#[derive(Clone, Copy)]
enum Target {
    Open(usize),
    SignIn(usize),
}

/// What the previous checks saw, to tell new messages apart.
struct Seen {
    newest: u64,
    ids: Vec<String>,
    unread: u32,
}

struct Account {
    address: String,
    status: Status,
    /// The last check failed (network or service): data is the last known.
    stale: bool,
    unread: u32,
    /// Newest first.
    messages: Vec<Mail>,
    /// `None`: the next update only records the state (no notification).
    seen: Option<Seen>,
}

impl Account {
    fn new(address: String) -> Self {
        Self { address, status: Status::Waiting, stale: false, unread: 0, messages: Vec::new(), seen: None }
    }
}

/// A row of the expanded list.
enum Row {
    /// An account that needs a sign-in or an administrator approval.
    Problem { address: String, text: String },
    /// `account`: the address shown on the row, with several accounts.
    Message { mail: Mail, account: Option<String>, time: String },
}

pub struct Mailbox {
    labels: Labels,
    text: Text,
    brushes: Option<Brushes>,
    notify: bool,
    accounts: Vec<Account>,
    /// Sum of the unread counts of the ready accounts.
    unread: u32,
    rows: Vec<Row>,
    /// Width of the counter text, in DIPs.
    count_width: f32,
    /// Text layouts of the message rows, by row, built for `layout_width`.
    layouts: Vec<Option<Lines>>,
    layout_width: f32,
    targets: Targets<Target>,
}

impl Mailbox {
    pub fn new(labels: Labels, scale: f32, notify: bool) -> Result<Self> {
        Ok(Self {
            labels,
            text: Text::new(scale)?,
            brushes: None,
            notify,
            accounts: Vec::new(),
            unread: 0,
            rows: Vec::new(),
            count_width: 0.0,
            layouts: Vec::new(),
            layout_width: 0.0,
            targets: Targets::new(),
        })
    }

    pub fn set_notify(&mut self, notify: bool) {
        self.notify = notify;
    }

    /// A component with one account. `latest`: newest first. `signed_in`: the
    /// check followed an explicit sign-in, so it only records the state.
    pub fn update(&mut self, unread: u32, latest: Vec<Mail>, signed_in: bool) -> Response {
        self.update_all(vec![(String::new(), Ok((unread, latest)))], signed_in.then_some(""))
    }

    /// A component with one account.
    pub fn problem(&mut self, problem: Problem) -> Response {
        self.update_all(vec![(String::new(), Err(problem))], None)
    }

    /// One round of checks: every account, in the component's order. An
    /// account missing from the round is dropped. `signed_in`: the account
    /// that has just signed in, whose messages already there do not notify.
    pub fn update_all(&mut self, round: Vec<(String, Check)>, signed_in: Option<&str>) -> Response {
        let mut previous = std::mem::take(&mut self.accounts);
        // Per account with new mail: its most recent new message and the number of new ones.
        let mut new_mail: Vec<(Mail, String, u32)> = Vec::new();
        for (address, check) in round {
            let mut account = match previous.iter().position(|account| account.address == address) {
                Some(index) => previous.swap_remove(index),
                None => Account::new(address),
            };
            if signed_in == Some(account.address.as_str()) {
                account.seen = None;
            }
            match check {
                Ok((unread, latest)) => {
                    if let Some(seen) = account.seen.as_ref().filter(|_| self.notify)
                        && let Some((index, more)) = detect(seen, unread, &latest)
                    {
                        new_mail.push((latest[index].clone(), account.address.clone(), more + 1));
                    }
                    let newest = latest.iter().map(|m| key(&m.received)).max().unwrap_or(0);
                    account.seen = Some(Seen {
                        newest: account.seen.as_ref().map_or(newest, |seen| seen.newest.max(newest)),
                        ids: latest.iter().map(|m| m.id.clone()).collect(),
                        unread,
                    });
                    account.messages = latest;
                    account.unread = unread;
                    account.status = Status::Ready;
                    account.stale = false;
                }
                Err(Problem::Unavailable) => account.stale = account.status == Status::Ready,
                Err(problem) => {
                    account.status = if problem == Problem::NeedsSignIn { Status::NeedsSignIn } else { Status::AdminApproval };
                    account.stale = false;
                    account.unread = 0;
                    account.messages.clear();
                    account.seen = None;
                }
            }
            self.accounts.push(account);
        }
        let notification = self.notification(new_mail);
        self.rebuild();
        Response { notifications: notification.into_iter().collect(), ..Response::RELAYOUT }
    }

    /// Drops the accounts no longer `listed` at once, without waiting for the
    /// next round (CMP AC19).
    pub fn retain(&mut self, listed: &[String]) -> Response {
        let before = self.accounts.len();
        self.accounts.retain(|account| listed.contains(&account.address));
        if self.accounts.len() == before {
            return Response::NONE;
        }
        self.rebuild();
        Response::RELAYOUT
    }

    /// The most recent new message of all the accounts; "and N more" counts
    /// the new messages of every account (spec MBX, "count as one mailbox").
    fn notification(&self, new_mail: Vec<(Mail, String, u32)>) -> Option<Notification> {
        let total: u32 = new_mail.iter().map(|(_, _, count)| count).sum();
        let (message, address, _) = new_mail.into_iter().max_by_key(|(mail, _, _)| key(&mail.received))?;
        let (open, link) = (self.labels.open, message.link);
        let text = match self.shown(&address) {
            Some(address) => format!("{} · {address}", message.subject),
            None => message.subject,
        };
        Some(Notification {
            title: message.sender,
            note: if total > 1 { format!("and {} more", total - 1) } else { String::new() },
            text,
            click: Some(Box::new(move || open(&link))),
        })
    }

    /// The address to show for an account: only with several accounts.
    fn shown(&self, address: &str) -> Option<String> {
        (self.accounts.len() > 1).then(|| address.to_string())
    }

    /// Counter and rows from the accounts.
    fn rebuild(&mut self) {
        let today = unsafe { GetLocalTime() };
        let mut rows: Vec<Row> = self
            .accounts
            .iter()
            .filter(|account| account.status.is_problem())
            .map(|account| {
                let label =
                    if account.status == Status::NeedsSignIn { self.labels.sign_in } else { self.labels.admin_approval };
                let text = match self.shown(&account.address) {
                    Some(address) => format!("{label} · {address}"),
                    None => label.to_string(),
                };
                Row::Problem { address: account.address.clone(), text }
            })
            .collect();
        let ready = || self.accounts.iter().filter(|account| account.status == Status::Ready);
        let mut messages: Vec<(&Mail, &str)> =
            ready().flat_map(|account| account.messages.iter().map(|mail| (mail, account.address.as_str()))).collect();
        messages.sort_by_key(|(mail, _)| std::cmp::Reverse(key(&mail.received)));
        rows.extend(messages.into_iter().take(LISTED).map(|(mail, address)| Row::Message {
            mail: mail.clone(),
            account: self.shown(address),
            time: received_text(&local(&mail.received), &today),
        }));
        self.unread = ready().map(|account| account.unread).sum();
        self.rows = rows;
        self.layouts.clear();
        self.targets.reset_hover();
        self.count_width = self.text.label_width(&count_text(self.unread));
    }

    pub fn rescale(&mut self, scale: f32) -> Response {
        self.text.rescale(scale);
        self.layout_width = 0.0;
        self.count_width = self.text.label_width(&count_text(self.unread));
        Response::RELAYOUT
    }

    fn any(&self, status: impl Fn(Status) -> bool) -> bool {
        self.accounts.iter().any(|account| status(account.status))
    }

    /// `None`: no indicator; `Some(with_count)` otherwise.
    fn indicator(&self) -> Option<bool> {
        if self.unread > 0 {
            Some(true)
        } else if self.any(Status::is_problem) {
            Some(false)
        } else {
            None
        }
    }

    pub fn row_width(&self) -> f32 {
        match self.indicator() {
            None => 0.0,
            Some(with_count) => list::indicator_width(with_count.then_some(self.count_width)),
        }
    }

    pub fn body_height(&self) -> f32 {
        let rows = match self.rows.len() {
            0 if self.any(|status| status == Status::Ready) => 1,
            rows => rows,
        };
        ROW_HEIGHT * rows as f32
    }

    /// Releases the brushes, made again at the next frame (SKL design D10).
    pub fn release_device_resources(&mut self) {
        self.brushes = None;
    }

    pub fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = self.brushes.clone() else { return };
        if let Some(with_count) = self.indicator() {
            let dim = self.accounts.iter().any(|account| account.stale || account.status.is_problem());
            let count = with_count.then(|| count_text(self.unread));
            self.text.draw_indicator(target, &frame.slot, self.labels.glyph, count.as_deref(), dim, &brushes);
        }
        self.targets.clear();
        if frame.expanded && frame.body.bottom > frame.body.top {
            self.draw_body(target, frame, &brushes);
        }
    }

    pub fn on_click(&mut self, point: Point) -> Click {
        match self.targets.hit(point).and_then(|target| match target {
            Target::Open(row) | Target::SignIn(row) => self.rows.get(row),
        }) {
            Some(Row::Message { mail, .. }) => Click::Open(mail.link.clone()),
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
        if self.layouts.is_empty() {
            self.layouts = self
                .rows
                .iter()
                .map(|row| match row {
                    Row::Message { mail, account, time } => {
                        self.text.lines(&mail.sender, account.as_deref(), time, &mail.subject, width).ok()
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
        if self.rows.is_empty() {
            if self.any(|status| status == Status::Ready) {
                let rect = list::row(&body, 0, ROW_HEIGHT, s);
                self.text.draw_info(target, &rect, self.labels.empty, &brushes.secondary);
            }
            return;
        }
        for (index, row) in self.rows.iter().enumerate() {
            let rect = list::row(&body, index, ROW_HEIGHT, s);
            match row {
                Row::Problem { text, .. } => {
                    self.targets.add(target, rect, Target::SignIn(index), s, brushes);
                    self.text.draw_info(target, &rect, text, &brushes.white);
                }
                Row::Message { .. } => {
                    self.targets.add(target, rect, Target::Open(index), s, brushes);
                    if let Some(Some(lines)) = self.layouts.get(index) {
                        self.text.draw_lines(target, lines, &rect, brushes);
                    }
                }
            }
        }
    }
}

/// A counter as shown in the collapsed island: `99+` above 99.
pub(crate) fn count_text(unread: u32) -> String {
    if unread > 99 { "99+".into() } else { unread.to_string() }
}

/// Local time of a UTC time (the UTC time itself if the conversion fails).
fn local(utc: &SYSTEMTIME) -> SYSTEMTIME {
    let mut local = SYSTEMTIME::default();
    match unsafe { SystemTimeToTzSpecificLocalTime(None, utc, &mut local) } {
        Ok(()) => local,
        Err(_) => *utc,
    }
}

/// Sortable key of a time.
fn key(t: &SYSTEMTIME) -> u64 {
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]
        .iter()
        .fold(0u64, |key, part| key * 100 + u64::from(*part))
}

/// `HH:MM` when received today, `dd/MM` before.
fn received_text(local: &SYSTEMTIME, today: &SYSTEMTIME) -> String {
    if (local.wYear, local.wMonth, local.wDay) == (today.wYear, today.wMonth, today.wDay) {
        format!("{:02}:{:02}", local.wHour, local.wMinute)
    } else {
        format!("{:02}/{:02}", local.wDay, local.wMonth)
    }
}

/// Index in `latest` of the most recent new message, and the number of other
/// new messages. New: unread, not displayed before, received after the newest
/// message seen.
fn detect(seen: &Seen, unread: u32, latest: &[Mail]) -> Option<(usize, u32)> {
    let new: Vec<usize> = latest
        .iter()
        .enumerate()
        .filter(|(_, m)| key(&m.received) >= seen.newest && !seen.ids.contains(&m.id))
        .map(|(index, _)| index)
        .collect();
    let first = *new.first()?;
    let count = (new.len() as u32).max(unread.saturating_sub(seen.unread));
    Some((first, count - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(day: u16, hour: u16, minute: u16) -> SYSTEMTIME {
        SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: day, wHour: hour, wMinute: minute, ..Default::default() }
    }

    fn message(id: &str, received: SYSTEMTIME) -> Mail {
        Mail { id: id.into(), sender: String::new(), subject: id.into(), received, link: String::new() }
    }

    fn seen(unread: u32, latest: &[Mail]) -> Seen {
        Seen {
            newest: latest.iter().map(|m| key(&m.received)).max().unwrap_or(0),
            ids: latest.iter().map(|m| m.id.clone()).collect(),
            unread,
        }
    }

    fn ignore(_: &str) {}

    const LABELS: Labels =
        Labels { glyph: 0xE715, empty: "empty", sign_in: "sign in", admin_approval: "approval", open: ignore };

    fn ok(address: &str, unread: u32, latest: Vec<Mail>) -> (String, Check) {
        (address.into(), Ok((unread, latest)))
    }

    /// Ids of the message rows, in display order.
    fn listed(mailbox: &Mailbox) -> Vec<&str> {
        mailbox
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Message { mail, .. } => Some(mail.id.as_str()),
                Row::Problem { .. } => None,
            })
            .collect()
    }

    #[test]
    fn new_mail_sends_one_notification() {
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update(1, vec![message("a", time(4, 9, 0))], false);
        let latest = vec![message("c", time(4, 11, 0)), message("b", time(4, 10, 0)), message("a", time(4, 9, 0))];
        let response = mailbox.update(3, latest.clone(), false);
        assert_eq!(response.notifications.len(), 1);
        assert_eq!(response.notifications[0].note, "and 1 more");
        assert!(response.notifications[0].click.is_some());

        // MBX AC13: a notification is sent once; the next check sends none.
        assert!(mailbox.update(3, latest, false).notifications.is_empty());
    }

    #[test]
    fn no_notification_when_turned_off() {
        // MBX AC9: the counter and the list update, the island does not expand.
        let mut mailbox = Mailbox::new(LABELS, 1.0, false).unwrap();
        mailbox.update(1, vec![message("a", time(4, 9, 0))], false);
        let response = mailbox.update(2, vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))], false);
        assert!(response.relayout);
        assert!(response.notifications.is_empty());
        assert_eq!(mailbox.body_height(), 2.0 * ROW_HEIGHT);
    }

    #[test]
    fn no_notification_at_start() {
        // MBX AC8: the unread messages of the first check do not notify.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        let response = mailbox.update(2, vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))], false);
        assert!(response.notifications.is_empty());
    }

    #[test]
    fn no_unread_mail() {
        // MBX AC3: no indicator; the body has one row, for the empty-list text.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update(0, Vec::new(), false);
        assert_eq!(mailbox.indicator(), None);
        assert_eq!(mailbox.row_width(), 0.0);
        assert!(mailbox.rows.is_empty());
        assert_eq!(mailbox.body_height(), ROW_HEIGHT);
    }

    #[test]
    fn needs_sign_in() {
        // MBX AC10: an indicator without a counter, and the sign-in row.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update(2, vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))], false);
        mailbox.problem(Problem::NeedsSignIn);
        assert_eq!(mailbox.indicator(), Some(false));
        assert_eq!(mailbox.unread, 0);
        assert!(matches!(&mailbox.rows[..], [Row::Problem { address, text }] if address.is_empty() && text == "sign in"));
    }

    #[test]
    fn network_cut_keeps_last_state() {
        // MBX AC11: the last counter and list stay, marked stale (dimmed icon).
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update(2, vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))], false);
        mailbox.problem(Problem::Unavailable);
        assert_eq!(mailbox.unread, 2);
        assert_eq!(listed(&mailbox), ["b", "a"]);
        assert!(mailbox.accounts[0].stale);
    }

    #[test]
    fn mailboxes_share_one_layout() {
        // MBX AC12: only the icon and the texts differ.
        let other =
            Labels { glyph: 0xE8A8, empty: "other empty", sign_in: "other sign in", admin_approval: "other", open: ignore };
        let mut first = Mailbox::new(LABELS, 1.0, true).unwrap();
        let mut second = Mailbox::new(other, 1.0, true).unwrap();
        let latest = vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))];
        first.update(12, latest.clone(), false);
        second.update(12, latest, false);
        assert_eq!(first.row_width(), second.row_width());
        assert_eq!(first.body_height(), second.body_height());
        assert_eq!(first.body_height(), 2.0 * ROW_HEIGHT);
    }

    #[test]
    fn counter_caps_at_99() {
        assert_eq!(count_text(3), "3");
        assert_eq!(count_text(99), "99");
        assert_eq!(count_text(120), "99+");
    }

    #[test]
    fn received_time_or_date() {
        let today = time(4, 18, 0);
        assert_eq!(received_text(&time(4, 9, 5), &today), "09:05");
        assert_eq!(received_text(&time(3, 23, 59), &today), "03/12");
    }

    #[test]
    fn detects_new_messages() {
        let before = vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))];
        let seen = seen(2, &before);
        assert!(detect(&seen, 2, &before).is_none());

        // Two new messages (MBX AC7): the most recent, and 1 more.
        let after = vec![
            message("d", time(4, 11, 30)),
            message("c", time(4, 11, 0)),
            message("b", time(4, 10, 0)),
            message("a", time(4, 9, 0)),
        ];
        assert_eq!(detect(&seen, 4, &after), Some((0, 1)));

        // A message read elsewhere is not new mail.
        assert!(detect(&seen, 1, &[message("a", time(4, 9, 0))]).is_none());

        // An old message marked unread again is not new mail.
        let older = vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0)), message("z", time(3, 8, 0))];
        assert!(detect(&seen, 3, &older).is_none());
    }

    #[test]
    fn accounts_add_up() {
        // MBX AC16, AC17: the counters add up; the 5 most recent of both, newest first, with their address.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        let first = vec![message("a2", time(4, 10, 0)), message("a1", time(4, 8, 0))];
        let second = vec![
            message("b5", time(4, 11, 0)),
            message("b4", time(4, 9, 0)),
            message("b3", time(4, 7, 0)),
            message("b2", time(4, 6, 0)),
            message("b1", time(4, 5, 0)),
        ];
        mailbox.update_all(vec![ok("a@x", 2, first), ok("b@x", 3, second)], None);
        assert_eq!(mailbox.unread, 5);
        assert_eq!(listed(&mailbox), ["b5", "a2", "b4", "a1", "b3"]);
        assert!(mailbox.rows.iter().all(|row| matches!(row, Row::Message { account: Some(_), .. })));
    }

    #[test]
    fn one_account_shows_no_address() {
        // MBX AC18.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update_all(vec![ok("a@x", 1, vec![message("a", time(4, 9, 0))])], None);
        let response = mailbox.update_all(
            vec![ok("a@x", 2, vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))])],
            None,
        );
        assert!(mailbox.rows.iter().all(|row| matches!(row, Row::Message { account: None, .. })));
        assert_eq!(response.notifications[0].text, "b");
    }

    #[test]
    fn notification_across_accounts() {
        // MBX AC19: the most recent new message of all accounts, its address, and the others counted.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update_all(vec![ok("a@x", 0, Vec::new()), ok("b@x", 0, Vec::new())], None);
        let response = mailbox.update_all(
            vec![ok("a@x", 1, vec![message("a", time(4, 9, 0))]), ok("b@x", 1, vec![message("b", time(4, 10, 0))])],
            None,
        );
        assert_eq!(response.notifications.len(), 1);
        assert_eq!(response.notifications[0].text, "b · b@x");
        assert_eq!(response.notifications[0].note, "and 1 more");
    }

    #[test]
    fn account_signed_in_does_not_notify() {
        // MBX AC8, for an account already listed that has just signed in again.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update_all(vec![ok("a@x", 0, Vec::new()), ok("b@x", 0, Vec::new())], None);
        let response = mailbox
            .update_all(vec![ok("a@x", 0, Vec::new()), ok("b@x", 1, vec![message("b", time(4, 10, 0))])], Some("b@x"));
        assert!(response.notifications.is_empty());
    }

    #[test]
    fn one_account_needs_sign_in() {
        // MBX AC21: the other account's mail stays; its sign-in row comes first and signs in that account.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        let latest = vec![message("c", time(4, 11, 0)), message("b", time(4, 10, 0)), message("a", time(4, 9, 0))];
        mailbox.update_all(vec![("a@x".into(), Err(Problem::NeedsSignIn)), ok("b@x", 3, latest)], None);
        assert_eq!(mailbox.indicator(), Some(true));
        assert_eq!(mailbox.unread, 3);
        assert_eq!(mailbox.body_height(), 4.0 * ROW_HEIGHT);
        match &mailbox.rows[0] {
            Row::Problem { address, text } => {
                assert_eq!(address, "a@x");
                assert_eq!(text, "sign in · a@x");
            }
            Row::Message { .. } => panic!("the sign-in row comes first"),
        }
    }

    #[test]
    fn removed_account_leaves() {
        // An account missing from the round is dropped (CMP AC19).
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update_all(
            vec![ok("a@x", 1, vec![message("a", time(4, 9, 0))]), ok("b@x", 1, vec![message("b", time(4, 10, 0))])],
            None,
        );
        mailbox.update_all(vec![ok("b@x", 1, vec![message("b", time(4, 10, 0))])], None);
        assert_eq!(mailbox.unread, 1);
        assert_eq!(listed(&mailbox), ["b"]);
        assert!(mailbox.rows.iter().all(|row| matches!(row, Row::Message { account: None, .. })));
    }

    #[test]
    fn removed_account_leaves_before_the_next_round() {
        // CMP AC19: its data leaves the island as soon as it is no longer listed.
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update_all(
            vec![ok("a@x", 1, vec![message("a", time(4, 9, 0))]), ok("b@x", 1, vec![message("b", time(4, 10, 0))])],
            None,
        );
        mailbox.retain(&["b@x".to_string()]);
        assert_eq!(mailbox.unread, 1);
        assert_eq!(listed(&mailbox), ["b"]);
    }
}
