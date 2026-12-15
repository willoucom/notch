//! Outlook 365 component (spec OTK): the mailbox display of spec MBX, fed
//! with the Inbox of the Microsoft 365 work account.
//!
//! The UI thread only draws and reacts; the worker thread signs in, requests
//! Graph and posts updates.

mod inbox;

use std::any::Any;
use std::time::Duration;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

use super::mailbox::{self, Click, Labels, Mail, Mailbox};
use super::{Component, Descriptor, Extras, Frame, Host, OptionDescriptor, Point, Response, SystemEvent};
use crate::microsoft365::open_link;
use crate::microsoft365::worker::{Command, Job, Problem, Update, Worker};
use inbox::Inbox;

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "outlook365",
    name: "Outlook 365",
    // Enabling it signs in: only on the user's request.
    enabled_by_default: false,
    options: &[OptionDescriptor { id: "notify", name: "Notify on new mail", default: true }],
    accounts: false,
    extras: Extras::NONE,
    create: Outlook365::create,
};
/// Index of the "notify" option.
const NOTIFY: usize = 0;

const JOB: Job<Inbox> = Job {
    name: "Outlook 365",
    scope: "https://graph.microsoft.com/Mail.Read",
    period: Duration::from_secs(60),
    fetch: inbox::fetch,
};

const LABELS: Labels = Labels {
    // Windows "Mail" glyph.
    glyph: 0xE715,
    empty: "No unread mail",
    sign_in: "Sign in to see your mail",
    admin_approval: "Your organization requires an administrator to approve Notch",
    open: open_link,
};

struct Outlook365 {
    worker: Worker,
    mailbox: Mailbox,
}

impl Outlook365 {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let notify = host.options.get(NOTIFY).copied().unwrap_or(true);
        let mailbox = Mailbox::new(LABELS, host.scale, notify)?;
        let poster = host.poster;
        let worker = Worker::start(move |update: Update<Inbox>| poster.post(Box::new(update)), host.hwnd(), host.by_user, JOB)
            .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self { worker, mailbox }))
    }
}

impl Component for Outlook365 {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        self.mailbox.draw(target, frame);
    }

    fn release_device_resources(&mut self) {
        self.mailbox.release_device_resources();
    }

    fn row_width(&self) -> f32 {
        self.mailbox.row_width()
    }

    fn body_height(&self) -> f32 {
        self.mailbox.body_height()
    }

    fn on_event(&mut self, event: SystemEvent) -> Response {
        match event {
            SystemEvent::Resumed => {
                self.worker.send(Command::CheckNow);
                Response::NONE
            }
            SystemEvent::ScaleChanged(scale) => self.mailbox.rescale(scale),
            SystemEvent::TimeChanged => Response::NONE,
        }
    }

    fn on_click(&mut self, point: Point) -> Response {
        match self.mailbox.on_click(point) {
            Click::Open(link) => open_link(&link),
            Click::SignIn(_) => self.worker.send(Command::SignIn),
            Click::None => {}
        }
        Response::NONE
    }

    fn on_hover(&mut self, point: Option<Point>) -> Response {
        self.mailbox.on_hover(point)
    }

    fn on_message(&mut self, payload: Box<dyn Any + Send>) -> Response {
        match payload.downcast::<Update<Inbox>>() {
            Ok(update) => match *update {
                Update::Data { data, signed_in } => {
                    let latest = data
                        .latest
                        .into_iter()
                        .map(|m| Mail { id: m.id, sender: m.sender, subject: m.subject, received: m.received, link: m.web_link })
                        .collect();
                    self.mailbox.update(data.unread, latest, signed_in)
                }
                Update::Problem(problem) => self.mailbox.problem(match problem {
                    Problem::NeedsSignIn => mailbox::Problem::NeedsSignIn,
                    Problem::AdminApproval => mailbox::Problem::AdminApproval,
                    Problem::Unavailable => mailbox::Problem::Unavailable,
                }),
            },
            Err(_) => Response::NONE,
        }
    }

    fn on_option(&mut self, option: usize, value: bool) -> Response {
        if option == NOTIFY {
            self.mailbox.set_notify(value);
        }
        Response::NONE
    }
}
