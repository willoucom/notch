//! Google Calendar request of one account (spec GCL, design "Calendar
//! request"): the events of the next 7 days of the primary calendar,
//! filtered as design D4 says.

use windows::Data::Json::{JsonArray, JsonObject};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime};
use windows::core::HSTRING;

use crate::google::http::{Client, Host};
use crate::google::worker::FetchError;

/// Events kept after filtering: 3 are displayed, the others serve the
/// collapsed indicator when events overlap.
const KEPT: usize = 10;
const MINUTE: u64 = 60 * 10_000_000;
const DAY: u64 = 24 * 60 * MINUTE;
const DAYS: u64 = 7;
/// Event types that are not meetings (spec GCL, "Account and access").
const LEFT_OUT: [&str; 3] = ["workingLocation", "outOfOffice", "focusTime"];

#[derive(Clone, Debug)]
pub struct Event {
    pub subject: String,
    pub location: String,
    /// UTC `FILETIME` ticks.
    pub start: u64,
    pub end: u64,
    /// Opens in the browser's active account: the component builds the link
    /// of its own account from it (`google::event_link`).
    pub html_link: String,
}

/// Blocks for the duration of the request.
pub fn fetch(client: &Client, token: &str, _previous: Option<&Vec<Event>>) -> Result<Vec<Event>, FetchError> {
    let now = now();
    let path = format!(
        "/calendar/v3/calendars/primary/events?timeMin={}&timeMax={}&singleEvents=true&orderBy=startTime&maxResults=50&timeZone=UTC",
        iso(now),
        iso(now + DAYS * DAY),
    );
    let response = client.get(Host::Calendar, &path, token).map_err(|error| FetchError::Unavailable(error.to_string()))?;
    match response.status {
        200 => parse(&response.body).ok_or_else(|| FetchError::Unavailable("unexpected answer".into())),
        401 => Err(FetchError::Unauthorized),
        // The status and Google's error message (spec LOG, design D5).
        _ => Err(FetchError::Unavailable(response.cause())),
    }
}

fn parse(text: &str) -> Option<Vec<Event>> {
    let root = JsonObject::Parse(&HSTRING::from(text)).ok()?;
    // No `items` member when the calendar has no event.
    let Ok(items) = root.GetNamedArray(&HSTRING::from("items")) else { return Some(Vec::new()) };
    let mut events: Vec<Event> = objects(&items).filter_map(|item| event(&item)).collect();
    // Stable: events starting at the same time keep the calendar's order.
    events.sort_by_key(|event| event.start);
    events.truncate(KEPT);
    Some(events)
}

/// The event, or `None` when it is left out (design D4) or has no time.
fn event(item: &JsonObject) -> Option<Event> {
    if string(item, "status") == "cancelled" || LEFT_OUT.contains(&string(item, "eventType").as_str()) {
        return None;
    }
    let declined = item.GetNamedArray(&HSTRING::from("attendees")).is_ok_and(|attendees| {
        objects(&attendees).any(|attendee| {
            attendee.GetNamedBoolean(&HSTRING::from("self")).unwrap_or(false)
                && string(&attendee, "responseStatus") == "declined"
        })
    });
    if declined {
        return None;
    }
    // An all-day event has `date` instead of `dateTime`.
    let time = |name: &str| item.GetNamedObject(&HSTRING::from(name)).ok().and_then(|o| rfc3339(&string(&o, "dateTime")));
    Some(Event {
        subject: string(item, "summary"),
        location: string(item, "location").trim().to_string(),
        start: time("start")?,
        end: time("end")?,
        html_link: string(item, "htmlLink"),
    })
}

/// UTC ticks of an RFC 3339 time: `2026-12-08T20:00:00Z`,
/// `2026-12-08T21:00:00.000+01:00`.
fn rfc3339(text: &str) -> Option<u64> {
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<u16>().ok();
    if text.get(4..5)? != "-" || text.get(10..11)? != "T" {
        return None;
    }
    let local = SYSTEMTIME {
        wYear: number(0..4)?,
        wMonth: number(5..7)?,
        wDay: number(8..10)?,
        wHour: number(11..13)?,
        wMinute: number(14..16)?,
        wSecond: number(17..19)?,
        ..Default::default()
    };
    let mut file = FILETIME::default();
    unsafe { SystemTimeToFileTime(&local, &mut file) }.ok()?;
    let ticks = (u64::from(file.dwHighDateTime) << 32) | u64::from(file.dwLowDateTime);
    // Fractional seconds are dropped, then the offset.
    let zone = text.get(19..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone {
        "Z" | "z" => return Some(ticks),
        _ => {
            let sign = match zone.get(0..1)? {
                "+" => 1i64,
                "-" => -1,
                _ => return None,
            };
            let hours: i64 = zone.get(1..3)?.parse().ok()?;
            let minutes: i64 = zone.get(4..6)?.parse().ok()?;
            sign * (hours * 60 + minutes) * MINUTE as i64
        }
    };
    // Local time = UTC + offset.
    u64::try_from(ticks as i64 - offset).ok()
}

fn now() -> u64 {
    let time = unsafe { GetSystemTimeAsFileTime() };
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// `2026-12-08T10:15:00Z`.
fn iso(ticks: u64) -> String {
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut t = SYSTEMTIME::default();
    let _ = unsafe { FileTimeToSystemTime(&file, &mut t) };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

fn objects(array: &JsonArray) -> impl Iterator<Item = JsonObject> + '_ {
    (0..array.Size().unwrap_or(0)).filter_map(|index| array.GetObjectAt(index).ok())
}

fn string(object: &JsonObject, name: &str) -> String {
    object.GetNamedString(&HSTRING::from(name)).map(|value| value.to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_fixed_data_set() {
        // SKL AC52: an event in progress first, then events with long titles and a location.
        use crate::fixed_data::answers::{TEST_LAUNCH_TICKS, test_body};
        let events = parse(&test_body("GET", "/calendar/v3/calendars/primary/events", "", "")).unwrap();
        assert_eq!(events.len(), KEPT);
        assert!(events[0].start <= TEST_LAUNCH_TICKS && TEST_LAUNCH_TICKS < events[0].end);
        assert!(events[1..].iter().all(|event| event.start > TEST_LAUNCH_TICKS));
        assert!(events.iter().all(|event| event.subject.len() == 100 && event.location.len() == 60));
    }

    fn item(summary: &str, fields: &str) -> String {
        format!(
            r#"{{"summary":"{summary}","start":{{"dateTime":"2026-12-08T09:00:00Z"}},"end":{{"dateTime":"2026-12-08T09:30:00Z"}},
               "htmlLink":"https://www.google.com/calendar/event?eid=x"{fields}}}"#
        )
    }

    fn subjects(items: &[String]) -> Vec<String> {
        parse(&format!(r#"{{"items":[{}]}}"#, items.join(","))).unwrap().into_iter().map(|e| e.subject).collect()
    }

    #[test]
    fn filters_events() {
        let all_day = r#"{"summary":"All day","start":{"date":"2026-12-08"},"end":{"date":"2026-12-09"}}"#.to_string();
        let items = [
            item("Kept", r#","eventType":"default","location":" Room 1 ""#),
            item("Gmail", r#","eventType":"fromGmail""#),
            all_day,
            item("Cancelled", r#","status":"cancelled""#),
            item(
                "Declined",
                r#","attendees":[{"email":"b@x","responseStatus":"accepted"},{"self":true,"responseStatus":"declined"}]"#,
            ),
            item("Tentative", r#","attendees":[{"self":true,"responseStatus":"tentative"}]"#),
            // GCL AC19.
            item("Working location", r#","eventType":"workingLocation""#),
            item("Out of office", r#","eventType":"outOfOffice""#),
            item("Focus time", r#","eventType":"focusTime""#),
        ];
        // CAL AC3: all-day, cancelled and declined left out; tentative kept.
        assert_eq!(subjects(&items), ["Kept", "Gmail", "Tentative"]);
        let kept = parse(&format!(r#"{{"items":[{}]}}"#, items[0])).unwrap();
        assert_eq!(kept[0].location, "Room 1");
        assert_eq!(kept[0].end - kept[0].start, 30 * MINUTE);
    }

    #[test]
    fn no_items() {
        assert!(parse(r#"{"kind":"calendar#events"}"#).unwrap().is_empty());
    }

    #[test]
    fn rfc3339_times() {
        let utc = rfc3339("2026-12-08T20:00:00Z").unwrap();
        assert_eq!(rfc3339("2026-12-08T21:00:00+01:00"), Some(utc));
        assert_eq!(rfc3339("2026-12-08T15:00:00.000-05:00"), Some(utc));
        assert_eq!(rfc3339("2026-12-08T20:00:00.5Z"), Some(utc));
        assert_eq!(rfc3339("2026-12-08"), None);
        assert_eq!(rfc3339(""), None);
    }
}
