//! Outlook 365 calendar component (spec OTC): the calendar display of spec
//! CAL, fed with the default calendar of the Microsoft 365 work account.
//!
//! The UI thread only draws and reacts; the worker thread signs in, requests
//! Graph every 5 minutes and posts updates.

mod events;

use std::any::Any;
use std::time::Duration;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

use super::calendar::{self, Calendar, Click, Labels};
use super::{Component, Descriptor, Extras, Frame, Host, Point, Response, Side, SystemEvent, Urgency};
use crate::microsoft365::open_link;
use crate::microsoft365::worker::{Command, Job, Problem, Update, Worker};
use events::Event;

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "outlook365_calendar",
    name: "Outlook 365 calendar",
    // Enabling it signs in: only on the user's request.
    enabled_by_default: false,
    options: &[],
    accounts: false,
    extras: Extras::NONE,
    create: Outlook365Calendar::create,
};

const JOB: Job<Vec<Event>> = Job {
    name: "Outlook 365 calendar",
    scope: "https://graph.microsoft.com/Calendars.Read",
    period: Duration::from_secs(5 * 60),
    fetch: events::fetch,
};

const LABELS: Labels = Labels {
    // Windows "Calendar" glyph.
    glyph: 0xE787,
    sign_in: "Sign in to see your calendar",
    admin_approval: "Your organization requires an administrator to approve Notch",
};

struct Outlook365Calendar {
    worker: Worker,
    calendar: Calendar,
}

impl Outlook365Calendar {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let calendar = Calendar::new(LABELS, host.hwnd(), host.timer_id, host.scale)?;
        let poster = host.poster;
        let worker =
            Worker::start(move |update: Update<Vec<Event>>| poster.post(Box::new(update)), host.hwnd(), host.by_user, JOB)
                .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self { worker, calendar }))
    }
}

impl Component for Outlook365Calendar {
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
            Click::SignIn(_) => self.worker.send(Command::SignIn),
            Click::None => {}
        }
        Response::NONE
    }

    fn on_hover(&mut self, point: Option<Point>) -> Response {
        self.calendar.on_hover(point)
    }

    fn on_message(&mut self, payload: Box<dyn Any + Send>) -> Response {
        match payload.downcast::<Update<Vec<Event>>>() {
            Ok(update) => match *update {
                Update::Data { data, .. } => self.calendar.update(
                    data.into_iter()
                        .map(|e| calendar::Event {
                            subject: e.subject,
                            location: e.location,
                            start: e.start,
                            end: e.end,
                            link: e.web_link,
                        })
                        .collect(),
                ),
                Update::Problem(problem) => self.calendar.problem(match problem {
                    Problem::NeedsSignIn => calendar::Problem::NeedsSignIn,
                    Problem::AdminApproval => calendar::Problem::AdminApproval,
                    Problem::Unavailable => calendar::Problem::Unavailable,
                }),
            },
            Err(_) => Response::NONE,
        }
    }
}
