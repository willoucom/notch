//! Outlook 365 component (spec OTK): unread counter in the row, latest unread
//! messages in the body, island notification on new mail.
//!
//! The UI thread only draws and reacts; the worker thread signs in, requests
//! Graph and posts updates.

mod inbox;

use std::any::Any;
use std::time::Duration;

use windows::Win32::Foundation::{E_FAIL, SYSTEMTIME};
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::Result;

use super::list::{self, Brushes, Lines, ROW_HEIGHT, Targets, Text};
use super::{Component, Descriptor, Frame, Host, OptionDescriptor, Point, Response, SystemEvent};
use crate::microsoft365::open_link;
use crate::microsoft365::time;
use crate::microsoft365::worker::{Command, Job, Problem, Update, Worker};
use inbox::{Inbox, Message};

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "outlook365",
    name: "Outlook 365",
    // Enabling it signs in: only on the user's request.
    enabled_by_default: false,
    options: &[OptionDescriptor { id: "notify", name: "Notify on new mail", default: true }],
    create: Outlook365::create,
};
/// Index of the "notify" option.
const NOTIFY: usize = 0;

const JOB: Job<Inbox> = Job {
    scope: "https://graph.microsoft.com/Mail.Read",
    period: Duration::from_secs(60),
    fetch: inbox::fetch,
};
const PEEK: Duration = Duration::from_secs(5);
/// Windows "Mail" glyph.
const GLYPH: u16 = 0xE715;
/// Notification card height in DIPs (also used by the simulated card, spec SKL).
pub(crate) const CARD_HEIGHT: f32 = 44.0;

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

struct Outlook365 {
    worker: Worker,
    text: Text,
    brushes: Option<Brushes>,
    notify: bool,
    status: Status,
    /// The last check failed (network or service): data is the last known.
    stale: bool,
    unread: u32,
    /// Newest first.
    messages: Vec<Message>,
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

impl Outlook365 {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let text = Text::new(host.scale)?;
        let poster = host.poster;
        let worker = Worker::start(move |update: Update<Inbox>| poster.post(Box::new(update)), host.hwnd(), host.by_user, JOB)
            .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self {
            worker,
            text,
            brushes: None,
            notify: host.options.get(NOTIFY).copied().unwrap_or(true),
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
        }))
    }

    /// `None`: no indicator; `Some(with_count)` otherwise.
    fn indicator(&self) -> Option<bool> {
        match self.status {
            Status::Waiting => None,
            Status::NeedsSignIn | Status::AdminApproval => Some(false),
            Status::Ready => (self.unread > 0).then_some(true),
        }
    }

    fn update(&mut self, inbox: Inbox, signed_in: bool) -> Response {
        if signed_in {
            self.seen = None;
        }
        let notice = match &self.seen {
            Some(seen) if self.notify => detect(seen, &inbox).map(|(index, more)| {
                let message = &inbox.latest[index];
                Notice {
                    sender: message.sender.clone(),
                    subject: message.subject.clone(),
                    more,
                    link: message.web_link.clone(),
                }
            }),
            _ => None,
        };
        let newest = inbox.latest.iter().map(|m| key(&m.received)).max().unwrap_or(0);
        self.seen = Some(Seen {
            newest: self.seen.as_ref().map_or(newest, |seen| seen.newest.max(newest)),
            ids: inbox.latest.iter().map(|m| m.id.clone()).collect(),
            unread: inbox.unread,
        });

        let today = unsafe { GetLocalTime() };
        self.times = inbox.latest.iter().map(|m| received_text(&time::local(&m.received), &today)).collect();
        self.messages = inbox.latest;
        self.unread = inbox.unread;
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

    fn problem(&mut self, problem: Problem) -> Response {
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
            Status::NeedsSignIn => Some(("Sign in to see your mail", true)),
            Status::AdminApproval => Some(("Your organization requires an administrator to approve Notch", true)),
            Status::Ready if self.messages.is_empty() => Some(("No unread mail", false)),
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

impl Component for Outlook365 {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = self.brushes.clone() else { return };
        if let Some(with_count) = self.indicator() {
            let dim = self.stale || self.status != Status::Ready;
            let count = with_count.then(|| count_text(self.unread));
            self.text.draw_indicator(target, &frame.slot, GLYPH, count.as_deref(), dim, &brushes);
        }
        self.targets.clear();
        if frame.expanded && frame.body.bottom > frame.body.top {
            self.draw_body(target, frame, &brushes);
        }
    }

    fn row_width(&self) -> f32 {
        match self.indicator() {
            None => 0.0,
            Some(with_count) => list::indicator_width(with_count.then_some(self.count_width)),
        }
    }

    fn body_height(&self, peeking: bool) -> f32 {
        if peeking {
            return if self.notice.is_some() { CARD_HEIGHT } else { 0.0 };
        }
        match self.status {
            Status::Waiting => 0.0,
            Status::NeedsSignIn | Status::AdminApproval => ROW_HEIGHT,
            Status::Ready => ROW_HEIGHT * self.messages.len().max(1) as f32,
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
                self.layout_width = 0.0;
                self.count_width = self.text.label_width(&count_text(self.unread));
                Response::RELAYOUT
            }
            SystemEvent::TimeChanged => Response::NONE,
        }
    }

    fn on_click(&mut self, point: Point) -> Response {
        match self.targets.hit(point) {
            Some(Target::Open(index)) => {
                if let Some(message) = self.messages.get(index) {
                    open_link(&message.web_link);
                }
            }
            Some(Target::Notice) => {
                if let Some(notice) = &self.notice {
                    open_link(&notice.link);
                }
            }
            Some(Target::SignIn) => self.worker.send(Command::SignIn),
            None => {}
        }
        Response::NONE
    }

    fn on_hover(&mut self, point: Option<Point>) -> Response {
        if self.targets.hover(point) { Response::REDRAW } else { Response::NONE }
    }

    fn on_message(&mut self, payload: Box<dyn Any + Send>) -> Response {
        match payload.downcast::<Update<Inbox>>() {
            Ok(update) => match *update {
                Update::Data { data, signed_in } => self.update(data, signed_in),
                Update::Problem(problem) => self.problem(problem),
            },
            Err(_) => Response::NONE,
        }
    }

    fn on_option(&mut self, option: usize, value: bool) -> Response {
        if option == NOTIFY {
            self.notify = value;
        }
        Response::NONE
    }
}

fn count_text(unread: u32) -> String {
    if unread > 99 { "99+".into() } else { unread.to_string() }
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

/// Index in `inbox.latest` of the most recent new message, and the number of
/// other new messages. New: unread, not displayed before, received after the
/// newest message seen.
fn detect(seen: &Seen, inbox: &Inbox) -> Option<(usize, u32)> {
    let new: Vec<usize> = inbox
        .latest
        .iter()
        .enumerate()
        .filter(|(_, m)| key(&m.received) >= seen.newest && !seen.ids.contains(&m.id))
        .map(|(index, _)| index)
        .collect();
    let first = *new.first()?;
    let count = (new.len() as u32).max(inbox.unread.saturating_sub(seen.unread));
    Some((first, count - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(day: u16, hour: u16, minute: u16) -> SYSTEMTIME {
        SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: day, wHour: hour, wMinute: minute, ..Default::default() }
    }

    fn message(id: &str, received: SYSTEMTIME) -> Message {
        Message { id: id.into(), sender: String::new(), subject: String::new(), received, web_link: String::new() }
    }

    fn seen(inbox: &Inbox) -> Seen {
        Seen {
            newest: inbox.latest.iter().map(|m| key(&m.received)).max().unwrap_or(0),
            ids: inbox.latest.iter().map(|m| m.id.clone()).collect(),
            unread: inbox.unread,
        }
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
        let before = Inbox { unread: 2, latest: vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0))] };
        let seen = seen(&before);
        assert!(detect(&seen, &before).is_none());

        // Two new messages (AC9): the most recent, and 1 more.
        let after = Inbox {
            unread: 4,
            latest: vec![
                message("d", time(4, 11, 30)),
                message("c", time(4, 11, 0)),
                message("b", time(4, 10, 0)),
                message("a", time(4, 9, 0)),
            ],
        };
        assert_eq!(detect(&seen, &after), Some((0, 1)));

        // A message read elsewhere is not new mail.
        let read = Inbox { unread: 1, latest: vec![message("a", time(4, 9, 0))] };
        assert!(detect(&seen, &read).is_none());

        // An old message marked unread again is not new mail.
        let older = Inbox {
            unread: 3,
            latest: vec![message("b", time(4, 10, 0)), message("a", time(4, 9, 0)), message("z", time(3, 8, 0))],
        };
        assert!(detect(&seen, &older).is_none());
    }
}
