//! Google Calendar component (spec GCL): the calendar display of spec CAL,
//! fed with the primary calendar of every signed-in Google account.
//!
//! The UI thread only draws and reacts; the component's own `google` worker
//! thread signs in, requests the Google Calendar API every 5 minutes and
//! posts updates (design D3).

mod events;

use std::any::Any;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

use super::calendar::{self, Calendar, Click, Labels};
use super::{Component, Descriptor, Extras, Frame, Host, Point, Response, Side, SystemEvent, Urgency};
use crate::google::store;
use crate::google::worker::{Command, Problem, Update, Worker};
use crate::google::{GOOGLE_CALENDAR, event_link, open_link};
use events::Event;

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "google_calendar",
    name: "Google Calendar",
    // Enabling it signs in: only on the user's request.
    enabled_by_default: false,
    options: &[],
    accounts: true,
    extras: Extras::NONE,
    create: GoogleCalendar::create,
};

const LABELS: Labels = Labels {
    // Windows "CalendarSolid" glyph (design D5).
    glyph: 0xEA89,
    sign_in: "Sign in to see your Google Calendar",
    admin_approval: "Your organization requires an administrator to approve Notch",
};

struct GoogleCalendar {
    worker: Worker,
    calendar: Calendar,
    /// Signed-in accounts, for the settings panel.
    accounts: Vec<String>,
}

impl GoogleCalendar {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let calendar = Calendar::new(LABELS, host.hwnd(), host.timer_id, host.scale)?;
        let poster = host.poster;
        let worker = Worker::start(
            move |update: Update<Vec<Event>>| poster.post(Box::new(update)),
            host.by_user,
            &GOOGLE_CALENDAR,
            events::fetch,
        )
        .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self { worker, calendar, accounts: Vec::new() }))
    }
}

/// One account's check, for the calendar display.
fn check(address: &str, result: std::result::Result<Vec<Event>, Problem>) -> calendar::Check {
    match result {
        Ok(events) => Ok(events
            .into_iter()
            .map(|event| calendar::Event {
                link: event_link(address, &event.html_link).unwrap_or_default(),
                subject: event.subject,
                location: event.location,
                start: event.start,
                end: event.end,
            })
            .collect()),
        Err(Problem::NeedsSignIn) => Err(calendar::Problem::NeedsSignIn),
        Err(Problem::AdminApproval) => Err(calendar::Problem::AdminApproval),
        Err(Problem::Unavailable) => Err(calendar::Problem::Unavailable),
    }
}

impl Component for GoogleCalendar {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        self.calendar.draw(target, frame);
    }

    fn release_device_resources(&mut self) {
        self.calendar.release_device_resources();
    }

    fn row_width(&self) -> f32 {
        self.calendar.row_width()
    }

    fn row_side(&self) -> Side {
        Side::Left
    }

    fn urgency(&self) -> Option<Urgency> {
        self.calendar.urgency()
    }

    fn body_height(&self) -> f32 {
        self.calendar.body_height()
    }

    fn on_timer(&mut self) -> Response {
        self.calendar.refresh()
    }

    fn on_event(&mut self, event: SystemEvent) -> Response {
        if let SystemEvent::Resumed = event {
            self.worker.send(Command::CheckNow);
        }
        self.calendar.on_event(event)
    }

    fn on_click(&mut self, point: Point) -> Response {
        match self.calendar.on_click(point) {
            Click::Open(link) => open_link(&link),
            Click::SignIn(address) if address.is_empty() => self.worker.send(Command::AddAccount),
            Click::SignIn(address) => self.worker.send(Command::SignIn(address)),
            Click::None => {}
        }
        Response::NONE
    }

    fn on_hover(&mut self, point: Option<Point>) -> Response {
        self.calendar.on_hover(point)
    }

    fn on_message(&mut self, payload: Box<dyn Any + Send>) -> Response {
        match payload.downcast::<Update<Vec<Event>>>().map(|update| *update) {
            Ok(Update::Accounts(accounts)) => {
                // A removed account leaves the island at once (CMP AC19); with
                // none left, the round that follows needs no network.
                let response = if accounts.is_empty() { Response::NONE } else { self.calendar.retain(&accounts) };
                self.accounts = accounts;
                Response { accounts: true, ..response }
            }
            Ok(Update::Round { accounts, .. }) => {
                let round = accounts.into_iter().map(|(address, result)| (address.clone(), check(&address, result))).collect();
                self.calendar.update_all(round)
            }
            Err(_) => Response::NONE,
        }
    }

    /// Disabling deletes every kept sign-in of Google Calendar, not Gmail's;
    /// quitting keeps them (spec "Disabled").
    fn on_disable(&mut self) {
        // Deleted here, not after the worker's check in progress, so that
        // enabling it again at once finds none (GCL AC16).
        store::delete_all(GOOGLE_CALENDAR.prefix);
        self.worker.send(Command::Forget);
    }

    fn accounts(&self) -> Vec<String> {
        self.accounts.clone()
    }

    fn add_account(&mut self) -> Response {
        self.worker.send(Command::AddAccount);
        Response::NONE
    }

    fn remove_account(&mut self, address: &str) -> Response {
        self.worker.send(Command::Remove(address.to_string()));
        Response::NONE
    }
}
