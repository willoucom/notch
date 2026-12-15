//! Microsoft Graph over WinHTTP: one session and connection, shared by the
//! components on the worker thread (spec OTC, D6), JSON read with `Windows.Data.Json`.

use std::ffi::c_void;
use std::fmt;

use windows::Data::Json::{JsonObject, JsonValueType};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

const HOST: &str = "graph.microsoft.com";
const TIMEOUT_MS: i32 = 15_000;

#[derive(Debug)]
pub enum GraphError {
    /// 401: the token is no longer valid.
    Unauthorized,
    /// 429: retry after the given number of seconds, when known.
    Throttled(Option<u32>),
    /// Another status, with the error Graph gave, for the log (spec LOG, design D5).
    Status(u32, String),
    /// No connection, DNS, TLS or timeout.
    Network(windows::core::Error),
    Parse(String),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("HTTP 401"),
            // Without the delay: the same cause while throttling goes on (spec LOG, design D3).
            Self::Throttled(_) => f.write_str("HTTP 429 (throttled)"),
            Self::Status(status, said) if said.is_empty() => write!(f, "HTTP {status}"),
            Self::Status(status, said) => write!(f, "HTTP {status}: {said}"),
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
            // Spec SKL, fixed-data mode: the local server instead.
            let (host, port) = crate::fixed_data::connect_target(HOST, INTERNET_DEFAULT_HTTPS_PORT);
            let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
            Ok(Self { connection, _session: session })
        }
    }

    /// Blocks for the duration of the request (at most the WinHTTP timeouts).
    /// Dates in responses are UTC.
    pub fn get(&self, path: &str, token: &str) -> Result<String, GraphError> {
        self.request(w!("GET"), path, token, &[])
    }

    /// Blocks for the duration of the request (at most the WinHTTP timeouts).
    pub fn post(&self, path: &str, token: &str, body: &[u8]) -> Result<String, GraphError> {
        self.request(w!("POST"), path, token, body)
    }

    fn request(&self, method: PCWSTR, path: &str, token: &str, body: &[u8]) -> Result<String, GraphError> {
        unsafe {
            let request = Handle::new(WinHttpOpenRequest(
                self.connection.0,
                method,
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            crate::fixed_data::accept_local_certificate(request.0);
            let headers: Vec<u16> = format!(
                "Authorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json\r\nPrefer: outlook.timezone=\"UTC\"\r\n"
            )
            .encode_utf16()
            .collect();
            let length = body.len() as u32;
            let data = if body.is_empty() { None } else { Some(body.as_ptr().cast()) };
            WinHttpSendRequest(request.0, Some(&headers), data, length, length, 0).map_err(GraphError::Network)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(GraphError::Network)?;

            let status = query_number(&request, WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
            match status {
                200 => read_body(&request),
                401 => Err(GraphError::Unauthorized),
                429 => Err(GraphError::Throttled(query_number(&request, WINHTTP_QUERY_RETRY_AFTER))),
                other => Err(GraphError::Status(other, read_body(&request).map(|body| error_said(&body)).unwrap_or_default())),
            }
        }
    }
}

/// The `error.code` and `error.message` of a Graph error answer, on one line,
/// never the body as a whole (spec LOG, design D5).
pub fn error_said(body: &str) -> String {
    let Ok(error) = JsonObject::Parse(&HSTRING::from(body)).and_then(|json| json.GetNamedObject(&HSTRING::from("error")))
    else {
        return String::new();
    };
    let said: Vec<String> =
        [string_or_empty(&error, "code"), string_or_empty(&error, "message")].into_iter().filter(|s| !s.is_empty()).collect();
    said.join(": ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn read_body(request: &Handle) -> Result<String, GraphError> {
    let mut data = Vec::new();
    loop {
        let mut available = 0u32;
        unsafe { WinHttpQueryDataAvailable(request.0, &mut available) }.map_err(GraphError::Network)?;
        if available == 0 {
            break;
        }
        let start = data.len();
        data.resize(start + available as usize, 0);
        let mut read = 0u32;
        unsafe { WinHttpReadData(request.0, data[start..].as_mut_ptr().cast(), available, &mut read) }
            .map_err(GraphError::Network)?;
        data.truncate(start + read as usize);
    }
    String::from_utf8(data).map_err(|e| GraphError::Parse(e.to_string()))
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

/// String member, or empty when missing or `null`.
pub fn string_or_empty(object: &JsonObject, name: &str) -> String {
    let name = HSTRING::from(name);
    match object.GetNamedValue(&name) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::String) => {
            value.GetString().map(|s| s.to_string()).unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// Boolean member, false when missing or `null`.
pub fn bool_or_false(object: &JsonObject, name: &str) -> bool {
    object.GetNamedBoolean(&HSTRING::from(name)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cause_names_what_graph_said() {
        // LOG AC10: Graph's error code and message on one line, never the body.
        let body = r#"{"error":{"code":"ErrorAccessDenied","message":"Access is denied.\r\nCheck credentials.","innerError":{"request-id":"x"}}}"#;
        assert_eq!(GraphError::Status(403, error_said(body)).to_string(), "HTTP 403: ErrorAccessDenied: Access is denied. Check credentials.");
        assert_eq!(GraphError::Status(502, error_said("<html>subject</html>")).to_string(), "HTTP 502");
        // LOG AC6: a kept sign-in Graph no longer accepts.
        assert_eq!(GraphError::Unauthorized.to_string(), "HTTP 401");
    }
}
