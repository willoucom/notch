//! The email domain described in `specs/domain/email.md`.

mod gmail;

use std::{
    cell::{Cell, RefCell},
    cmp::Reverse,
    mem,
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use slint::{
    ComponentHandle, Global, Model, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak,
};

use crate::{
    DisconnectedMailbox, DisplayedEmail, EmailDisplay, IslandWindow, ItemColor, NotificationWindow,
    System, format,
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

impl Email {
    /// The name of the sender, or their address when there is none.
    fn sender(&self) -> &str {
        self.sender_name.as_ref().unwrap_or(&self.sender_address)
    }
}

/// A check of the mailboxes.
#[derive(Clone, Copy, Debug)]
pub struct Check {
    /// Its place among the checks: their results can arrive in another order.
    number: u64,
    /// The local time at which the email domain runs it, to the second.
    time: SystemTime,
}

/// What the data source provides.
pub enum Event {
    /// The user accepts on the sign-in page.
    Accepted(SignIn),
    /// The user declines on the sign-in page.
    Declined,
    /// This check of the mailbox of this sign-in succeeds.
    Checked {
        sign_in: SignIn,
        check: Check,
        emails: Vec<Email>,
        /// The number of all the unread messages of the inbox.
        unread_count: u32,
    },
    /// During a check, this sign-in has expired or is revoked.
    Refused(SignIn),
}

pub trait DataSource {
    /// Calls `provided` with each event, in the thread of the event loop.
    fn watch(&self, provided: Box<dyn Fn(Event)>);
    /// The URL of a new sign-in page, for the account of this address, or for
    /// the one that the user chooses.
    fn sign_in_page(&self, address: Option<&str>) -> String;
    /// Asks for the emails and the unread count of the mailbox of this sign-in,
    /// for this check. A check that fails without a refusal provides no event.
    fn check(&self, sign_in: &SignIn, check: Check);
}

struct Mailbox {
    kept: KeptSignIn,
    /// Connected, or Disconnected.
    connected: bool,
    /// What the last successful check provided, since the mailbox became
    /// Connected.
    emails: Vec<Email>,
    /// The one that the last successful check provided, since the mailbox
    /// became Connected, or 0.
    unread_count: u32,
    /// The last successful check since the mailbox became Connected.
    last_check: Option<Check>,
}

pub struct EmailDomain {
    island: Weak<IslandWindow>,
    notification: NotificationWindow,
    system: Rc<dyn System>,
    source: Rc<dyn DataSource>,
    /// In the order of their addition.
    mailboxes: RefCell<Vec<Mailbox>>,
    next_check: Timer,
    /// The number of the checks that the email domain has run.
    checks: Cell<u64>,
    /// The announced email, while the notification is Displayed.
    announced: RefCell<Option<Email>>,
}

impl Mailbox {
    /// Takes the emails that this check provides as the known ones, with the
    /// unread count, and returns the most recent of the new ones. The result of
    /// a check older than the last successful one changes nothing.
    fn receive(&mut self, check: Check, emails: Vec<Email>, unread_count: u32) -> Option<Email> {
        if !self.connected
            || self
                .last_check
                .is_some_and(|last| check.number < last.number)
        {
            return None;
        }
        self.unread_count = unread_count;
        let known = mem::replace(&mut self.emails, emails);
        let last_check = self.last_check.replace(check)?;
        self.emails
            .iter()
            .filter(|email| email.received >= last_check.time)
            .filter(|email| known.iter().all(|known| known.link != email.link))
            .max_by_key(|email| email.received)
            .cloned()
    }
}

/// Displays the mailboxes of the kept sign-ins, then runs the first check.
pub fn start(
    island: &IslandWindow,
    notification: NotificationWindow,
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
            unread_count: 0,
            last_check: None,
        })
        .collect();
    mailboxes.sort_by_key(|mailbox| mailbox.kept.added);
    let domain = Rc::new(EmailDomain {
        island: island.as_weak(),
        notification,
        system,
        source,
        mailboxes: RefCell::new(mailboxes),
        next_check: Timer::default(),
        checks: Cell::default(),
        announced: RefCell::default(),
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

        let weak = Rc::downgrade(self);
        self.notification.on_action_run(move || {
            if let Some(domain) = weak.upgrade() {
                domain.open_announced_email();
            }
        });
        let weak = Rc::downgrade(self);
        self.notification.on_closed(move || {
            if let Some(domain) = weak.upgrade() {
                domain.end_notification();
            }
        });
    }

    fn open_sign_in_page(&self, address: Option<&str>) {
        let page = self.source.sign_in_page(address);
        self.system.open_in_browser(&page);
    }

    /// Asks the data source for the emails and the unread count of every
    /// Connected mailbox, then again after the interval.
    fn check(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.next_check
            .start(TimerMode::SingleShot, CHECK_INTERVAL, move || {
                if let Some(domain) = weak.upgrade() {
                    domain.check();
                }
            });
        let check = Check {
            number: self.checks.get(),
            time: to_the_second(self.system.now()),
        };
        self.checks.set(check.number + 1);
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
            self.source.check(sign_in, check);
        }
    }

    fn receive(self: &Rc<Self>, event: Event) {
        match event {
            Event::Accepted(sign_in) => self.accept(sign_in),
            Event::Declined => {}
            Event::Checked {
                sign_in,
                check,
                emails,
                unread_count,
            } => {
                let new = self
                    .update(&sign_in, |mailbox| {
                        mailbox.receive(check, emails, unread_count)
                    })
                    .flatten();
                if let Some(email) = new {
                    self.announce(email);
                }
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
                    mailbox.unread_count = 0;
                    mailbox.last_check = None;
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
                    unread_count: 0,
                    last_check: None,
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
    fn update<T>(&self, sign_in: &SignIn, change: impl FnOnce(&mut Mailbox) -> T) -> Option<T> {
        let result = self
            .mailboxes
            .borrow_mut()
            .iter_mut()
            .find(|mailbox| mailbox.kept.sign_in == *sign_in)
            .map(change);
        self.display();
        result
    }

    /// Displays the notification with this new email, unless it already
    /// announces an email at least as recent.
    fn announce(&self, email: Email) {
        let announced = self.announced.borrow().as_ref().map(|email| email.received);
        if announced.is_some_and(|received| email.received <= received) {
            return;
        }
        if announced.is_none() {
            let Some(island) = self.island.upgrade() else {
                return;
            };
            self.system.place_notification(&island, &self.notification);
            self.notification
                .show()
                .expect("the notification has a window");
            self.system.bring_notification_to_front(&self.notification);
        }
        self.notification
            .invoke_notify(email.sender().into(), (&email.subject).into());
        self.announced.replace(Some(email));
    }

    fn open_announced_email(&self) {
        let link = self
            .announced
            .borrow()
            .as_ref()
            .map(|email| email.link.clone());
        if let Some(link) = link {
            self.system.open_in_browser(&link);
        }
    }

    /// The closing of the notification has ended.
    fn end_notification(&self) {
        self.announced.take();
        self.notification
            .hide()
            .expect("the notification has a window");
    }

    /// Displays the mailboxes, the total of their unread counts and the latest
    /// emails, at the current local time and in the current formats of Windows.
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

        let unread_total: u32 = mailboxes
            .iter()
            .filter(|mailbox| mailbox.connected)
            .map(|mailbox| mailbox.unread_count)
            .sum();
        display.set_unread_total(unread_total as i32);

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
                sender: email.sender().into(),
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

/// This time, without the fraction of its second.
fn to_the_second(time: SystemTime) -> SystemTime {
    let since_1970 = time
        .duration_since(UNIX_EPOCH)
        .expect("the time is after 1970");
    UNIX_EPOCH + Duration::from_secs(since_1970.as_secs())
}

/// Whether the model does not hold these rows. An equal model is kept: a new
/// one would draw its elements again, and lose the click under way on one of
/// them.
fn differs<T: PartialEq + 'static>(model: &ModelRc<T>, rows: &[T]) -> bool {
    model.row_count() != rows.len() || model.iter().zip(rows).any(|(old, new)| old != *new)
}
