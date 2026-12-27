//! Google Calendar, the data source of the calendars of Google accounts.

use std::{
    cell::RefCell,
    thread,
    time::{Duration, SystemTime},
};

use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use reqwest::{Url, blocking::Client};
use serde_json::Value;

use super::{Answer, Calendar, Check, DataSource, Event, Kind, Period, SourceEvent, Status, When};
use crate::{
    Access, IslandWindow, SignIn, System,
    oauth::{Provider, RenewalError, get, google_parameters, http_client},
};

/// The name of this data source, in the options and in the names of the
/// credentials.
pub const NAME: &str = "Google Calendar";

/// Google, asked for reading the list of the calendars and the events.
const GOOGLE: Provider = Provider::google(
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly \
     https://www.googleapis.com/auth/calendar.events.readonly",
);

/// The list of the calendars of the account of the access token.
const CALENDAR_LIST: &str = "https://www.googleapis.com/calendar/v3/users/me/calendarList";

const CALENDARS: &str = "https://www.googleapis.com/calendar/v3/calendars";

/// Google Calendar itself, through its API.
pub struct GoogleCalendar;

impl DataSource for GoogleCalendar {
    fn name(&self) -> &'static str {
        NAME
    }

    fn watch(&self, provided: Box<dyn Fn(SourceEvent)>) {
        PROVIDED.set(Some(provided));
    }

    fn open_sign_in_screen(&self, _: &IslandWindow, system: &dyn System, again: Option<&SignIn>) {
        let address = again.map(|sign_in| &*sign_in.address);
        let page = GOOGLE.sign_in_page(&google_parameters(address), |tokens| {
            let Some(tokens) = tokens else {
                provide(SourceEvent::Declined);
                return;
            };
            if let Some(address) = address_of(&http_client(), &tokens.access_token) {
                provide(SourceEvent::Accepted(SignIn {
                    address,
                    access: Access::RefreshToken(tokens.refresh_token),
                }));
            }
        });
        system.open_in_browser(page.as_str());
    }

    fn check(&self, sign_in: &SignIn, check: Check) {
        let sign_in = sign_in.clone();
        thread::spawn(move || {
            let http = http_client();
            match GOOGLE.renew(&http, &sign_in) {
                Ok(access_token) => {
                    if let Some(calendars) = calendars(&http, &access_token, &sign_in.address) {
                        provide(SourceEvent::Checked {
                            sign_in,
                            check,
                            calendars,
                        });
                    }
                }
                Err(RenewalError::Refused) => provide(SourceEvent::Refused { sign_in, check }),
                Err(RenewalError::Failed) => {}
            }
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

/// The address of the account: the identifier of its primary calendar.
fn address_of(http: &Client, access_token: &str) -> Option<String> {
    let calendar = get(http, access_token, format!("{CALENDAR_LIST}/primary"), &[])?;
    Some(calendar["id"].as_str()?.into())
}

/// The calendars that the user has checked, with their events, or `None` when
/// Google Calendar does not give all of them.
fn calendars(http: &Client, access_token: &str, address: &str) -> Option<Vec<Calendar>> {
    let list = Url::parse(CALENDAR_LIST).expect("the URL of the list is valid");
    pages(http, access_token, &list, &[])?
        .iter()
        .flat_map(items)
        .filter(|calendar| calendar["selected"] == true)
        .map(|calendar| {
            let name = calendar["summaryOverride"]
                .as_str()
                .or(calendar["summary"].as_str())?;
            let id = calendar["id"].as_str()?;
            let events = events(http, access_token, address, id)?;
            Some(Calendar {
                id: id.into(),
                name: name.into(),
                events,
            })
        })
        .collect()
}

/// The events of the calendar that have not ended.
fn events(
    http: &Client,
    access_token: &str,
    address: &str,
    calendar_id: &str,
) -> Option<Vec<Event>> {
    let mut url = Url::parse(CALENDARS).expect("the URL of the calendars is valid");
    url.path_segments_mut()
        .expect("the URL has a path")
        .extend([calendar_id, "events"]);
    let now = DateTime::<Utc>::from(SystemTime::now()).to_rfc3339_opts(SecondsFormat::Secs, true);
    let parameters = [
        // Each occurrence of a recurring event is an event.
        ("singleEvents", "true"),
        ("timeMin", &now),
        // The longest page.
        ("maxResults", "2500"),
        (
            "fields",
            "nextPageToken,defaultReminders,items(summary,start,end,status,eventType,htmlLink,\
             reminders,attendees(email,self,responseStatus))",
        ),
    ];
    pages(http, access_token, &url, &parameters)?
        .iter()
        .flat_map(|page| items(page).iter().map(move |event| (page, event)))
        .map(|(page, item)| {
            // On the calendar of the account, the user can be invited at another
            // of their addresses.
            let own_calendar = calendar_id == address;
            let answer = item["attendees"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|guest| guest["email"] == address || own_calendar && guest["self"] == true)
                .map(answer);
            event(item, answer, &page["defaultReminders"], address)
        })
        .collect()
}

/// All the pages of a list, or `None` when a request fails.
fn pages(
    http: &Client,
    access_token: &str,
    url: &Url,
    parameters: &[(&str, &str)],
) -> Option<Vec<Value>> {
    let mut pages = vec![get(http, access_token, url.clone(), parameters)?];
    while let Some(token) = pages.last().and_then(|page| page["nextPageToken"].as_str()) {
        let parameters = [parameters, &[("pageToken", token)]].concat();
        let page = get(http, access_token, url.clone(), &parameters)?;
        pages.push(page);
    }
    Some(pages)
}

fn items(page: &Value) -> &[Value] {
    page["items"].as_array().map_or(&[], Vec::as_slice)
}

fn answer(guest: &Value) -> Answer {
    match guest["responseStatus"].as_str() {
        Some("accepted") => Answer::Accepted,
        Some("tentative") => Answer::Tentative,
        Some("declined") => Answer::Declined,
        _ => Answer::NotAnswered,
    }
}

fn event(
    item: &Value,
    answer: Option<Answer>,
    default_reminders: &Value,
    address: &str,
) -> Option<Event> {
    // An all-day event has dates in place of its times.
    let when = if item["start"]["date"].is_string() {
        When::AllDay {
            start: date(&item["start"])?,
            end: date(&item["end"])?,
        }
    } else {
        When::Timed(Period {
            start: time(&item["start"])?,
            end: time(&item["end"])?,
        })
    };
    let reminders = if item["reminders"]["useDefault"] == true {
        default_reminders
    } else {
        &item["reminders"]["overrides"]
    };
    Some(Event {
        title: item["summary"].as_str().map(Into::into),
        when,
        status: match item["status"].as_str() {
            Some("tentative") => Status::Tentative,
            Some("cancelled") => Status::Cancelled,
            _ => Status::Confirmed,
        },
        answer,
        kind: match item["eventType"].as_str() {
            Some("default") | None => Kind::Meeting,
            Some("workingLocation") => Kind::WorkingLocation,
            Some("outOfOffice") => Kind::OutOfOffice,
            Some("focusTime") => Kind::FocusTime,
            Some(_) => Kind::Other,
        },
        reminders: reminders
            .as_array()
            .into_iter()
            .flatten()
            // The other ones are sent by email.
            .filter(|reminder| reminder["method"] == "popup")
            .filter_map(|reminder| reminder["minutes"].as_u64())
            .map(|minutes| Duration::from_secs(minutes * 60))
            .collect(),
        link: link(item["htmlLink"].as_str()?, address)?,
    })
}

fn date(value: &Value) -> Option<NaiveDate> {
    value["date"].as_str()?.parse().ok()
}

fn time(value: &Value) -> Option<SystemTime> {
    let time = DateTime::parse_from_rfc3339(value["dateTime"].as_str()?).ok()?;
    Some(time.into())
}

/// The URL of the event in the web calendar, in its account.
fn link(link: &str, address: &str) -> Option<String> {
    let mut link = Url::parse(link).ok()?;
    link.query_pairs_mut().append_pair("authuser", address);
    Some(link.into())
}
