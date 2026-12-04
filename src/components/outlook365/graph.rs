//! Microsoft Graph Inbox request: one `$batch` call over WinHTTP returning the
//! unread counter and the 5 latest unread messages, parsed with `Windows.Data.Json`.
//!
//! Self-contained (no `crate::` imports): also compiled by `examples/outlook365_probe.rs`.

use std::ffi::c_void;
use std::fmt;

use windows::Data::Json::{JsonObject, JsonValueType};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

const HOST: &str = "graph.microsoft.com";
const BATCH_PATH: &str = "/v1.0/$batch";
const TIMEOUT_MS: i32 = 15_000;
pub const MAX_MESSAGES: usize = 5;

/// `$filter` and `$orderby` must name `receivedDateTime` in the same order,
/// otherwise Graph rejects the query as inefficient.
const BATCH_BODY: &str = concat!(
    r#"{"requests":["#,
    r#"{"id":"count","method":"GET","url":"/me/mailFolders/inbox?$select=unreadItemCount"},"#,
    r#"{"id":"latest","method":"GET","url":"/me/mailFolders/inbox/messages"#,
    r#"?$filter=receivedDateTime%20ge%201900-01-01T00:00:00Z%20and%20isRead%20eq%20false"#,
    r#"&$orderby=receivedDateTime%20desc&$top=5&$select=id,subject,from,receivedDateTime,webLink"}"#,
    r#"]}"#
);

#[derive(Clone, Debug)]
pub struct Message {
    pub id: String,
    pub sender: String,
    pub subject: String,
    /// UTC.
    pub received: SYSTEMTIME,
    pub web_link: String,
}

#[derive(Clone, Debug)]
pub struct Inbox {
    pub unread: u32,
    /// Newest first, at most `MAX_MESSAGES`.
    pub latest: Vec<Message>,
}

#[derive(Debug)]
pub enum GraphError {
    /// 401: the token is no longer valid.
    Unauthorized,
    /// 429: retry after the given number of seconds, when known.
    Throttled(Option<u32>),
    Status(u32),
    /// No connection, DNS, TLS or timeout.
    Network(windows::core::Error),
    Parse(String),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("HTTP 401"),
            Self::Throttled(after) => write!(f, "HTTP 429 (retry after {after:?} s)"),
            Self::Status(status) => write!(f, "HTTP {status}"),
            Self::Network(error) => write!(f, "network: {:#010x} {}", error.code().0, error.message()),
            Self::Parse(message) => write!(f, "parse: {message}"),
        }
    }
}

impl From<windows::core::Error> for GraphError {
    fn from(error: windows::core::Error) -> Self {
        Self::Parse(format!("{:#010x} {}", error.code().0, error.message()))
    }
}

/// WinHTTP handle closed on drop.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, GraphError> {
        if raw.is_null() {
            Err(GraphError::Network(windows::core::Error::from_thread()))
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// Session and connection kept for the worker's lifetime, so the TLS
/// connection is reused between checks.
pub struct Client {
    connection: Handle,
    _session: Handle,
}

// SAFETY: WinHTTP handles can be used from any thread; the client is only
// used by one thread at a time.
unsafe impl Send for Client {}

impl Client {
    pub fn new() -> Result<Self, GraphError> {
        unsafe {
            let session = Handle::new(WinHttpOpen(
                w!("Notch/0.1"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS).map_err(GraphError::Network)?;
            let connection =
                Handle::new(WinHttpConnect(session.0, &HSTRING::from(HOST), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
            Ok(Self { connection, _session: session })
        }
    }

    /// Blocks for the duration of the request (at most the WinHTTP timeouts).
    pub fn inbox(&self, token: &str) -> Result<Inbox, GraphError> {
        let body = self.post(BATCH_PATH, token, BATCH_BODY.as_bytes())?;
        parse_batch(&body)
    }

    fn post(&self, path: &str, token: &str, body: &[u8]) -> Result<String, GraphError> {
        unsafe {
            let request = Handle::new(WinHttpOpenRequest(
                self.connection.0,
                w!("POST"),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let headers: Vec<u16> =
                format!("Authorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json\r\n")
                    .encode_utf16()
                    .collect();
            let length = body.len() as u32;
            WinHttpSendRequest(request.0, Some(&headers), Some(body.as_ptr().cast()), length, length, 0)
                .map_err(GraphError::Network)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(GraphError::Network)?;

            let status = query_number(&request, WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
            match status {
                200 => {}
                401 => return Err(GraphError::Unauthorized),
                429 => return Err(GraphError::Throttled(query_number(&request, WINHTTP_QUERY_RETRY_AFTER))),
                other => return Err(GraphError::Status(other)),
            }

            let mut data = Vec::new();
            loop {
                let mut available = 0u32;
                WinHttpQueryDataAvailable(request.0, &mut available).map_err(GraphError::Network)?;
                if available == 0 {
                    break;
                }
                let start = data.len();
                data.resize(start + available as usize, 0);
                let mut read = 0u32;
                WinHttpReadData(request.0, data[start..].as_mut_ptr().cast(), available, &mut read)
                    .map_err(GraphError::Network)?;
                data.truncate(start + read as usize);
            }
            String::from_utf8(data).map_err(|e| GraphError::Parse(e.to_string()))
        }
    }
}

fn query_number(request: &Handle, info: u32) -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            info | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut value as *mut u32).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .ok()?;
    }
    Some(value)
}

fn parse_batch(text: &str) -> Result<Inbox, GraphError> {
    let root = JsonObject::Parse(&HSTRING::from(text))?;
    let responses = root.GetNamedArray(&HSTRING::from("responses"))?;
    let mut unread = None;
    let mut latest = None;
    for index in 0..responses.Size()? {
        let response = responses.GetObjectAt(index)?;
        let status = response.GetNamedNumber(&HSTRING::from("status"))? as u32;
        match status {
            200 => {}
            401 => return Err(GraphError::Unauthorized),
            429 => return Err(GraphError::Throttled(None)),
            other => return Err(GraphError::Status(other)),
        }
        let body = response.GetNamedObject(&HSTRING::from("body"))?;
        match response.GetNamedString(&HSTRING::from("id"))?.to_string().as_str() {
            "count" => unread = Some(body.GetNamedNumber(&HSTRING::from("unreadItemCount"))? as u32),
            "latest" => latest = Some(parse_messages(&body)?),
            _ => {}
        }
    }
    match (unread, latest) {
        (Some(unread), Some(latest)) => Ok(Inbox { unread, latest }),
        _ => Err(GraphError::Parse("missing batch response".into())),
    }
}

fn parse_messages(body: &JsonObject) -> Result<Vec<Message>, GraphError> {
    let values = body.GetNamedArray(&HSTRING::from("value"))?;
    let mut messages = Vec::new();
    for index in 0..values.Size()?.min(MAX_MESSAGES as u32) {
        let item = values.GetObjectAt(index)?;
        let sender = item
            .GetNamedObject(&HSTRING::from("from"))
            .and_then(|from| from.GetNamedObject(&HSTRING::from("emailAddress")))
            .map(|address| {
                let name = string_or_empty(&address, "name");
                if name.is_empty() { string_or_empty(&address, "address") } else { name }
            })
            .unwrap_or_default();
        let received = string_or_empty(&item, "receivedDateTime");
        messages.push(Message {
            id: string_or_empty(&item, "id"),
            sender,
            subject: string_or_empty(&item, "subject"),
            received: parse_utc(&received).ok_or_else(|| GraphError::Parse(format!("date {received}")))?,
            web_link: string_or_empty(&item, "webLink"),
        });
    }
    Ok(messages)
}

/// String member, or empty when missing or `null`.
fn string_or_empty(object: &JsonObject, name: &str) -> String {
    let name = HSTRING::from(name);
    match object.GetNamedValue(&name) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::String) => {
            value.GetString().map(|s| s.to_string()).unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// `2026-12-04T10:15:00Z` (Graph always returns UTC with a `Z`).
fn parse_utc(text: &str) -> Option<SYSTEMTIME> {
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<u16>().ok();
    Some(SYSTEMTIME {
        wYear: number(0..4)?,
        wMonth: number(5..7)?,
        wDay: number(8..10)?,
        wHour: number(11..13)?,
        wMinute: number(14..16)?,
        wSecond: number(17..19)?,
        wMilliseconds: 0,
        wDayOfWeek: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_utc;

    #[test]
    fn parses_graph_dates() {
        let t = parse_utc("2026-12-04T09:05:33Z").unwrap();
        assert_eq!((t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond), (2026, 12, 4, 9, 5, 33));
        assert!(parse_utc("garbage").is_none());
    }
}
