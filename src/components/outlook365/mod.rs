//! Outlook 365 component (spec 004): unread counter in the row, latest unread
//! messages in the body, island notification on new mail.
//!
//! The UI thread only draws and reacts; the worker thread signs in, requests
//! Graph and posts `Update`s.

mod auth;
mod graph;
mod worker;

use std::any::Any;
use std::time::Duration;

use windows::Win32::Foundation::{E_FAIL, SYSTEMTIME};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, Result, w};
use windows_numerics::Vector2;

use super::{Component, Descriptor, Frame, Host, OptionDescriptor, Point, Response, SystemEvent};
use graph::{Inbox, Message};
use worker::{Command, Problem, Update, Worker};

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

const PEEK: Duration = Duration::from_secs(5);
/// Windows "Mail" glyph.
const GLYPH: u16 = 0xE715;

// Sizes in DIPs.
const GLYPH_WIDTH: f32 = 16.0;
const COUNT_GAP: f32 = 4.0;
const ROW_HEIGHT: f32 = 40.0;
const CARD_HEIGHT: f32 = 44.0;
const LINE_HEIGHT: f32 = 18.0;
const ASIDE_GAP: f32 = 8.0;
const HIGHLIGHT_OUTSET: f32 = 8.0;
const HIGHLIGHT_RADIUS: f32 = 8.0;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    /// No answer yet.
    Waiting,
    Ready,
    NeedsSignIn,
    AdminApproval,
}

/// Clickable areas of the last frame.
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

/// Two lines: `primary` with `aside` right-aligned, then `secondary`.
struct Lines {
    primary: IDWriteTextLayout,
    aside: IDWriteTextLayout,
    secondary: IDWriteTextLayout,
}

struct Formats {
    glyph: IDWriteTextFormat,
    count: IDWriteTextFormat,
    primary: IDWriteTextFormat,
    secondary: IDWriteTextFormat,
    aside: IDWriteTextFormat,
    info: IDWriteTextFormat,
}

#[derive(Clone)]
struct Brushes {
    white: ID2D1SolidColorBrush,
    secondary: ID2D1SolidColorBrush,
    highlight: ID2D1SolidColorBrush,
}

struct Outlook365 {
    worker: Worker,
    /// Isolated: its caches are freed with the component.
    factory: IDWriteFactory,
    icon_family: &'static str,
    scale: f32,
    formats: Formats,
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
    rows: Vec<Lines>,
    card: Option<Lines>,
    layout_width: f32,
    targets: Vec<(D2D_RECT_F, Target)>,
    hovered: Option<usize>,
}

impl Outlook365 {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)? };
        let icon_family = icon_family(&factory);
        let formats = Formats::new(&factory, icon_family, host.scale)?;
        let worker = Worker::start(host.poster, host.hwnd(), host.by_user).map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self {
            worker,
            factory,
            icon_family,
            scale: host.scale,
            formats,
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
            targets: Vec::new(),
            hovered: None,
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
        self.times = inbox.latest.iter().map(|m| received_text(&local_time(&m.received), &today)).collect();
        self.messages = inbox.latest;
        self.unread = inbox.unread;
        self.status = Status::Ready;
        self.stale = false;
        self.rows.clear();
        self.hovered = None;
        self.count_width = self.measure(&count_text(self.unread), &self.formats.count);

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
                self.hovered = None;
                Response::RELAYOUT
            }
        }
    }

    /// Text width in DIPs.
    fn measure(&self, text: &str, format: &IDWriteTextFormat) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let width = unsafe {
            self.factory.CreateTextLayout(&wide, format, 10_000.0, 1_000.0).and_then(|layout| {
                let mut metrics = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut metrics)?;
                Ok(metrics.widthIncludingTrailingWhitespace)
            })
        };
        width.unwrap_or(0.0) / self.scale
    }

    fn lines(&self, primary: &str, aside: &str, secondary: &str, width: f32) -> Result<Lines> {
        let height = LINE_HEIGHT * self.scale;
        let layout = |text: &str, format: &IDWriteTextFormat, max: f32| {
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe { self.factory.CreateTextLayout(&wide, format, max.max(0.0), height) }
        };
        let aside = layout(aside, &self.formats.aside, width)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe { aside.GetMetrics(&mut metrics)? };
        let gap = if metrics.width > 0.0 { ASIDE_GAP * self.scale } else { 0.0 };
        Ok(Lines {
            primary: layout(primary, &self.formats.primary, width - metrics.width - gap)?,
            aside,
            secondary: layout(secondary, &self.formats.secondary, width)?,
        })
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
                .filter_map(|(message, time)| self.lines(&message.sender, time, &message.subject, width).ok())
                .collect();
        }
        if self.card.is_none() {
            if let Some(notice) = &self.notice {
                let more = if notice.more > 0 { format!("and {} more", notice.more) } else { String::new() };
                self.card = self.lines(&notice.sender, &more, &notice.subject, width).ok();
            }
        }
    }

    fn draw_indicator(&self, target: &ID2D1RenderTarget, frame: &Frame, brushes: &Brushes) {
        let Some(with_count) = self.indicator() else { return };
        let s = frame.scale;
        let glyph = D2D_RECT_F { right: frame.slot.left + GLYPH_WIDTH * s, ..frame.slot };
        let dim = self.stale || self.status != Status::Ready;
        unsafe {
            brushes.white.SetOpacity(if dim { 0.5 } else { 1.0 });
            draw_text(target, &[GLYPH], &self.formats.glyph, &glyph, &brushes.white);
            brushes.white.SetOpacity(1.0);
            if with_count {
                let wide: Vec<u16> = count_text(self.unread).encode_utf16().collect();
                let area = D2D_RECT_F { left: glyph.right + COUNT_GAP * s, ..frame.slot };
                draw_text(target, &wide, &self.formats.count, &area, &brushes.white);
            }
        }
    }

    /// Adds a clickable area; draws its highlight when hovered.
    fn target(&mut self, target: &ID2D1RenderTarget, rect: D2D_RECT_F, kind: Target, brushes: &Brushes) {
        if self.hovered == Some(self.targets.len()) {
            let outset = HIGHLIGHT_OUTSET * self.scale;
            let radius = HIGHLIGHT_RADIUS * self.scale;
            let area = D2D_RECT_F { left: rect.left - outset, right: rect.right + outset, ..rect };
            let shape = D2D1_ROUNDED_RECT { rect: area, radiusX: radius, radiusY: radius };
            unsafe { target.FillRoundedRectangle(&shape, &brushes.highlight) };
        }
        self.targets.push((rect, kind));
    }

    fn draw_body(&mut self, target: &ID2D1RenderTarget, frame: &Frame, brushes: &Brushes) {
        let s = frame.scale;
        let body = frame.body;
        let row = |index: usize, height: f32| D2D_RECT_F {
            top: body.top + index as f32 * height * s,
            bottom: body.top + (index + 1) as f32 * height * s,
            ..body
        };
        self.prepare(body.right - body.left);

        if frame.peeking {
            let rect = row(0, CARD_HEIGHT);
            self.target(target, rect, Target::Notice, brushes);
            if let Some(card) = &self.card {
                draw_lines(target, card, rect.left, rect.top + 3.0 * s, s, brushes);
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
        if let Some((text, sign_in)) = info {
            let rect = row(0, ROW_HEIGHT);
            if sign_in {
                self.target(target, rect, Target::SignIn, brushes);
            }
            let wide: Vec<u16> = text.encode_utf16().collect();
            let brush = if sign_in { &brushes.white } else { &brushes.secondary };
            unsafe { draw_text(target, &wide, &self.formats.info, &rect, brush) };
            return;
        }
        for index in 0..self.rows.len() {
            let rect = row(index, ROW_HEIGHT);
            self.target(target, rect, Target::Open(index), brushes);
            draw_lines(target, &self.rows[index], rect.left, rect.top + 2.0 * s, s, brushes);
        }
    }
}

impl Component for Outlook365 {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = self.brushes.clone() else { return };
        self.draw_indicator(target, frame, &brushes);
        self.targets.clear();
        if frame.body.bottom > frame.body.top {
            // The list fades in as the island expands.
            let opacity = frame.progress;
            unsafe {
                brushes.white.SetOpacity(opacity);
                brushes.secondary.SetOpacity(opacity);
                brushes.highlight.SetOpacity(opacity);
            }
            self.draw_body(target, frame, &brushes);
            unsafe {
                brushes.white.SetOpacity(1.0);
                brushes.secondary.SetOpacity(1.0);
                brushes.highlight.SetOpacity(1.0);
            }
        }
    }

    fn row_width(&self) -> f32 {
        match self.indicator() {
            None => 0.0,
            Some(false) => GLYPH_WIDTH,
            Some(true) => GLYPH_WIDTH + COUNT_GAP + self.count_width,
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
                self.scale = scale;
                if let Ok(formats) = Formats::new(&self.factory, self.icon_family, scale) {
                    self.formats = formats;
                }
                self.layout_width = 0.0;
                self.count_width = self.measure(&count_text(self.unread), &self.formats.count);
                Response::RELAYOUT
            }
            SystemEvent::TimeChanged => Response::NONE,
        }
    }

    fn on_click(&mut self, point: Point) -> Response {
        let Some(&(_, target)) = self.targets.iter().find(|(rect, _)| point.within(rect)) else {
            return Response::NONE;
        };
        match target {
            Target::Open(index) => {
                if let Some(message) = self.messages.get(index) {
                    open_link(&message.web_link);
                }
            }
            Target::Notice => {
                if let Some(notice) = &self.notice {
                    open_link(&notice.link);
                }
            }
            Target::SignIn => self.worker.send(Command::SignIn),
        }
        Response::NONE
    }

    fn on_hover(&mut self, point: Option<Point>) -> Response {
        let hovered = point.and_then(|point| self.targets.iter().position(|(rect, _)| point.within(rect)));
        if hovered == self.hovered {
            return Response::NONE;
        }
        self.hovered = hovered;
        Response::REDRAW
    }

    fn on_message(&mut self, payload: Box<dyn Any + Send>) -> Response {
        match payload.downcast::<Update>() {
            Ok(update) => match *update {
                Update::Inbox { inbox, signed_in } => self.update(inbox, signed_in),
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

impl Formats {
    fn new(factory: &IDWriteFactory, icon_family: &str, scale: f32) -> Result<Self> {
        let text = "Segoe UI Variable Text";
        let format = |family: &str, weight, size: f32, alignment, wrap: bool| -> Result<IDWriteTextFormat> {
            unsafe {
                // The render target works in physical pixels: scale the size by hand.
                let format = factory.CreateTextFormat(
                    &HSTRING::from(family),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size * scale,
                    w!("en-us"),
                )?;
                format.SetTextAlignment(alignment)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                if !wrap {
                    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                    let sign = factory.CreateEllipsisTrimmingSign(&format)?;
                    let trimming = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    format.SetTrimming(&trimming, &sign)?;
                }
                Ok(format)
            }
        };
        let (regular, semibold) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD);
        let (leading, center, trailing) =
            (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_TRAILING);
        Ok(Self {
            glyph: format(icon_family, regular, 14.0, center, false)?,
            count: format(text, semibold, 13.0, leading, false)?,
            primary: format(text, semibold, 13.0, leading, false)?,
            secondary: format(text, regular, 12.5, leading, false)?,
            aside: format(text, regular, 12.0, trailing, false)?,
            info: format(text, regular, 13.0, center, true)?,
        })
    }
}

impl Brushes {
    fn new(target: &ID2D1RenderTarget) -> Result<Self> {
        let color = |a: f32| D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a };
        unsafe {
            Ok(Self {
                white: target.CreateSolidColorBrush(&color(1.0), None)?,
                secondary: target.CreateSolidColorBrush(&color(0.65), None)?,
                highlight: target.CreateSolidColorBrush(&color(0.10), None)?,
            })
        }
    }
}

unsafe fn draw_text(
    target: &ID2D1RenderTarget,
    text: &[u16],
    format: &IDWriteTextFormat,
    rect: &D2D_RECT_F,
    brush: &ID2D1SolidColorBrush,
) {
    unsafe {
        target.DrawText(text, format, rect, brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
    }
}

fn draw_lines(target: &ID2D1RenderTarget, lines: &Lines, left: f32, top: f32, scale: f32, brushes: &Brushes) {
    let first = Vector2 { X: left, Y: top };
    let second = Vector2 { X: left, Y: top + LINE_HEIGHT * scale };
    unsafe {
        target.DrawTextLayout(first, &lines.primary, &brushes.white, D2D1_DRAW_TEXT_OPTIONS_NONE);
        target.DrawTextLayout(first, &lines.aside, &brushes.secondary, D2D1_DRAW_TEXT_OPTIONS_NONE);
        target.DrawTextLayout(second, &lines.secondary, &brushes.secondary, D2D1_DRAW_TEXT_OPTIONS_NONE);
    }
}

/// "Segoe Fluent Icons" (Windows 11), else "Segoe MDL2 Assets" (Windows 10).
fn icon_family(factory: &IDWriteFactory) -> &'static str {
    let mut collection = None;
    let mut index = 0;
    let mut exists = windows::core::BOOL(0);
    let found = unsafe {
        factory.GetSystemFontCollection(&mut collection, false).is_ok()
            && collection
                .is_some_and(|c| c.FindFamilyName(w!("Segoe Fluent Icons"), &mut index, &mut exists).is_ok())
            && exists.as_bool()
    };
    if found { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" }
}

/// Opens a message in the default browser, only on an Outlook on the web link.
///
/// `ShellExecuteW` dispatches window messages while it runs: called on the UI
/// thread, the island's own messages (mouse leave) would arrive while the
/// click is being handled and be lost. It runs on a short-lived thread instead.
fn open_link(link: &str) {
    if !is_outlook_link(link) {
        return;
    }
    // The click gave Notch the right to bring a window to the front: pass it on.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let link = HSTRING::from(link);
    let _ = std::thread::Builder::new().name("open-link".into()).spawn(move || unsafe {
        ShellExecuteW(None, w!("open"), &link, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    });
}

fn is_outlook_link(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().to_ascii_lowercase();
    host == "outlook.office.com" || host == "outlook.office365.com"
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

fn local_time(utc: &SYSTEMTIME) -> SYSTEMTIME {
    let mut local = SYSTEMTIME::default();
    match unsafe { SystemTimeToTzSpecificLocalTime(None, utc, &mut local) } {
        Ok(()) => local,
        Err(_) => *utc,
    }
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
    fn only_outlook_web_links_open() {
        assert!(is_outlook_link("https://outlook.office365.com/owa/?ItemID=abc"));
        assert!(is_outlook_link("https://Outlook.Office.com/mail/id"));
        assert!(!is_outlook_link("http://outlook.office.com/mail"));
        assert!(!is_outlook_link("https://outlook.office.com.example.com/x"));
        assert!(!is_outlook_link("https://outlook.office.com@example.com/x"));
        assert!(!is_outlook_link("file:///C:/Windows/notepad.exe"));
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
