//! Gmail component (spec GML): the mailbox display of spec MBX, fed with the
//! Inbox of every signed-in Google account.
//!
//! The UI thread only draws and reacts; the `google` worker thread signs in,
//! requests the Gmail API and posts updates.

mod inbox;

use std::any::Any;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

use super::mailbox::{self, Click, Labels, Mail, Mailbox};
use super::{Component, Descriptor, Extras, Frame, Host, OptionDescriptor, Point, Response, SystemEvent};
use crate::google::store;
use crate::google::worker::{Command, Problem, Update, Worker};
use crate::google::{GMAIL, message_link, open_link};
use inbox::Inbox;

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "gmail",
    name: "Gmail",
    // Enabling it signs in: only on the user's request.
    enabled_by_default: false,
    options: &[OptionDescriptor { id: "notify", name: "Notify on new mail", default: true }],
    accounts: true,
    extras: Extras::NONE,
    create: Gmail::create,
};
/// Index of the "notify" option.
const NOTIFY: usize = 0;

const LABELS: Labels = Labels {
    // Windows "MailFill" glyph (design D4).
    glyph: 0xE8A8,
    empty: "No unread Gmail",
    sign_in: "Sign in to see your Gmail",
    admin_approval: "Your organization requires an administrator to approve Notch",
    open: open_link,
};

struct Gmail {
    worker: Worker,
    mailbox: Mailbox,
    /// Signed-in accounts, for the settings panel.
    accounts: Vec<String>,
}

impl Gmail {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let notify = host.options.get(NOTIFY).copied().unwrap_or(true);
        let mailbox = Mailbox::new(LABELS, host.scale, notify)?;
        let poster = host.poster;
        let worker =
            Worker::start(move |update: Update<Inbox>| poster.post(Box::new(update)), host.by_user, &GMAIL, inbox::fetch)
                .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Box::new(Self { worker, mailbox, accounts: Vec::new() }))
    }
}

/// One account's check, for the mailbox display.
fn check(address: &str, result: std::result::Result<Inbox, Problem>) -> mailbox::Check {
    match result {
        Ok(inbox) => Ok((
            inbox.unread,
            inbox
                .latest
                .into_iter()
                .map(|message| Mail {
                    link: message_link(address, &message.id),
                    id: message.id,
                    sender: message.sender,
                    subject: message.subject,
                    received: message.received,
                })
                .collect(),
        )),
        Err(Problem::NeedsSignIn) => Err(mailbox::Problem::NeedsSignIn),
        Err(Problem::AdminApproval) => Err(mailbox::Problem::AdminApproval),
        Err(Problem::Unavailable) => Err(mailbox::Problem::Unavailable),
    }
}

impl Component for Gmail {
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
            Click::SignIn(address) if address.is_empty() => self.worker.send(Command::AddAccount),
            Click::SignIn(address) => self.worker.send(Command::SignIn(address)),
            Click::None => {}
        }
        Response::NONE
    }

    fn on_hover(&mut self, point: Option<Point>) -> Response {
        self.mailbox.on_hover(point)
    }

    fn on_message(&mut self, payload: Box<dyn Any + Send>) -> Response {
        match payload.downcast::<Update<Inbox>>().map(|update| *update) {
            Ok(Update::Accounts(accounts)) => {
                // A removed account leaves the island at once (CMP AC19); with
                // none left, the round that follows needs no network.
                let response = if accounts.is_empty() { Response::NONE } else { self.mailbox.retain(&accounts) };
                self.accounts = accounts;
                Response { accounts: true, ..response }
            }
            Ok(Update::Round { accounts, signed_in }) => {
                let round = accounts.into_iter().map(|(address, result)| (address.clone(), check(&address, result))).collect();
                self.mailbox.update_all(round, signed_in.as_deref())
            }
            Err(_) => Response::NONE,
        }
    }

    fn on_option(&mut self, option: usize, value: bool) -> Response {
        if option == NOTIFY {
            self.mailbox.set_notify(value);
        }
        Response::NONE
    }

    /// Disabling deletes every kept sign-in; quitting keeps them (spec "Disabled").
    fn on_disable(&mut self) {
        // Deleted here, not after the worker's check in progress, so that
        // enabling it again at once finds none (GML AC16).
        store::delete_all(GMAIL.prefix);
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
