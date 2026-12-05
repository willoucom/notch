//! Mailbox display shared by the mail components (spec MBX): unread counter
//! in the row, latest unread messages in the body, island notification on new
//! mail. Each component gives its icon, its texts and its messages; the
//! display depends on no service.

use std::time::Duration;

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
use windows::core::Result;

use super::list::{self, Brushes, Lines, ROW_HEIGHT, Targets, Text};
use super::{Frame, Point, Response};

const PEEK: Duration = Duration::from_secs(5);
/// Notification card height in DIPs (also used by the simulated card, spec SKL).
pub(crate) const CARD_HEIGHT: f32 = 44.0;

/// What differs from one mail component to another (spec MBX, "What each
/// mail component provides").
pub struct Labels {
    /// "Segoe Fluent Icons" glyph.
    pub glyph: u16,
    pub empty: &'static str,
    pub sign_in: &'static str,
    pub admin_approval: &'static str,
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

/// What a click asks the component to do.
pub enum Click {
    Open(String),
    SignIn,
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

#[derive(Clone, Copy)]
enum Target {
    Open(usize),
    Notice,
    SignIn,
}

/// What the previous checks saw, to tell new messages apart.
struct Seen {
    newest: u64,
    ids: Vec<String>,
    unread: u32,
}

struct Notice {
    sender: String,
    subject: String,
    more: u32,
    link: String,
}

pub struct Mailbox {
    labels: Labels,
    text: Text,
    brushes: Option<Brushes>,
    notify: bool,
    status: Status,
    /// The last check failed (network or service): data is the last known.
    stale: bool,
    unread: u32,
    /// Newest first.
    messages: Vec<Mail>,
    times: Vec<String>,
    /// `None`: the next update only records the state (no notification).
    seen: Option<Seen>,
    notice: Option<Notice>,
    /// Width of the counter text, in DIPs.
    count_width: f32,
    /// Text layouts of the rows and of the notification, built for `layout_width`.
    rows: Vec<(usize, Lines)>,
    card: Option<Lines>,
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
            status: Status::Waiting,
            stale: false,
            unread: 0,
            messages: Vec::new(),
            times: Vec::new(),
            seen: None,
            notice: None,
            count_width: 0.0,
            rows: Vec::new(),
            card: None,
            layout_width: 0.0,
            targets: Targets::new(),
        })
    }

    pub fn set_notify(&mut self, notify: bool) {
        self.notify = notify;
    }

    /// `latest`: newest first. `signed_in`: the check followed an explicit
    /// sign-in, so it only records the state.
    pub fn update(&mut self, unread: u32, latest: Vec<Mail>, signed_in: bool) -> Response {
        if signed_in {
            self.seen = None;
        }
        let notice = match &self.seen {
            Some(seen) if self.notify => detect(seen, unread, &latest).map(|(index, more)| {
                let message = &latest[index];
                Notice {
                    sender: message.sender.clone(),
                    subject: message.subject.clone(),
                    more,
                    link: message.link.clone(),
                }
            }),
            _ => None,
        };
        let newest = latest.iter().map(|m| key(&m.received)).max().unwrap_or(0);
        self.seen = Some(Seen {
            newest: self.seen.as_ref().map_or(newest, |seen| seen.newest.max(newest)),
            ids: latest.iter().map(|m| m.id.clone()).collect(),
            unread,
        });

        let today = unsafe { GetLocalTime() };
        self.times = latest.iter().map(|m| received_text(&local(&m.received), &today)).collect();
        self.messages = latest;
        self.unread = unread;
        self.status = Status::Ready;
        self.stale = false;
        self.rows.clear();
        self.targets.reset_hover();
        self.count_width = self.text.label_width(&count_text(self.unread));

        let mut response = Response::RELAYOUT;
        if notice.is_some() {
            self.notice = notice;
            self.card = None;
            response.peek = Some(PEEK);
        }
        response
    }

    pub fn problem(&mut self, problem: Problem) -> Response {
        match problem {
            Problem::Unavailable if self.status == Status::Ready => {
                self.stale = true;
                Response::REDRAW
            }
            Problem::Unavailable => Response::NONE,
            Problem::NeedsSignIn | Problem::AdminApproval => {
                self.status = if problem == Problem::NeedsSignIn { Status::NeedsSignIn } else { Status::AdminApproval };
                self.stale = false;
                self.unread = 0;
                self.messages.clear();
                self.times.clear();
                self.rows.clear();
                self.seen = None;
                self.notice = None;
                self.card = None;
                self.targets.reset_hover();
                Response::RELAYOUT
            }
        }
    }

    /// The island collapsed after a notification: the notification is over
    /// and is not shown again with another one (MBX AC13).
    pub fn end_peek(&mut self) -> Response {
        if self.notice.take().is_some() {
            self.card = None;
            Response::RELAYOUT
        } else {
            Response::NONE
        }
    }

    pub fn rescale(&mut self, scale: f32) -> Response {
        self.text.rescale(scale);
        self.layout_width = 0.0;
        self.count_width = self.text.label_width(&count_text(self.unread));
        Response::RELAYOUT
    }

    /// `None`: no indicator; `Some(with_count)` otherwise.
    fn indicator(&self) -> Option<bool> {
        match self.status {
            Status::Waiting => None,
            Status::NeedsSignIn | Status::AdminApproval => Some(false),
            Status::Ready => (self.unread > 0).then_some(true),
        }
    }

    pub fn row_width(&self) -> f32 {
        match self.indicator() {
            None => 0.0,
            Some(with_count) => list::indicator_width(with_count.then_some(self.count_width)),
        }
    }

    pub fn body_height(&self, peeking: bool) -> f32 {
        if peeking {
            return if self.notice.is_some() { CARD_HEIGHT } else { 0.0 };
        }
        match self.status {
            Status::Waiting => 0.0,
            Status::NeedsSignIn | Status::AdminApproval => ROW_HEIGHT,
            Status::Ready => ROW_HEIGHT * self.messages.len().max(1) as f32,
        }
    }

    pub fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = self.brushes.clone() else { return };
        if let Some(with_count) = self.indicator() {
            let dim = self.stale || self.status != Status::Ready;
            let count = with_count.then(|| count_text(self.unread));
            self.text.draw_indicator(target, &frame.slot, self.labels.glyph, count.as_deref(), dim, &brushes);
        }
        self.targets.clear();
        if frame.expanded && frame.body.bottom > frame.body.top {
            self.draw_body(target, frame, &brushes);
        }
    }

    pub fn on_click(&mut self, point: Point) -> Click {
        match self.targets.hit(point) {
            Some(Target::Open(index)) => {
                self.messages.get(index).map_or(Click::None, |message| Click::Open(message.link.clone()))
            }
            Some(Target::Notice) => self.notice.as_ref().map_or(Click::None, |notice| Click::Open(notice.link.clone())),
            Some(Target::SignIn) => Click::SignIn,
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
            self.rows.clear();
            self.card = None;
        }
        if self.rows.is_empty() && !self.messages.is_empty() {
            self.rows = self
                .messages
                .iter()
                .zip(&self.times)
                .enumerate()
                .filter_map(|(index, (message, time))| {
                    self.text.lines(&message.sender, time, &message.subject, width).ok().map(|lines| (index, lines))
                })
                .collect();
        }
        if self.card.is_none()
            && let Some(notice) = &self.notice
        {
            let more = if notice.more > 0 { format!("and {} more", notice.more) } else { String::new() };
            self.card = self.text.lines(&notice.sender, &more, &notice.subject, width).ok();
        }
    }

    fn draw_body(&mut self, target: &ID2D1RenderTarget, frame: &Frame, brushes: &Brushes) {
        let s = frame.scale;
        let body = frame.body;
        self.prepare(body.right - body.left);

        if frame.peeking {
            let rect = list::row(&body, 0, CARD_HEIGHT, s);
            self.targets.add(target, rect, Target::Notice, s, brushes);
            if let Some(card) = &self.card {
                self.text.draw_lines(target, card, &rect, brushes);
            }
            return;
        }
        let info = match self.status {
            Status::Waiting => return,
            Status::NeedsSignIn => Some((self.labels.sign_in, true)),
            Status::AdminApproval => Some((self.labels.admin_approval, true)),
            Status::Ready if self.messages.is_empty() => Some((self.labels.empty, false)),
            Status::Ready => None,
        };
        if let Some((message, sign_in)) = info {
            let rect = list::row(&body, 0, ROW_HEIGHT, s);
            if sign_in {
                self.targets.add(target, rect, Target::SignIn, s, brushes);
            }
            let brush = if sign_in { &brushes.white } else { &brushes.secondary };
            self.text.draw_info(target, &rect, message, brush);
            return;
        }
        for (row, (index, lines)) in self.rows.iter().enumerate() {
            let rect = list::row(&body, row, ROW_HEIGHT, s);
            self.targets.add(target, rect, Target::Open(*index), s, brushes);
            self.text.draw_lines(target, lines, &rect, brushes);
        }
    }
}

fn count_text(unread: u32) -> String {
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
        Mail { id: id.into(), sender: String::new(), subject: String::new(), received, link: String::new() }
    }

    fn seen(unread: u32, latest: &[Mail]) -> Seen {
        Seen {
            newest: latest.iter().map(|m| key(&m.received)).max().unwrap_or(0),
            ids: latest.iter().map(|m| m.id.clone()).collect(),
            unread,
        }
    }

    const LABELS: Labels = Labels { glyph: 0xE715, empty: "empty", sign_in: "sign in", admin_approval: "approval" };

    #[test]
    fn notification_ends_with_the_peek() {
        let mut mailbox = Mailbox::new(LABELS, 1.0, true).unwrap();
        mailbox.update(1, vec![message("a", time(4, 9, 0))], false);
        let response = mailbox.update(2, vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))], false);
        assert_eq!(response.peek, Some(PEEK));
        assert_eq!(mailbox.body_height(true), CARD_HEIGHT);

        // MBX AC13: once ended, the card is not shown with another mailbox's notification.
        assert!(mailbox.end_peek().relayout);
        assert_eq!(mailbox.body_height(true), 0.0);
        assert!(!mailbox.end_peek().relayout);
    }

    #[test]
    fn no_notification_when_turned_off() {
        // MBX AC9: the counter and the list update, the island does not expand.
        let mut mailbox = Mailbox::new(LABELS, 1.0, false).unwrap();
        mailbox.update(1, vec![message("a", time(4, 9, 0))], false);
        let response = mailbox.update(2, vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))], false);
        assert!(response.relayout);
        assert_eq!(response.peek, None);
        assert_eq!(mailbox.body_height(false), 2.0 * ROW_HEIGHT);
    }

    #[test]
    fn mailboxes_share_one_layout() {
        // MBX AC12: only the icon and the texts differ.
        let other = Labels { glyph: 0xE8A8, empty: "other empty", sign_in: "other sign in", admin_approval: "other" };
        let mut first = Mailbox::new(LABELS, 1.0, true).unwrap();
        let mut second = Mailbox::new(other, 1.0, true).unwrap();
        let latest = vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))];
        first.update(12, latest.clone(), false);
        second.update(12, latest, false);
        assert_eq!(first.row_width(), second.row_width());
        assert_eq!(first.body_height(false), second.body_height(false));
        assert_eq!(first.body_height(false), 2.0 * ROW_HEIGHT);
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
}
