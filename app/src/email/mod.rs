//! The email domain described in `specs/domain/email.md`.

mod gmail;
mod outlook;

use std::{
    cell::{Cell, RefCell},
    cmp::Reverse,
    mem,
    rc::Rc,
    time::{Duration, SystemTime},
};

use slint::{ComponentHandle, Global, ModelRc, Timer, TimerMode, VecModel, Weak};

use crate::{
    DisconnectedMailbox, DisplayedEmail, EmailDisplay, IslandWindow, KeptSignIn, ListedMailbox,
    SignIn, System,
    display::{ITEM_COLORS, differs},
    format,
    notifier::Notifier,
};

pub use gmail::{Gmail, NAME as GMAIL};
pub use outlook::{NAME as OUTLOOK, Outlook};

/// The number of the latest emails.
const LATEST: usize = 5;

/// The time between two checks.
const CHECK_INTERVAL: Duration = Duration::from_secs(15);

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

/// A check of the mailboxes, by its place among the checks: their results can
/// arrive in another order.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Check(u64);

/// What a data source provides.
pub enum Event {
    /// The user accepts on the sign-in screen.
    Accepted(SignIn),
    /// The user declines on the sign-in screen, or closes the sign-in window of
    /// Windows.
    Declined,
    /// This check of the mailbox of this sign-in succeeds.
    Checked {
        sign_in: SignIn,
        check: Check,
        emails: Vec<Email>,
        /// The number of all the unread messages of the inbox.
        unread_count: u32,
    },
    /// During this check, this sign-in has expired or is revoked.
    Refused { sign_in: SignIn, check: Check },
}

pub trait DataSource {
    /// The name of the data source, in the options and in the names of the
    /// credentials.
    fn name(&self) -> &'static str;
    /// Calls `provided` with each event, in the thread of the event loop.
    fn watch(&self, provided: Box<dyn Fn(Event)>);
    /// Opens a new sign-in screen, for the account of the sign-in `again`, or for
    /// the one that the user chooses.
    fn open_sign_in_screen(
        &self,
        island: &IslandWindow,
        system: &dyn System,
        again: Option<&SignIn>,
    );
    /// Asks for the emails and the unread count of the mailbox of this sign-in,
    /// for this check. A check that fails without a refusal provides no event.
    fn check(&self, sign_in: &SignIn, check: Check);
}

struct Mailbox {
    source: Rc<dyn DataSource>,
    kept: KeptSignIn,
    /// Connected, or Disconnected.
    connected: bool,
    /// What the last successful check provided, since the mailbox became
    /// Connected.
    emails: Vec<Email>,
    /// The one that the last successful check provided, since the mailbox
    /// became Connected, or 0.
    unread_count: u32,
    /// The last successful check since the last accepted sign-in, or the first
    /// check after this sign-in: the result of an older one changes nothing.
    oldest_check: Check,
}

pub struct EmailDomain {
    island: Weak<IslandWindow>,
    notifier: Rc<Notifier>,
    system: Rc<dyn System>,
    sources: Vec<Rc<dyn DataSource>>,
    /// In the order of their addition.
    mailboxes: RefCell<Vec<Mailbox>>,
    next_check: Timer,
    /// The number of the checks that the email domain has run.
    checks: Cell<u64>,
    /// The last announced email. It is no longer announced once the
    /// notification is none or displays something else.
    announced: RefCell<Option<Email>>,
}

impl Mailbox {
    /// The mailbox of this kept sign-in, Connected, whose next check is `next`.
    fn new(source: Rc<dyn DataSource>, kept: KeptSignIn, next: Check) -> Self {
        Self {
            source,
            kept,
            connected: true,
            emails: Vec::new(),
            unread_count: 0,
            oldest_check: next,
        }
    }

    fn is(&self, source: &str, address: &str) -> bool {
        self.source.name() == source && self.kept.sign_in.address == address
    }

    /// Takes the emails that this check provides as the known ones, with the
    /// unread count, and returns the most recent of the new ones.
    fn receive(&mut self, check: Check, emails: Vec<Email>, unread_count: u32) -> Option<Email> {
        if !self.connected {
            return None;
        }
        self.oldest_check = check;
        self.unread_count = unread_count;
        let known = mem::replace(&mut self.emails, emails);
        self.emails
            .iter()
            .filter(|email| known.iter().all(|known| known.link != email.link))
            .max_by_key(|email| email.received)
            .cloned()
    }
}

/// Displays the mailboxes of the kept sign-ins, then runs the first check.
pub fn start(
    island: &IslandWindow,
    notifier: Rc<Notifier>,
    system: Rc<dyn System>,
    sources: Vec<Rc<dyn DataSource>>,
) -> Rc<EmailDomain> {
    let mut mailboxes: Vec<_> = sources
        .iter()
        .flat_map(|source| {
            let kept = system.kept_sign_ins(source.name()).into_iter();
            kept.map(|kept| Mailbox::new(source.clone(), kept, Check(0)))
        })
        .collect();
    mailboxes.sort_by_key(|mailbox| mailbox.kept.added);
    let domain = Rc::new(EmailDomain {
        island: island.as_weak(),
        notifier,
        system,
        sources,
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
    /// Answers the user and the data sources.
    fn watch(self: &Rc<Self>, island: &IslandWindow) {
        let display = EmailDisplay::get(island);
        let domain = self.clone();
        display.on_add_mailbox(move |source| domain.open_sign_in_screen(&source, None));
        let domain = self.clone();
        display.on_sign_in_again(move |source, address| {
            domain.open_sign_in_screen(&source, Some(&address));
        });
        let domain = self.clone();
        display.on_remove_mailbox(move |source, address| domain.remove(&source, &address));
        let domain = self.clone();
        display.on_open_email(move |link| domain.system.open_in_browser(&link));

        // The island keeps the domain, and not the callbacks below, which
        // nothing drops before the application stops.
        for source in &self.sources {
            let (weak, name) = (Rc::downgrade(self), source.name());
            source.watch(Box::new(move |event| {
                if let Some(domain) = weak.upgrade() {
                    domain.receive(name, event);
                }
            }));
        }
    }

    /// The data source of this name.
    fn source(&self, name: &str) -> &Rc<dyn DataSource> {
        let mut sources = self.sources.iter();
        sources
            .find(|source| source.name() == name)
            .expect("the domain has the data source")
    }

    /// Opens the sign-in screen of this data source, for the mailbox of this
    /// address, or for the account that the user chooses.
    fn open_sign_in_screen(&self, source: &str, address: Option<&str>) {
        let Some(island) = self.island.upgrade() else {
            return;
        };
        let again = address.and_then(|address| {
            let mailboxes = self.mailboxes.borrow();
            let mailbox = mailboxes
                .iter()
                .find(|mailbox| mailbox.is(source, address))?;
            Some(mailbox.kept.sign_in.clone())
        });
        self.source(source)
            .open_sign_in_screen(&island, &*self.system, again.as_ref());
    }

    /// The next check.
    fn next_check(&self) -> Check {
        Check(self.checks.get())
    }

    /// Asks the data source of every Connected mailbox for the emails and the
    /// unread count of this mailbox, then again after the interval.
    pub fn check(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.next_check
            .start(TimerMode::SingleShot, CHECK_INTERVAL, move || {
                if let Some(domain) = weak.upgrade() {
                    domain.check();
                }
            });
        let check = self.next_check();
        self.checks.set(check.0 + 1);
        // Collected first: a data source can answer at once, which changes the
        // mailboxes.
        let connected: Vec<_> = self
            .mailboxes
            .borrow()
            .iter()
            .filter(|mailbox| mailbox.connected)
            .map(|mailbox| (mailbox.source.clone(), mailbox.kept.sign_in.clone()))
            .collect();
        for (source, sign_in) in &connected {
            source.check(sign_in, check);
        }
    }

    /// Takes what the data source of this name provides.
    fn receive(self: &Rc<Self>, source: &'static str, event: Event) {
        match event {
            Event::Accepted(sign_in) => self.accept(source, sign_in),
            Event::Declined => {}
            Event::Checked {
                sign_in,
                check,
                emails,
                unread_count,
            } => {
                let new = self
                    .update(source, &sign_in, check, |mailbox| {
                        mailbox.receive(check, emails, unread_count)
                    })
                    .flatten();
                if let Some(email) = new {
                    self.announce(email);
                }
            }
            Event::Refused { sign_in, check } => {
                self.update(source, &sign_in, check, |mailbox| mailbox.connected = false);
            }
        }
    }

    fn accept(self: &Rc<Self>, source: &str, sign_in: SignIn) {
        let mut mailboxes = self.mailboxes.borrow_mut();
        let known = mailboxes
            .iter_mut()
            .find(|mailbox| mailbox.is(source, &sign_in.address));
        let becomes_connected = match known {
            Some(mailbox) => {
                mailbox.kept.sign_in = sign_in;
                self.system.keep_sign_in(source, &mailbox.kept);
                mailbox.oldest_check = self.next_check();
                let becomes_connected = !mailbox.connected;
                if becomes_connected {
                    mailbox.connected = true;
                    mailbox.emails.clear();
                    mailbox.unread_count = 0;
                }
                becomes_connected
            }
            None => {
                let kept = KeptSignIn {
                    sign_in,
                    added: self.system.now(),
                };
                self.system.keep_sign_in(source, &kept);
                let source = self.source(source).clone();
                mailboxes.push(Mailbox::new(source, kept, self.next_check()));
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

    fn remove(&self, source: &str, address: &str) {
        self.mailboxes
            .borrow_mut()
            .retain(|mailbox| !mailbox.is(source, address));
        self.system.delete_sign_in(source, address);
        self.display();
    }

    /// Changes the mailbox with the result of this check. The result no longer
    /// concerns a mailbox removed, or signed in again, since the start of the
    /// check.
    fn update<T>(
        &self,
        source: &str,
        sign_in: &SignIn,
        check: Check,
        change: impl FnOnce(&mut Mailbox) -> T,
    ) -> Option<T> {
        let result = self
            .mailboxes
            .borrow_mut()
            .iter_mut()
            .find(|mailbox| mailbox.is(source, &sign_in.address) && check >= mailbox.oldest_check)
            .map(change);
        self.display();
        result
    }

    /// Displays the notification with this new email, unless it already
    /// announces an email at least as recent.
    fn announce(&self, email: Email) {
        let announced = self
            .announced
            .borrow()
            .as_ref()
            .filter(|email| self.notifier.displays(&email.link))
            .map(|email| email.received);
        if announced.is_some_and(|received| email.received <= received) {
            return;
        }
        self.notifier
            .notify(email.sender(), &email.subject, &email.link);
        self.announced.replace(Some(email));
    }

    /// Displays the mailboxes, the total of their unread counts and the latest
    /// emails, at the current local time and in the current formats of Windows.
    pub fn display(&self) {
        let Some(island) = self.island.upgrade() else {
            return;
        };
        let mailboxes = self.mailboxes.borrow();
        let colored = || mailboxes.iter().zip(ITEM_COLORS.into_iter().cycle());
        let display = EmailDisplay::get(&island);

        let listed: Vec<_> = mailboxes
            .iter()
            .map(|mailbox| ListedMailbox {
                data_source: mailbox.source.name().into(),
                address: (&mailbox.kept.sign_in.address).into(),
            })
            .collect();
        if differs(&display.get_mailboxes(), &listed) {
            display.set_mailboxes(ModelRc::new(VecModel::from(listed)));
        }

        let disconnected: Vec<_> = colored()
            .filter(|(mailbox, _)| !mailbox.connected)
            .map(|(mailbox, item_color)| DisconnectedMailbox {
                data_source: mailbox.source.name().into(),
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
