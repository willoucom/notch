//! Gmail requests of one account (spec GML, design "Gmail requests"): the
//! Inbox unread counter, the ids of the latest unread messages, then the
//! headers of the messages not known from the previous check.

use windows::Data::Json::{JsonArray, JsonObject};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::FileTimeToSystemTime;
use windows::core::HSTRING;

use crate::google::http::{Client, Host};
use crate::google::worker::FetchError;

const BASE: &str = "/gmail/v1/users/me";
const MAX_MESSAGES: usize = 5;
/// 100 ns ticks between 1601-01-01 (`FILETIME`) and 1970-01-01 (`internalDate`).
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

#[derive(Clone, Debug)]
pub struct Message {
    pub id: String,
    pub sender: String,
    pub subject: String,
    /// UTC.
    pub received: SYSTEMTIME,
}

#[derive(Clone, Debug)]
pub struct Inbox {
    pub unread: u32,
    /// Newest first, at most `MAX_MESSAGES`.
    pub latest: Vec<Message>,
}

/// Blocks for the duration of the requests.
pub fn fetch(client: &Client, token: &str, previous: Option<&Inbox>) -> Result<Inbox, FetchError> {
    let label = get(client, token, "/labels/INBOX")?;
    let unread = label.GetNamedNumber(&HSTRING::from("messagesUnread")).map_err(|_| unexpected())? as u32;
    let list = get(client, token, &format!("/messages?labelIds=INBOX&labelIds=UNREAD&maxResults={MAX_MESSAGES}"))?;
    let mut latest = Vec::new();
    for id in ids(&list) {
        let known = previous.and_then(|inbox| inbox.latest.iter().find(|message| message.id == id));
        let message = match known {
            Some(message) => message.clone(),
            None => {
                let path =
                    format!("/messages/{id}?format=metadata&metadataHeaders=From&metadataHeaders=Subject");
                parse_message(&get(client, token, &path)?).ok_or_else(unexpected)?
            }
        };
        latest.push(message);
    }
    Ok(Inbox { unread, latest })
}

fn get(client: &Client, token: &str, path: &str) -> Result<JsonObject, FetchError> {
    let response = client
        .get(Host::Gmail, &format!("{BASE}{path}"), token)
        .map_err(|error| FetchError::Unavailable(error.to_string()))?;
    match response.status {
        200 => JsonObject::Parse(&HSTRING::from(&response.body)).map_err(|_| unexpected()),
        401 => Err(FetchError::Unauthorized),
        _ => Err(FetchError::Unavailable(response.cause())),
    }
}

/// An answer that is not what the request asks for (spec LOG, design D5).
fn unexpected() -> FetchError {
    FetchError::Unavailable("unexpected answer".into())
}

/// Ids of `messages.list`, in its order (newest first). No `messages` member
/// when the list is empty.
fn ids(list: &JsonObject) -> Vec<String> {
    let Ok(messages) = list.GetNamedArray(&HSTRING::from("messages")) else { return Vec::new() };
    objects(&messages).map(|message| string(&message, "id")).filter(|id| !id.is_empty()).take(MAX_MESSAGES).collect()
}

fn parse_message(json: &JsonObject) -> Option<Message> {
    let id = Some(string(json, "id")).filter(|id| !id.is_empty())?;
    let received = utc(string(json, "internalDate").parse().ok()?);
    let headers = json.GetNamedObject(&HSTRING::from("payload")).ok()?.GetNamedArray(&HSTRING::from("headers")).ok()?;
    let header = |name: &str| {
        objects(&headers)
            .find(|header| string(header, "name").eq_ignore_ascii_case(name))
            .map(|header| string(&header, "value"))
            .unwrap_or_default()
    };
    Some(Message { id, sender: sender(&header("From")), subject: header("Subject"), received })
}

/// The display name of a `From` header, or its address when it has none.
fn sender(from: &str) -> String {
    match from.split_once('<') {
        Some((name, address)) => {
            let name = name.trim().trim_matches('"').trim();
            if name.is_empty() { address.trim_end_matches('>').trim().to_string() } else { name.to_string() }
        }
        None => from.trim().to_string(),
    }
}

/// UTC time of milliseconds since 1970-01-01.
fn utc(milliseconds: u64) -> SYSTEMTIME {
    let ticks = milliseconds * 10_000 + UNIX_EPOCH_TICKS;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut time = SYSTEMTIME::default();
    let _ = unsafe { FileTimeToSystemTime(&file, &mut time) };
    time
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
        // SKL AC52: 120 unread (`99+`), 5 listed messages longer than their row.
        use crate::fixed_data::answers::test_body;
        let label = json(&test_body("GET", &format!("{BASE}/labels/INBOX"), "", ""));
        assert_eq!(label.GetNamedNumber(&HSTRING::from("messagesUnread")).unwrap(), 120.0);
        let ids = ids(&json(&test_body("GET", &format!("{BASE}/messages"), "", "")));
        assert_eq!(ids.len(), MAX_MESSAGES);
        for id in ids {
            let message = parse_message(&json(&test_body("GET", &format!("{BASE}/messages/{id}"), "", ""))).unwrap();
            assert_eq!((message.sender.len(), message.subject.len()), (40, 120));
        }
    }

    fn json(text: &str) -> JsonObject {
        JsonObject::Parse(&HSTRING::from(text)).unwrap()
    }

    #[test]
    fn sender_name_or_address() {
        assert_eq!(sender("\"Ada Lovelace\" <ada@example.com>"), "Ada Lovelace");
        assert_eq!(sender("Ada Lovelace <ada@example.com>"), "Ada Lovelace");
        assert_eq!(sender("<ada@example.com>"), "ada@example.com");
        assert_eq!(sender("ada@example.com"), "ada@example.com");
    }

    #[test]
    fn internal_date_in_utc() {
        // 2026-12-04T09:05:33Z.
        let t = utc(1_796_375_133_000);
        assert_eq!((t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond), (2026, 12, 4, 9, 5, 33));
    }

    #[test]
    fn parses_metadata() {
        let message = parse_message(&json(
            r#"{"id":"18c","internalDate":"1796375133000","payload":{"headers":[
                {"name":"Subject","value":"Hello"},{"name":"from","value":"Ada <ada@example.com>"}]}}"#,
        ))
        .unwrap();
        assert_eq!((message.id.as_str(), message.sender.as_str(), message.subject.as_str()), ("18c", "Ada", "Hello"));
        assert_eq!(message.received.wHour, 9);
        assert!(parse_message(&json(r#"{"id":"18c","payload":{"headers":[]}}"#)).is_none());
    }

    #[test]
    fn list_ids() {
        assert_eq!(ids(&json(r#"{"messages":[{"id":"b","threadId":"t"},{"id":"a","threadId":"t"}]}"#)), ["b", "a"]);
        assert!(ids(&json(r#"{"resultSizeEstimate":0}"#)).is_empty());
    }
}
