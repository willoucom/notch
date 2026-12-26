//! The calendar domain described in `specs/domain/calendar.md`.

mod google_calendar;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    iter,
    rc::Rc,
    time::{Duration, SystemTime},
};

use chrono::NaiveDate;
use serde_json::{Value, json};
use slint::{ComponentHandle, Global, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak};
use windows::Win32::Foundation::SYSTEMTIME;

use crate::{
    CalendarControl, CalendarDisplay, DisplayedEvent, IslandWindow, ItemColor, KeptSignIn, SignIn,
    System,
    display::{ITEM_COLORS, differs},
    notifier::Notifier,
    options::Options,
};

pub use google_calendar::{GoogleCalendar, NAME as GOOGLE_CALENDAR};

/// The number of the next events.
const NEXT: usize = 5;

/// The time between two checks.
const CHECK_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// The key that the calendar domain adds to the settings file.
const UNWATCHED_CALENDARS: &str = "unwatched-calendars";

/// A calendar that the user has checked.
#[derive(Clone, Debug)]
pub struct Calendar {
    /// Unique in the account.
    pub id: String,
    pub name: String,
    /// The events that have not ended.
    pub events: Vec<Event>,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub title: Option<String>,
    pub when: When,
    pub status: Status,
    /// `None` when the event has no guest.
    pub answer: Option<Answer>,
    pub kind: Kind,
    /// The times of the reminders, by their distance before the start.
    pub reminders: Vec<Duration>,
    pub link: String,
}

/// The start and the end of an event.
#[derive(Clone, Copy, Debug)]
pub enum When {
    Timed(Period),
    /// From the start, included, to the end, excluded.
    AllDay {
        start: NaiveDate,
        end: NaiveDate,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Period {
    pub start: SystemTime,
    pub end: SystemTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Confirmed,
    Tentative,
    Cancelled,
}

/// The answer of the user to the invitation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Accepted,
    Tentative,
    Declined,
    NotAnswered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Meeting,
    WorkingLocation,
    OutOfOffice,
    FocusTime,
    Other,
}

impl Event {
    /// Whether the event can be a known one.
    fn is_kept(&self) -> bool {
        self.status != Status::Cancelled
            && self.answer != Some(Answer::Declined)
            && matches!(self.kind, Kind::Meeting | Kind::Other)
    }
}

/// A check of the accounts, by its place among the checks: their results can
/// arrive in another order.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Check(u64);

/// What the data source provides.
pub enum SourceEvent {
    /// The user accepts on the sign-in page.
    Accepted(SignIn),
    /// The user declines on the sign-in page.
    Declined,
    /// This check of the account of this sign-in succeeds.
    Checked {
        sign_in: SignIn,
        check: Check,
        /// In the order of the data source.
        calendars: Vec<Calendar>,
    },
    /// During a check, this sign-in has expired or is revoked.
    Refused(SignIn),
}

pub trait DataSource {
    /// Calls `provided` with each event, in the thread of the event loop.
    fn watch(&self, provided: Box<dyn Fn(SourceEvent)>);
    /// The URL of a new sign-in page, for the account of this address, or for
    /// the one that the user chooses.
    fn sign_in_page(&self, address: Option<&str>) -> String;
    /// Asks for the calendars and the events of the account of this sign-in, for
    /// this check. A check that fails without a refusal provides no event.
    fn check(&self, sign_in: &SignIn, check: Check);
}

struct Account {
    kept: KeptSignIn,
    /// Connected, or Disconnected.
    connected: bool,
    /// What the last successful check provided, since the account became
    /// Connected.
    calendars: Vec<Calendar>,
    /// The last successful check since the account became Connected.
    last_check: Option<Check>,
}

impl Account {
    /// The account of this kept sign-in, Connected.
    fn new(kept: KeptSignIn) -> Self {
        Self {
            kept,
            connected: true,
            calendars: Vec::new(),
            last_check: None,
        }
    }

    fn known_calendars(&self) -> &[Calendar] {
        if self.connected { &self.calendars } else { &[] }
    }
}

/// The calendars that the user has chosen not to watch, known or not: their
/// identifiers, by the address of their account. No account has an empty set.
#[derive(Default)]
struct KeptChoices(BTreeMap<String, BTreeSet<String>>);

impl KeptChoices {
    /// The ones that the value of the key gives, or none when it does not have
    /// the form of `to_value`.
    fn from_value(value: &Value) -> Self {
        serde_json::from_value(value.clone())
            .ok()
            .filter(|choices: &BTreeMap<_, BTreeSet<_>>| {
                choices.values().all(|ids| !ids.is_empty())
            })
            .map(Self)
            .unwrap_or_default()
    }

    fn to_value(&self) -> Value {
        json!(self.0)
    }

    fn is_watched(&self, address: &str, calendar_id: &str) -> bool {
        self.0
            .get(address)
            .is_none_or(|ids| !ids.contains(calendar_id))
    }

    fn set_watched(&mut self, address: &str, calendar_id: &str, watched: bool) {
        let ids = self.0.entry(address.into()).or_default();
        if watched {
            ids.remove(calendar_id);
        } else {
            ids.insert(calendar_id.into());
        }
        if ids.is_empty() {
            self.0.remove(address);
        }
    }

    /// Removes the calendars of this account, and returns whether there were
    /// some.
    fn remove_account(&mut self, address: &str) -> bool {
        self.0.remove(address).is_some()
    }
}

/// A known event, with its calendar.
#[derive(Clone, Copy)]
struct KnownEvent<'a> {
    event: &'a Event,
    period: Period,
    calendar: &'a str,
    item_color: ItemColor,
}

impl KnownEvent<'_> {
    fn title(&self) -> &str {
        self.event.title.as_deref().unwrap_or("No title")
    }

    /// The times of the reminders.
    fn reminders(&self) -> impl Iterator<Item = SystemTime> {
        let start = self.period.start;
        self.event
            .reminders
            .iter()
            .map(move |before| start - *before)
    }

    fn is_current(&self, now: SystemTime) -> bool {
        self.reminders().min().unwrap_or(self.period.start) <= now
    }
}

pub struct CalendarDomain {
    island: Weak<IslandWindow>,
    options: Rc<Options>,
    notifier: Rc<Notifier>,
    system: Rc<dyn System>,
    source: Rc<dyn DataSource>,
    /// In the order of their addition.
    accounts: RefCell<Vec<Account>>,
    kept_choices: RefCell<KeptChoices>,
    next_check: Timer,
    /// The number of the checks that the calendar domain has run.
    checks: Cell<u64>,
    /// The time of the last update: the reminders until it are reached.
    last_update: Cell<SystemTime>,
}

/// Displays the accounts of the kept sign-ins, then runs the first check.
pub fn start(
    island: &IslandWindow,
    options: Rc<Options>,
    notifier: Rc<Notifier>,
    system: Rc<dyn System>,
    source: Rc<dyn DataSource>,
) -> Rc<CalendarDomain> {
    let mut accounts: Vec<_> = system
        .kept_sign_ins(GOOGLE_CALENDAR)
        .into_iter()
        .map(Account::new)
        .collect();
    accounts.sort_by_key(|account| account.kept.added);
    let kept_choices = KeptChoices::from_value(options.initial_value(UNWATCHED_CALENDARS));
    options.set_domain_value(UNWATCHED_CALENDARS, kept_choices.to_value());
    let now = system.now();
    let domain = Rc::new(CalendarDomain {
        island: island.as_weak(),
        options,
        notifier,
        system,
        source,
        accounts: RefCell::new(accounts),
        kept_choices: RefCell::new(kept_choices),
        next_check: Timer::default(),
        checks: Cell::default(),
        last_update: Cell::new(now),
    });
    domain.watch(island);
    domain.display();
    domain.check();
    domain
}

impl CalendarDomain {
    /// Answers the user and the data source.
    fn watch(self: &Rc<Self>, island: &IslandWindow) {
        let display = CalendarDisplay::get(island);
        let domain = self.clone();
        display.on_add_account(move || domain.open_sign_in_page(None));
        let domain = self.clone();
        display.on_sign_in_again(move |address| domain.open_sign_in_page(Some(&address)));
        let domain = self.clone();
        display.on_remove_account(move |address| domain.remove(&address));
        let domain = self.clone();
        display.on_watch_changed(move |address, calendar_id, watched| {
            domain.set_watched(&address, &calendar_id, watched);
        });
        let domain = self.clone();
        display.on_open_event(move |link| domain.system.open_in_browser(&link));

        // The island keeps the domain, and not the callback below, which nothing
        // drops before the application stops.
        let weak = Rc::downgrade(self);
        self.source.watch(Box::new(move |event| {
            if let Some(domain) = weak.upgrade() {
                domain.receive(event);
            }
        }));
    }

    fn open_sign_in_page(&self, address: Option<&str>) {
        let page = self.source.sign_in_page(address);
        self.system.open_in_browser(&page);
    }

    /// Asks the data source for the calendars and the events of every Connected
    /// account, then again after the interval.
    pub fn check(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.next_check
            .start(TimerMode::SingleShot, CHECK_INTERVAL, move || {
                if let Some(domain) = weak.upgrade() {
                    domain.check();
                }
            });
        let check = Check(self.checks.get());
        self.checks.set(check.0 + 1);
        // Collected first: the data source can answer at once, which changes
        // the accounts.
        let sign_ins: Vec<_> = self
            .accounts
            .borrow()
            .iter()
            .filter(|account| account.connected)
            .map(|account| account.kept.sign_in.clone())
            .collect();
        for sign_in in &sign_ins {
            self.source.check(sign_in, check);
        }
    }

    fn receive(self: &Rc<Self>, event: SourceEvent) {
        match event {
            SourceEvent::Accepted(sign_in) => self.accept(sign_in),
            SourceEvent::Declined => {}
            SourceEvent::Checked {
                sign_in,
                check,
                calendars,
            } => self.change(&sign_in, |account| {
                // The result of a check older than the last successful one
                // changes nothing.
                if account.connected && account.last_check.is_none_or(|last| check >= last) {
                    account.last_check = Some(check);
                    account.calendars = calendars;
                }
            }),
            SourceEvent::Refused(sign_in) => {
                self.change(&sign_in, |account| account.connected = false);
            }
        }
    }

    fn accept(self: &Rc<Self>, sign_in: SignIn) {
        let mut accounts = self.accounts.borrow_mut();
        let known = accounts
            .iter_mut()
            .find(|account| account.kept.sign_in.address == sign_in.address);
        let becomes_connected = match known {
            Some(account) => {
                account.kept.sign_in = sign_in;
                self.system.keep_sign_in(GOOGLE_CALENDAR, &account.kept);
                let becomes_connected = !account.connected;
                if becomes_connected {
                    *account = Account::new(account.kept.clone());
                }
                becomes_connected
            }
            None => {
                let kept = KeptSignIn {
                    sign_in,
                    added: self.system.now(),
                };
                self.system.keep_sign_in(GOOGLE_CALENDAR, &kept);
                accounts.push(Account::new(kept));
                // The clock of Windows can have been set back.
                accounts.sort_by_key(|account| account.kept.added);
                true
            }
        };
        drop(accounts);
        self.display();
        if becomes_connected {
            self.check();
        }
    }

    fn remove(&self, address: &str) {
        self.accounts
            .borrow_mut()
            .retain(|account| account.kept.sign_in.address != address);
        self.system.delete_sign_in(GOOGLE_CALENDAR, address);
        let choices_changed = self.kept_choices.borrow_mut().remove_account(address);
        if choices_changed {
            self.save_kept_choices();
        }
        self.display();
    }

    fn set_watched(&self, address: &str, calendar_id: &str, watched: bool) {
        self.kept_choices
            .borrow_mut()
            .set_watched(address, calendar_id, watched);
        self.save_kept_choices();
        self.display();
    }

    fn save_kept_choices(&self) {
        let value = self.kept_choices.borrow().to_value();
        self.options.set_domain_value(UNWATCHED_CALENDARS, value);
        self.options.save();
    }

    /// Changes the account with the result of its check. An account removed, or
    /// signed in again, since the start of the check has another sign-in: the
    /// result no longer concerns it.
    fn change(&self, sign_in: &SignIn, change: impl FnOnce(&mut Account)) {
        if let Some(account) = self
            .accounts
            .borrow_mut()
            .iter_mut()
            .find(|account| account.kept.sign_in == *sign_in)
        {
            change(account);
        }
        self.display();
    }

    /// Follows the local time: displays the events, and the notification when a
    /// reminder is reached.
    pub fn update(&self) {
        self.display();
        let now = self.system.now();
        let last_update = self.last_update.replace(now);
        let accounts = self.accounts.borrow();
        let kept_choices = self.kept_choices.borrow();
        let reached = known_events(&accounts, &kept_choices, now)
            .into_iter()
            .filter_map(|known| {
                let reached = known
                    .reminders()
                    .filter(|reminder| last_update < *reminder && *reminder <= now)
                    .max()?;
                Some((reached, known))
            })
            .max_by_key(|(reached, _)| *reached);
        if let Some((_, known)) = reached {
            let time_left = self.time_left(known.period.start, now);
            self.notifier
                .notify(known.title(), &time_left, &known.event.link);
        }
    }

    /// Displays the accounts, their calendars, the number of the current events
    /// and the next events, at the current local time.
    fn display(&self) {
        let Some(island) = self.island.upgrade() else {
            return;
        };
        let accounts = self.accounts.borrow();
        let kept_choices = self.kept_choices.borrow();
        let display = CalendarDisplay::get(&island);

        let controls: Vec<_> = accounts
            .iter()
            .flat_map(|account| controls(account, &kept_choices))
            .collect();
        if differs(&display.get_controls(), &controls) {
            display.set_controls(ModelRc::new(VecModel::from(controls)));
        }

        let disconnected: Vec<_> = accounts
            .iter()
            .filter(|account| !account.connected)
            .map(|account| SharedString::from(&account.kept.sign_in.address))
            .collect();
        if differs(&display.get_disconnected_accounts(), &disconnected) {
            display.set_disconnected_accounts(ModelRc::new(VecModel::from(disconnected)));
        }

        let now = self.system.now();
        let known = known_events(&accounts, &kept_choices, now);
        let current_total = known.iter().filter(|known| known.is_current(now)).count();
        display.set_current_total(current_total as i32);

        let next: Vec<_> = known
            .iter()
            .take(NEXT)
            .map(|known| DisplayedEvent {
                title: known.title().into(),
                time_left: self.time_left(known.period.start, now).into(),
                calendar: known.calendar.into(),
                item_color: known.item_color,
                link: (&known.event.link).into(),
            })
            .collect();
        if differs(&display.get_events(), &next) {
            display.set_events(ModelRc::new(VecModel::from(next)));
        }
    }

    /// The time left before an event that starts at `start` and has not ended.
    fn time_left(&self, start: SystemTime, now: SystemTime) -> String {
        let Ok(left) = start.duration_since(now) else {
            return "now".into();
        };
        if left.is_zero() {
            return "now".into();
        }
        let day = |time| day(&self.system.to_local_time(time));
        match (day(start) - day(now)).num_days() {
            0 => {
                let minutes = left.as_nanos().div_ceil(Duration::from_secs(60).as_nanos());
                match (minutes / 60, minutes % 60) {
                    (0, minutes) => format!("in {minutes} min"),
                    (hours, 0) => format!("in {hours} h"),
                    (hours, minutes) => format!("in {hours} h {minutes} min"),
                }
            }
            1 => "tomorrow".into(),
            days => format!("in {days} days"),
        }
    }
}

/// The controls of this account in the options: its button, then the switches of
/// its known calendars.
fn controls(account: &Account, kept_choices: &KeptChoices) -> Vec<CalendarControl> {
    let address = &account.kept.sign_in.address;
    let button = CalendarControl {
        address: address.into(),
        ..Default::default()
    };
    let switches = account
        .known_calendars()
        .iter()
        .map(|calendar| CalendarControl {
            is_switch: true,
            address: address.into(),
            calendar_id: (&calendar.id).into(),
            calendar_name: (&calendar.name).into(),
            watched: kept_choices.is_watched(address, &calendar.id),
        });
    iter::once(button).chain(switches).collect()
}

/// The known events, in the order of their start.
fn known_events<'a>(
    accounts: &'a [Account],
    kept_choices: &KeptChoices,
    now: SystemTime,
) -> Vec<KnownEvent<'a>> {
    let mut known: Vec<_> = accounts
        .iter()
        .flat_map(|account| {
            let address = &account.kept.sign_in.address;
            account
                .known_calendars()
                .iter()
                .filter(move |calendar| kept_choices.is_watched(address, &calendar.id))
        })
        .zip(ITEM_COLORS.into_iter().cycle())
        .flat_map(|(calendar, item_color)| {
            let kept = calendar.events.iter().filter(|event| event.is_kept());
            kept.filter_map(move |event| match event.when {
                When::Timed(period) if period.end > now => Some(KnownEvent {
                    event,
                    period,
                    calendar: &calendar.name,
                    item_color,
                }),
                When::Timed(_) | When::AllDay { .. } => None,
            })
        })
        .collect();
    known.sort_by_key(|known| known.period.start);
    known
}

fn day(time: &SYSTEMTIME) -> NaiveDate {
    NaiveDate::from_ymd_opt(time.wYear.into(), time.wMonth.into(), time.wDay.into())
        .expect("Windows gives a valid date")
}
