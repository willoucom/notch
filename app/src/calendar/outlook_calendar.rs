//! Outlook Calendar, the data source of the calendars of Microsoft accounts.

use std::{
    cell::RefCell,
    thread,
    time::{Duration, SystemTime},
};

use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use reqwest::{Url, blocking::Client};
use serde_json::Value;
use url::form_urlencoded;

use super::{Answer, Calendar, Check, DataSource, Event, Kind, Period, SourceEvent, Status, When};
use crate::{
    Access, Authority, IslandWindow, SignIn, System, microsoft,
    oauth::{RenewalError, get, http_client},
};

/// The name of this data source, in the options, in the names of the credentials
/// and in the settings file.
pub const NAME: &str = "Outlook Calendar";

/// The reading of the calendars and of the events. With `Calendars.ReadBasic`,
/// Microsoft Graph refuses to read the calendars of a personal account, although
/// its documentation says that this permission is enough.
const SCOPE: &str = "https://graph.microsoft.com/Calendars.Read";

/// The calendars of the account of the access token.
const CALENDARS: &str = "https://graph.microsoft.com/v1.0/me/calendars";

/// How long after a check the events that it provides start.
const HORIZON: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Outlook Calendar itself, through Microsoft Graph.
pub struct OutlookCalendar;

impl DataSource for OutlookCalendar {
    fn name(&self) -> &'static str {
        NAME
    }

    fn watch(&self, provided: Box<dyn Fn(SourceEvent)>) {
        PROVIDED.set(Some(provided));
    }

    fn open_sign_in_screen(&self, island: &IslandWindow, _: &dyn System, again: Option<&SignIn>) {
        microsoft::open_sign_in_window(island, SCOPE, again, |sign_in| {
            provide(sign_in.map_or(SourceEvent::Declined, SourceEvent::Accepted));
        });
    }

    fn check(&self, sign_in: &SignIn, check: Check) {
        let sign_in = sign_in.clone();
        thread::spawn(move || match microsoft::access_token(&sign_in, SCOPE) {
            Ok(access_token) => {
                let web_calendar = web_calendar(&sign_in);
                if let Some(calendars) = calendars(&http_client(), &access_token, web_calendar) {
                    provide(SourceEvent::Checked {
                        sign_in,
                        check,
                        calendars,
                    });
                }
            }
            Err(RenewalError::Refused) => provide(SourceEvent::Refused { sign_in, check }),
            Err(RenewalError::Failed) => {}
        });
    }
}

thread_local! {
    /// The callback of `watch`, which stays in the thread of the event loop.
    static PROVIDED: Callback = const { RefCell::new(None) };
}

type Callback = RefCell<Option<Box<dyn Fn(SourceEvent)>>>;

/// Gives the event to the callback of `watch`, from any thread.
fn provide(event: SourceEvent) {
    // It fails only once the event loop has stopped, with the application.
    let _ = slint::invoke_from_event_loop(move || {
        PROVIDED.with_borrow(|provided| {
            if let Some(provided) = provided {
                provided(event);
            }
        });
    });
}

/// The URL that opens an event in the web calendar of this account, without the
/// identifier of the event.
fn web_calendar(sign_in: &SignIn) -> &'static str {
    match sign_in.access {
        Access::WindowsAccount {
            authority: Authority::Consumers,
            ..
        } => "https://outlook.live.com/calendar/item/",
        _ => "https://outlook.office365.com/calendar/item/",
    }
}

/// All the calendars, with their events, or `None` when Outlook Calendar does
/// not give all of them.
fn calendars(http: &Client, access_token: &str, web_calendar: &str) -> Option<Vec<Calendar>> {
    let list = Url::parse(CALENDARS).expect("the URL of the calendars is valid");
    let parameters = [("$select", "id,name,owner,isDefaultCalendar")];
    let calendars = items(http, access_token, list, &parameters)?;
    // The address of the user in the invitations, which can differ from the one
    // of their account.
    let user = calendars
        .iter()
        .find(|calendar| calendar["isDefaultCalendar"] == true)
        .and_then(owner);
    calendars
        .iter()
        .map(|calendar| {
            let id = calendar["id"].as_str()?;
            let shared_with = user.filter(|user| owner(calendar) != Some(user));
            Some(Calendar {
                id: id.into(),
                name: calendar["name"].as_str()?.into(),
                events: events(http, access_token, id, shared_with, web_calendar)?,
            })
        })
        .collect()
}

fn owner(calendar: &Value) -> Option<&str> {
    calendar["owner"]["address"].as_str()
}

/// The events of the calendar that have not ended and that start before the
/// horizon. `shared_with` is the address of the user when the calendar is the
/// one of someone else.
fn events(
    http: &Client,
    access_token: &str,
    calendar_id: &str,
    shared_with: Option<&str>,
    web_calendar: &str,
) -> Option<Vec<Event>> {
    let mut url = Url::parse(CALENDARS).expect("the URL of the calendars is valid");
    url.path_segments_mut()
        .expect("the URL has a path")
        // Each occurrence of a recurring event is an event of this view.
        .extend([calendar_id, "calendarView"]);
    let now = SystemTime::now();
    let limit = |time| DateTime::<Utc>::from(time).to_rfc3339_opts(SecondsFormat::Secs, true);
    let (start, end) = (limit(now), limit(now + HORIZON));
    let parameters = [
        ("startDateTime", &*start),
        ("endDateTime", &*end),
        // The longest page.
        ("$top", "1000"),
        (
            "$select",
            "id,subject,start,end,isAllDay,isCancelled,responseStatus,attendees,showAs,\
             isReminderOn,reminderMinutesBeforeStart",
        ),
    ];
    items(http, access_token, url, &parameters)?
        .iter()
        .map(|item| {
            let answer = match shared_with {
                None => answer(&item["responseStatus"]),
                // The answer of the event is the one of the owner of the
                // calendar.
                Some(user) => item["attendees"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|guest| {
                        guest["emailAddress"]["address"]
                            .as_str()
                            .is_some_and(|address| address.eq_ignore_ascii_case(user))
                    })
                    .and_then(|guest| answer(&guest["status"])),
            };
            event(item, answer, web_calendar)
        })
        .collect()
}

/// The items of all the pages of a list, or `None` when a request fails.
fn items(
    http: &Client,
    access_token: &str,
    url: Url,
    parameters: &[(&str, &str)],
) -> Option<Vec<Value>> {
    let mut page = get(http, access_token, url, parameters)?;
    let mut items = Vec::new();
    loop {
        items.append(page["value"].as_array_mut()?);
        // The link holds the parameters of the list.
        let Some(next) = page["@odata.nextLink"].as_str() else {
            return Some(items);
        };
        page = get(http, access_token, next, &[])?;
    }
}

fn answer(status: &Value) -> Option<Answer> {
    match status["response"].as_str()? {
        "accepted" => Some(Answer::Accepted),
        "tentativelyAccepted" => Some(Answer::Tentative),
        "declined" => Some(Answer::Declined),
        "notResponded" => Some(Answer::NotAnswered),
        // The organizer has nothing to answer.
        _ => None,
    }
}

fn event(item: &Value, answer: Option<Answer>, web_calendar: &str) -> Option<Event> {
    let (start, end) = (time(&item["start"])?, time(&item["end"])?);
    let when = if item["isAllDay"] == true {
        When::AllDay {
            start: start.date(),
            end: end.date(),
        }
    } else {
        When::Timed(Period {
            start: start.and_utc().into(),
            end: end.and_utc().into(),
        })
    };
    let reminder = item["reminderMinutesBeforeStart"]
        .as_u64()
        .filter(|_| item["isReminderOn"] == true);
    let id: String = form_urlencoded::byte_serialize(item["id"].as_str()?.as_bytes()).collect();
    Some(Event {
        title: item["subject"]
            .as_str()
            .filter(|title| !title.is_empty())
            .map(Into::into),
        when,
        status: if item["isCancelled"] == true {
            Status::Cancelled
        } else {
            Status::Confirmed
        },
        answer,
        kind: match item["showAs"].as_str() {
            Some("oof") => Kind::OutOfOffice,
            Some("workingElsewhere") => Kind::WorkingLocation,
            _ => Kind::Meeting,
        },
        reminders: reminder
            .map(|minutes| Duration::from_secs(minutes * 60))
            .into_iter()
            .collect(),
        link: format!("{web_calendar}{id}"),
    })
}

/// A date and a time of an event, which Microsoft Graph gives in UTC.
fn time(value: &Value) -> Option<NaiveDateTime> {
    value["dateTime"].as_str()?.parse().ok()
}
