//! The email domain described in `specs/domain/email.md`.

mod gmail;

use std::{
    cell::RefCell,
    cmp::Reverse,
    rc::Rc,
    time::{Duration, SystemTime},
};

use slint::{
    ComponentHandle, Global, Model, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak,
};

use crate::{
    DisconnectedMailbox, DisplayedEmail, EmailDisplay, IslandWindow, ItemColor, System, format,
};

pub use gmail::{Gmail, NAME as GMAIL};

/// The number of the latest emails.
const LATEST: usize = 5;

/// The time between two checks.
const CHECK_INTERVAL: Duration = Duration::from_secs(60);

/// The item colors, in the order in which the mailboxes take them.
const COLORS: [ItemColor; 5] = [
    ItemColor::Blue,
    ItemColor::Red,
    ItemColor::Green,
    ItemColor::Yellow,
    ItemColor::Violet,
];

/// What gives access to the emails of an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignIn {
    pub address: String,
    pub refresh_token: String,
}

/// The sign-in of a mailbox, as the application keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSignIn {
    pub sign_in: SignIn,
    /// The date and the time of the addition of the mailbox.
    pub added: SystemTime,
}

/// An unread message of the inbox of a mailbox.
#[derive(Clone, Debug)]
pub struct Email {
    pub subject: String,
    pub sender_name: Option<String>,
    pub sender_address: String,
    pub received: SystemTime,
    pub link: String,
}

/// What the data source provides.
pub enum Event {
    /// The user accepts on the sign-in page.
    Accepted(SignIn),
    /// The user declines on the sign-in page.
    Declined,
    /// The check of the mailbox of this sign-in succeeds.
    Checked { sign_in: SignIn, emails: Vec<Email> },
    /// During a check, this sign-in has expired or is revoked.
    Refused(SignIn),
}

pub trait DataSource {
    /// Calls `provided` with each event, in the thread of the event loop.
    fn watch(&self, provided: Box<dyn Fn(Event)>);
    /// The URL of a new sign-in page, for the account of this address, or for
    /// the one that the user chooses.
    fn sign_in_page(&self, address: Option<&str>) -> String;
    /// Asks for the emails of the mailbox of this sign-in. A check that fails
    /// provides no event.
    fn check(&self, sign_in: &SignIn);
}

struct Mailbox {
    kept: KeptSignIn,
    /// Connected, or Disconnected.
    connected: bool,
    /// What the last successful check provided, since the mailbox became
    /// Connected.
    emails: Vec<Email>,
}

pub struct EmailDomain {
    island: Weak<IslandWindow>,
    system: Rc<dyn System>,
    source: Rc<dyn DataSource>,
    /// In the order of their addition.
    mailboxes: RefCell<Vec<Mailbox>>,
    next_check: Timer,
}

/// Displays the mailboxes of the kept sign-ins, then runs the first check.
pub fn start(
    island: &IslandWindow,
    system: Rc<dyn System>,
    source: Rc<dyn DataSource>,
) -> Rc<EmailDomain> {
    let mut mailboxes: Vec<_> = system
        .kept_sign_ins()
        .into_iter()
        .map(|kept| Mailbox {
            kept,
            connected: true,
            emails: Vec::new(),
        })
        .collect();
    mailboxes.sort_by_key(|mailbox| mailbox.kept.added);
    let domain = Rc::new(EmailDomain {
        island: island.as_weak(),
        system,
        source,
        mailboxes: RefCell::new(mailboxes),
        next_check: Timer::default(),
    });
    domain.watch(island);
    domain.display();
    domain.check();
    domain
}

impl EmailDomain {
    /// Answers the user, the data source and Windows.
    fn watch(self: &Rc<Self>, island: &IslandWindow) {
        let display = EmailDisplay::get(island);
        let domain = self.clone();
        display.on_add_mailbox(move || domain.open_sign_in_page(None));
        let domain = self.clone();
        display.on_sign_in_again(move |address| domain.open_sign_in_page(Some(&address)));
        let domain = self.clone();
        display.on_remove_mailbox(move |address| domain.remove(&address));
        let domain = self.clone();
        display.on_open_email(move |link| domain.system.open_in_browser(&link));

        // The island keeps the domain, and not the callbacks below, which
        // nothing drops before the application stops.
        let weak = Rc::downgrade(self);
        self.source.watch(Box::new(move |event| {
            if let Some(domain) = weak.upgrade() {
                domain.receive(event);
            }
        }));
        let weak = Rc::downgrade(self);
        let check = move || {
            if let Some(domain) = weak.upgrade() {
                domain.check();
            }
        };
        self.system.watch_resume(Box::new(check.clone()));
        self.system.watch_network(Box::new(check));
    }

    fn open_sign_in_page(&self, address: Option<&str>) {
        let page = self.source.sign_in_page(address);
        self.system.open_in_browser(&page);
    }

    /// Asks the data source for the emails of every Connected mailbox, then
    /// again after the interval.
    fn check(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.next_check
            .start(TimerMode::SingleShot, CHECK_INTERVAL, move || {
                if let Some(domain) = weak.upgrade() {
                    domain.check();
                }
            });
        // Collected first: the data source can answer at once, which changes
        // the mailboxes.
        let sign_ins: Vec<_> = self
            .mailboxes
            .borrow()
            .iter()
            .filter(|mailbox| mailbox.connected)
            .map(|mailbox| mailbox.kept.sign_in.clone())
            .collect();
        for sign_in in &sign_ins {
            self.source.check(sign_in);
        }
    }

    fn receive(self: &Rc<Self>, event: Event) {
        match event {
            Event::Accepted(sign_in) => self.accept(sign_in),
            Event::Declined => {}
            Event::Checked { sign_in, emails } => {
                self.update(&sign_in, |mailbox| mailbox.emails = emails);
            }
            Event::Refused(sign_in) => {
                self.update(&sign_in, |mailbox| mailbox.connected = false);
            }
        }
    }

    fn accept(self: &Rc<Self>, sign_in: SignIn) {
        let mut mailboxes = self.mailboxes.borrow_mut();
        let known = mailboxes
            .iter_mut()
            .find(|mailbox| mailbox.kept.sign_in.address == sign_in.address);
        let becomes_connected = match known {
            Some(mailbox) => {
                mailbox.kept.sign_in = sign_in;
                self.system.keep_sign_in(&mailbox.kept);
                let becomes_connected = !mailbox.connected;
                if becomes_connected {
                    mailbox.connected = true;
                    mailbox.emails.clear();
                }
                becomes_connected
            }
            None => {
                let kept = KeptSignIn {
                    sign_in,
                    added: self.system.now(),
                };
                self.system.keep_sign_in(&kept);
                mailboxes.push(Mailbox {
                    kept,
                    connected: true,
                    emails: Vec::new(),
                });
                // The clock of Windows can have been set back.
                mailboxes.sort_by_key(|mailbox| mailbox.kept.added);
                true
            }
        };
        drop(mailboxes);
        self.display();
        if becomes_connected {
            self.check();
        }
    }

    fn remove(&self, address: &str) {
        self.mailboxes
            .borrow_mut()
            .retain(|mailbox| mailbox.kept.sign_in.address != address);
        self.system.delete_sign_in(address);
        self.display();
    }

    /// Changes the mailbox with the result of its check. A mailbox removed, or
    /// signed in again, since the start of the check has another sign-in: the
    /// result no longer concerns it.
    fn update(&self, sign_in: &SignIn, change: impl FnOnce(&mut Mailbox)) {
        if let Some(mailbox) = self
            .mailboxes
            .borrow_mut()
            .iter_mut()
            .find(|mailbox| mailbox.kept.sign_in == *sign_in)
        {
            change(mailbox);
        }
        self.display();
    }

    /// Displays the mailboxes and the latest emails, at the current local time
    /// and in the current formats of Windows.
    pub fn display(&self) {
        let Some(island) = self.island.upgrade() else {
            return;
        };
        let mailboxes = self.mailboxes.borrow();
        let colored = || mailboxes.iter().zip(COLORS.into_iter().cycle());
        let display = EmailDisplay::get(&island);

        let addresses: Vec<SharedString> = mailboxes
            .iter()
            .map(|mailbox| (&mailbox.kept.sign_in.address).into())
            .collect();
        if differs(&display.get_mailboxes(), &addresses) {
            display.set_mailboxes(ModelRc::new(VecModel::from(addresses)));
        }

        let disconnected: Vec<_> = colored()
            .filter(|(mailbox, _)| !mailbox.connected)
            .map(|(mailbox, item_color)| DisconnectedMailbox {
                address: (&mailbox.kept.sign_in.address).into(),
                item_color,
            })
            .collect();
        if differs(&display.get_disconnected_mailboxes(), &disconnected) {
            display.set_disconnected_mailboxes(ModelRc::new(VecModel::from(disconnected)));
        }

        let mut known: Vec<_> = colored()
            .filter(|(mailbox, _)| mailbox.connected)
            .flat_map(|(mailbox, item_color)| {
                let address = &mailbox.kept.sign_in.address;
                mailbox
                    .emails
                    .iter()
                    .map(move |email| (email, address, item_color))
            })
            .collect();
        known.sort_by_key(|(email, ..)| Reverse(email.received));
        let latest: Vec<_> = known
            .into_iter()
            .take(LATEST)
            .map(|(email, address, item_color)| DisplayedEmail {
                subject: (&email.subject).into(),
                date: self.date(email).into(),
                sender: email
                    .sender_name
                    .as_ref()
                    .unwrap_or(&email.sender_address)
                    .into(),
                mailbox: address.into(),
                item_color,
                link: (&email.link).into(),
            })
            .collect();
        if differs(&display.get_emails(), &latest) {
            display.set_emails(ModelRc::new(VecModel::from(latest)));
        }
    }

    /// The reception time of an email of the current day, or the day of the
    /// reception of another one.
    fn date(&self, email: &Email) -> String {
        let today = self.system.local_time();
        let received = self.system.to_local_time(email.received);
        if (received.wYear, received.wMonth, received.wDay)
            == (today.wYear, today.wMonth, today.wDay)
        {
            format::short_time(&received, &self.system.short_time_format())
        } else {
            format::short_date(&received, &self.system.short_date_format())
        }
    }
}

/// Whether the model does not hold these rows. An equal model is kept: a new
/// one would draw its elements again, and lose the click under way on one of
/// them.
fn differs<T: PartialEq + 'static>(model: &ModelRc<T>, rows: &[T]) -> bool {
    model.row_count() != rows.len() || model.iter().zip(rows).any(|(old, new)| old != *new)
}
