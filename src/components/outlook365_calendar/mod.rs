//! Outlook 365 calendar component (spec OTC): the 3 next events in the body,
//! the next event on the left of the row when it is about to start or in
//! progress.
//!
//! The UI thread only draws and reacts; the worker thread signs in, requests
//! Graph every 5 minutes and posts updates. Between checks, a one-shot timer
//! fires when the indicator or the list changes (design D3).

mod events;

use std::any::Any;
use std::time::Duration;

use windows::Win32::Foundation::{E_FAIL, HWND, SYSTEMTIME};
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetCoalescableTimer};
use windows::core::Result;

use super::list::{self, Brushes, Lines, ROW_HEIGHT, Targets, Text};
use super::{Component, Descriptor, Frame, Host, Point, Response, Side, SystemEvent};
use crate::microsoft365::open_link;
use crate::microsoft365::time::{self, MINUTE};
use crate::microsoft365::worker::{Command, Job, Problem, Update, Worker};
use events::Event;

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "outlook365_calendar",
    name: "Outlook 365 calendar",
    // Enabling it signs in: only on the user's request.
    enabled_by_default: false,
    options: &[],
    accounts: false,
    create: Outlook365Calendar::create,
};

const JOB: Job<Vec<Event>> = Job {
    scope: "https://graph.microsoft.com/Calendars.Read",
    period: Duration::from_secs(5 * 60),
    fetch: events::fetch,
};
/// Windows "Calendar" glyph.
const GLYPH: u16 = 0xE787;
/// Events listed in the expanded island.
const SHOWN: usize = 3;
/// An event starting within this delay shows in the collapsed island.
const SOON: u64 = 15 * MINUTE;
/// Lets Windows group the wake-up with other timers.
const TOLERANCE_MS: u32 = 1000;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    /// No answer yet.
    Waiting,
    Ready,
    NeedsSignIn,
    AdminApproval,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Indicator {
    /// Minutes before the start, rounded up.
    Soon(u64),
    Now,
}

#[derive(Clone, Copy)]
enum Target {
    Open(usize),
    SignIn,
}

struct Outlook365Calendar {
    hwnd: HWND,
    timer_id: usize,
    worker: Worker,
    text: Text,
    brushes: Option<Brushes>,
    status: Status,
    /// The last check failed (network or service): events are the last known.
    stale: bool,
    /// Sorted by start, at most `events::KEPT`.
    events: Vec<Event>,
    indicator: Option<Indicator>,
    /// Width of the indicator label, in DIPs.
    label_width: f32,
    /// Listed events: index in `events`, in progress.
    shown: Vec<(usize, bool)>,
    /// Text layouts of `shown`, with their index in `events`, built for `layout_width`.
    rows: Vec<(usize, Lines)>,
    layout_width: f32,
    targets: Targets<Target>,
}

impl Outlook365Calendar {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let text = Text::new(host.scale)?;
        let poster = host.poster;
        let worker =
            Worker::start(move |update: Update<Vec<Event>>| poster.post(Box::new(update)), host.hwnd(), host.by_user, JOB)
                .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self {
            hwnd: host.hwnd(),
            timer_id: host.timer_id,
            worker,
            text,
            brushes: None,
            status: Status::Waiting,
            stale: false,
            events: Vec::new(),
            indicator: None,
            label_width: 0.0,
            shown: Vec::new(),
            rows: Vec::new(),
            layout_width: 0.0,
            targets: Targets::new(),
        }))
    }

    /// Recomputes what the clock changes (indicator, listed events) and arms
    /// the timer for the next change.
    fn refresh(&mut self) -> Response {
        let now = time::now();
        let mut response = Response::NONE;

        let shown = upcoming(&self.events, now);
        if shown != self.shown {
            self.shown = shown;
            self.rows.clear();
            self.targets.reset_hover();
            response = Response::RELAYOUT;
        }

        let indicator = if self.status == Status::Ready && !self.stale { indicator(&self.events, now) } else { None };
        if indicator != self.indicator {
            self.indicator = indicator;
            self.label_width = indicator.map_or(0.0, |indicator| self.text.label_width(&label(indicator)));
            response = Response::RELAYOUT;
        }

        self.schedule(now);
        response
    }

    fn schedule(&self, now: u64) {
        let next = if self.status == Status::Ready { next_change(&self.events, now) } else { None };
        unsafe {
            match next {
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

    fn update(&mut self, events: Vec<Event>) -> Response {
        self.events = events;
        self.status = Status::Ready;
        self.stale = false;
        // The data changed even when the listed indexes did not.
        self.shown.clear();
        self.rows.clear();
        self.refresh().merge(Response::RELAYOUT)
    }

    fn problem(&mut self, problem: Problem) -> Response {
        match problem {
            Problem::Unavailable if self.status == Status::Ready => {
                self.stale = true;
                self.refresh()
            }
            Problem::Unavailable => Response::NONE,
            Problem::NeedsSignIn | Problem::AdminApproval => {
                self.status = if problem == Problem::NeedsSignIn { Status::NeedsSignIn } else { Status::AdminApproval };
                self.stale = false;
                self.events.clear();
                self.refresh().merge(Response::RELAYOUT)
            }
        }
    }

    /// Rebuilds the text layouts when the body width changed.
    fn prepare(&mut self, width: f32) {
        if width != self.layout_width {
            self.layout_width = width;
            self.rows.clear();
        }
        if self.rows.is_empty() && !self.shown.is_empty() {
            let today = unsafe { GetLocalTime() };
            self.rows = self
                .shown
                .iter()
                .filter_map(|&(index, in_progress)| {
                    let event = &self.events[index];
                    let start = time::local(&time::system(event.start));
                    let end = time::local(&time::system(event.end));
                    let when = time_text(&start, &end, &today, in_progress);
                    self.text.lines(&event.subject, None, &when, &event.location, width).ok().map(|lines| (index, lines))
                })
                .collect();
        }
    }

    fn draw_body(&mut self, target: &ID2D1RenderTarget, frame: &Frame, brushes: &Brushes) {
        let s = frame.scale;
        let body = frame.body;
        self.prepare(body.right - body.left);
        if self.status == Status::Waiting {
            return;
        }
        if let Some((message, sign_in)) = info(self.status, self.shown.is_empty()) {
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

impl Component for Outlook365Calendar {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = self.brushes.clone() else { return };
        if let Some(indicator) = self.indicator {
            self.text.draw_indicator(target, &frame.slot, GLYPH, Some(&label(indicator)), false, &brushes);
        }
        self.targets.clear();
        if frame.expanded && frame.body.bottom > frame.body.top {
            self.draw_body(target, frame, &brushes);
        }
    }

    fn row_width(&self) -> f32 {
        match self.indicator {
            Some(_) => list::indicator_width(Some(self.label_width)),
            None => 0.0,
        }
    }

    fn row_side(&self) -> Side {
        Side::Left
    }

    fn body_height(&self) -> f32 {
        match self.status {
            Status::Waiting => 0.0,
            Status::NeedsSignIn | Status::AdminApproval => ROW_HEIGHT,
            Status::Ready => ROW_HEIGHT * self.shown.len().max(1) as f32,
        }
    }

    fn on_timer(&mut self) -> Response {
        self.refresh()
    }

    fn on_event(&mut self, event: SystemEvent) -> Response {
        match event {
            SystemEvent::Resumed => {
                self.worker.send(Command::CheckNow);
                self.refresh()
            }
            SystemEvent::TimeChanged => {
                // Local times and "today" may have changed.
                self.rows.clear();
                self.refresh().merge(Response::REDRAW)
            }
            SystemEvent::ScaleChanged(scale) => {
                self.text.rescale(scale);
                self.layout_width = 0.0;
                self.label_width = self.indicator.map_or(0.0, |indicator| self.text.label_width(&label(indicator)));
                Response::RELAYOUT
            }
        }
    }

    fn on_click(&mut self, point: Point) -> Response {
        match self.targets.hit(point) {
            Some(Target::Open(index)) => {
                if let Some(event) = self.events.get(index) {
                    open_link(&event.web_link);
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
        match payload.downcast::<Update<Vec<Event>>>() {
            Ok(update) => match *update {
                Update::Data { data, .. } => self.update(data),
                Update::Problem(problem) => self.problem(problem),
            },
            Err(_) => Response::NONE,
        }
    }
}

impl Drop for Outlook365Calendar {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), self.timer_id);
        }
    }
}

/// Listed events: index in `events`, in progress.
fn upcoming(events: &[Event], now: u64) -> Vec<(usize, bool)> {
    events
        .iter()
        .enumerate()
        .filter(|(_, event)| event.end > now)
        .take(SHOWN)
        .map(|(index, event)| (index, event.start <= now))
        .collect()
}

/// The text shown in place of the list, and whether a click on it signs in.
fn info(status: Status, nothing_listed: bool) -> Option<(&'static str, bool)> {
    match status {
        Status::Waiting => None,
        Status::NeedsSignIn => Some(("Sign in to see your calendar", true)),
        Status::AdminApproval => Some(("Your organization requires an administrator to approve Notch", true)),
        Status::Ready if nothing_listed => Some(("No upcoming events", false)),
        Status::Ready => None,
    }
}

/// An event about to start takes precedence over one in progress.
fn indicator(events: &[Event], now: u64) -> Option<Indicator> {
    let soon = events.iter().filter(|e| e.start > now && e.start - now <= SOON).map(|e| e.start).min();
    match soon {
        Some(start) => Some(Indicator::Soon((start - now).div_ceil(MINUTE))),
        None => events.iter().any(|e| e.start <= now && now < e.end).then_some(Indicator::Now),
    }
}

/// Next instant when the indicator or the list changes: an event entering
/// the 15-minute window, each minute change before its start, a start, an end.
fn next_change(events: &[Event], now: u64) -> Option<u64> {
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

fn label(indicator: Indicator) -> String {
    match indicator {
        Indicator::Soon(minutes) => format!("{minutes} min"),
        Indicator::Now => "now".into(),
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

    const NOW: u64 = 1_000_000 * MINUTE;

    fn event(start_min: i64, end_min: i64) -> Event {
        let at = |m: i64| (NOW as i64 + m * MINUTE as i64) as u64;
        Event { subject: String::new(), location: String::new(), start: at(start_min), end: at(end_min), web_link: String::new() }
    }

    fn local(day: u16, hour: u16, minute: u16) -> SYSTEMTIME {
        SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: day, wHour: hour, wMinute: minute, ..Default::default() }
    }

    #[test]
    fn indicator_rules() {
        // OTC AC6: starts in 10 minutes.
        assert_eq!(indicator(&[event(10, 40)], NOW), Some(Indicator::Soon(10)));
        // Rounded up: 9 min 30 s left shows 10 min.
        assert_eq!(indicator(&[event(10, 40)], NOW + 30 * time::SECOND), Some(Indicator::Soon(10)));
        // OTC AC7: in progress, nothing within 15 minutes.
        assert_eq!(indicator(&[event(-5, 25), event(20, 30)], NOW), Some(Indicator::Now));
        // About to start takes precedence over in progress.
        assert_eq!(indicator(&[event(-5, 25), event(3, 30)], NOW), Some(Indicator::Soon(3)));
        // OTC AC8: nothing soon, nothing in progress.
        assert_eq!(indicator(&[event(-30, -1), event(16, 30)], NOW), None);
    }

    #[test]
    fn lists_three_next_events() {
        // OTC AC3, AC4: the ended event is left out, the one in progress comes first, 3 at most.
        let events = [event(-60, -30), event(-5, 25), event(10, 40), event(60, 90), event(120, 150), event(180, 210)];
        assert_eq!(upcoming(&events, NOW), [(1, true), (2, false), (3, false)]);
    }

    #[test]
    fn no_upcoming_events() {
        // OTC AC11.
        assert!(upcoming(&[event(-60, -30)], NOW).is_empty());
        assert_eq!(info(Status::Ready, true), Some(("No upcoming events", false)));
        assert_eq!(info(Status::Ready, false), None);
    }

    #[test]
    fn next_change_instants() {
        let at = |m: u64| NOW + m * MINUTE;
        // Event 2 hours away: entering the 15-minute window.
        assert_eq!(next_change(&[event(120, 150)], NOW), Some(at(105)));
        // 10 minutes left: the label changes to 9 min in one minute.
        assert_eq!(next_change(&[event(10, 40)], NOW), Some(at(1)));
        // 9 min 30 s left (shows 10 min): changes in 30 s.
        assert_eq!(next_change(&[event(10, 40)], NOW + 30 * time::SECOND), Some(at(1)));
        // In progress: its end.
        assert_eq!(next_change(&[event(-5, 25)], NOW), Some(at(25)));
        assert_eq!(next_change(&[event(-30, -1)], NOW), None);
    }

    #[test]
    fn row_times() {
        let today = local(4, 8, 0);
        assert_eq!(time_text(&local(4, 14, 0), &local(4, 14, 30), &today, false), "14:00–14:30");
        assert_eq!(time_text(&local(5, 9, 0), &local(5, 10, 0), &today, false), "05/12 09:00");
        assert_eq!(time_text(&local(4, 7, 30), &local(4, 9, 15), &today, true), "now–09:15");
    }
}
