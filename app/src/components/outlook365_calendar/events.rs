//! Calendar request: the user's events of the next 7 days, from the default
//! calendar, filtered as spec OTC says.

use windows::Data::Json::{JsonObject, JsonValueType};
use windows::core::HSTRING;

use crate::microsoft365::graph::{Client, GraphError, bool_or_false, string_or_empty};
use crate::microsoft365::time::{self, DAY};

/// Events kept after filtering: 3 are displayed, the others serve the
/// collapsed indicator when events overlap.
pub const KEPT: usize = 10;
const DAYS: u64 = 7;

#[derive(Clone, Debug)]
pub struct Event {
    pub subject: String,
    pub location: String,
    /// UTC ticks.
    pub start: u64,
    pub end: u64,
    pub web_link: String,
}

/// Blocks for the duration of the request.
pub fn fetch(client: &Client, token: &str) -> Result<Vec<Event>, GraphError> {
    let now = time::now();
    let path = format!(
        "/v1.0/me/calendarView?startDateTime={}&endDateTime={}&$orderby=start/dateTime&$top=50\
         &$select=subject,start,end,location,isAllDay,isCancelled,responseStatus,webLink",
        time::iso(&time::system(now)),
        time::iso(&time::system(now + DAYS * DAY)),
    );
    parse(&client.get(&path, token)?)
}

pub fn parse(text: &str) -> Result<Vec<Event>, GraphError> {
    let root = JsonObject::Parse(&HSTRING::from(text))?;
    let values = root.GetNamedArray(&HSTRING::from("value"))?;
    let mut events = Vec::new();
    for index in 0..values.Size()? {
        let item = values.GetObjectAt(index)?;
        if bool_or_false(&item, "isAllDay") || bool_or_false(&item, "isCancelled") {
            continue;
        }
        let response = item
            .GetNamedObject(&HSTRING::from("responseStatus"))
            .map(|status| string_or_empty(&status, "response"))
            .unwrap_or_default();
        if response == "declined" {
            continue;
        }
        let (Some(start), Some(end)) = (date(&item, "start"), date(&item, "end")) else {
            return Err(GraphError::Parse("event date".into()));
        };
        let location = match item.GetNamedValue(&HSTRING::from("location")) {
            Ok(value) if value.ValueType().ok() == Some(JsonValueType::Object) => {
                value.GetObject().map(|o| string_or_empty(&o, "displayName")).unwrap_or_default()
            }
            _ => String::new(),
        };
        events.push(Event {
            subject: string_or_empty(&item, "subject"),
            location: location.trim().to_string(),
            start,
            end,
            web_link: string_or_empty(&item, "webLink"),
        });
    }
    // Stable: events starting at the same time keep the calendar's order.
    events.sort_by_key(|event| event.start);
    events.truncate(KEPT);
    Ok(events)
}

/// `{"dateTime": "2026-12-04T09:00:00.0000000", "timeZone": "UTC"}` → ticks.
fn date(item: &JsonObject, name: &str) -> Option<u64> {
    let object = item.GetNamedObject(&HSTRING::from(name)).ok()?;
    time::ticks(&time::parse_utc(&string_or_empty(&object, "dateTime"))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_fixed_data_set() {
        // SKL AC52: an event in progress first, then events with long titles and a location.
        use crate::fixed_data::answers::{TEST_LAUNCH_TICKS, test_body};
        let events = parse(&test_body("GET", "/v1.0/me/calendarView", "", "")).unwrap();
        assert_eq!(events.len(), KEPT);
        assert!(events[0].start <= TEST_LAUNCH_TICKS && TEST_LAUNCH_TICKS < events[0].end);
        assert!(events[1..].iter().all(|event| event.start > TEST_LAUNCH_TICKS));
        assert!(events.iter().all(|event| event.subject.len() == 100 && event.location.len() == 60));
    }

    #[test]
    fn filters_and_sorts_events() {
        // OTC AC3, AC5; CAL AC3: all-day, cancelled and declined events left out, sorted by start.
        let json = r#"{"value":[
            {"subject":"Later","start":{"dateTime":"2026-12-04T15:00:00.0000000","timeZone":"UTC"},
             "end":{"dateTime":"2026-12-04T16:00:00.0000000","timeZone":"UTC"},
             "location":{"displayName":" Room 1 "},"isAllDay":false,"isCancelled":false,
             "responseStatus":{"response":"tentativelyAccepted"},"webLink":"https://outlook.office365.com/a"},
            {"subject":"All day","start":{"dateTime":"2026-12-04T00:00:00.0000000","timeZone":"UTC"},
             "end":{"dateTime":"2026-12-05T00:00:00.0000000","timeZone":"UTC"},"isAllDay":true,
             "isCancelled":false,"responseStatus":{"response":"organizer"}},
            {"subject":"Cancelled","start":{"dateTime":"2026-12-04T10:00:00.0000000","timeZone":"UTC"},
             "end":{"dateTime":"2026-12-04T11:00:00.0000000","timeZone":"UTC"},"isAllDay":false,
             "isCancelled":true,"responseStatus":{"response":"accepted"}},
            {"subject":"Declined","start":{"dateTime":"2026-12-04T10:00:00.0000000","timeZone":"UTC"},
             "end":{"dateTime":"2026-12-04T11:00:00.0000000","timeZone":"UTC"},"isAllDay":false,
             "isCancelled":false,"responseStatus":{"response":"declined"}},
            {"subject":"First","start":{"dateTime":"2026-12-04T09:00:00.0000000","timeZone":"UTC"},
             "end":{"dateTime":"2026-12-04T09:30:00.0000000","timeZone":"UTC"},"location":null,
             "isAllDay":false,"isCancelled":false,"responseStatus":{"response":"none"}}
        ]}"#;
        let events = parse(json).unwrap();
        let subjects: Vec<&str> = events.iter().map(|e| e.subject.as_str()).collect();
        assert_eq!(subjects, ["First", "Later"]);
        assert_eq!(events[0].location, "");
        assert_eq!(events[1].location, "Room 1");
        assert_eq!(events[0].end - events[0].start, 30 * time::MINUTE);
    }
}
