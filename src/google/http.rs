//! HTTPS over WinHTTP for the Google endpoints: one session, one connection
//! per host, kept by the worker so that TLS connections are reused.

use std::ffi::c_void;
use std::fmt;

use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

const TIMEOUT_MS: i32 = 15_000;

#[derive(Clone, Copy)]
pub enum Host {
    /// `oauth2.googleapis.com`: tokens.
    OAuth,
    /// `gmail.googleapis.com`: the Gmail API.
    Gmail,
    /// `www.googleapis.com`: the Google Calendar API.
    Calendar,
}

#[derive(Debug)]
pub enum HttpError {
    /// No connection, DNS, TLS or timeout.
    Network(windows::core::Error),
    /// The body is not UTF-8.
    Encoding,
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(error) => write!(f, "network: {:#010x} {}", error.code().0, error.message()),
            Self::Encoding => f.write_str("response is not UTF-8"),
        }
    }
}

pub struct Response {
    pub status: u32,
    pub body: String,
}

/// WinHTTP handle closed on drop.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, HttpError> {
        if raw.is_null() { Err(HttpError::Network(windows::core::Error::from_thread())) } else { Ok(Self(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

pub struct Client {
    oauth: Handle,
    gmail: Handle,
    calendar: Handle,
    _session: Handle,
}

// SAFETY: WinHTTP handles can be used from any thread; the client is only
// used by one thread at a time.
unsafe impl Send for Client {}

impl Client {
    pub fn new() -> Result<Self, HttpError> {
        unsafe {
            let session = Handle::new(WinHttpOpen(
                w!("Notch/0.1"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS).map_err(HttpError::Network)?;
            let connect =
                |host: &str| Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0));
            let oauth = connect("oauth2.googleapis.com")?;
            let gmail = connect("gmail.googleapis.com")?;
            let calendar = connect("www.googleapis.com")?;
            Ok(Self { oauth, gmail, calendar, _session: session })
        }
    }

    /// `GET` with a bearer token. Blocks for the duration of the request.
    pub fn get(&self, host: Host, path: &str, token: &str) -> Result<Response, HttpError> {
        let headers = format!("Authorization: Bearer {token}\r\nAccept: application/json\r\n");
        self.request(host, w!("GET"), path, &headers, &[])
    }

    /// `POST` of an `application/x-www-form-urlencoded` body.
    pub fn post_form(&self, host: Host, path: &str, body: &str) -> Result<Response, HttpError> {
        let headers = "Content-Type: application/x-www-form-urlencoded\r\nAccept: application/json\r\n";
        self.request(host, w!("POST"), path, headers, body.as_bytes())
    }

    fn request(&self, host: Host, method: PCWSTR, path: &str, headers: &str, body: &[u8]) -> Result<Response, HttpError> {
        let connection = match host {
            Host::OAuth => &self.oauth,
            Host::Gmail => &self.gmail,
            Host::Calendar => &self.calendar,
        };
        unsafe {
            let request = Handle::new(WinHttpOpenRequest(
                connection.0,
                method,
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let headers: Vec<u16> = headers.encode_utf16().collect();
            let length = body.len() as u32;
            let data = if body.is_empty() { None } else { Some(body.as_ptr().cast()) };
            WinHttpSendRequest(request.0, Some(&headers), data, length, length, 0).map_err(HttpError::Network)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(HttpError::Network)?;

            let mut status = 0u32;
            let mut size = size_of::<u32>() as u32;
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&mut status as *mut u32).cast()),
                &mut size,
                std::ptr::null_mut(),
            )
            .map_err(HttpError::Network)?;

            let mut data = Vec::new();
            loop {
                let mut available = 0u32;
                WinHttpQueryDataAvailable(request.0, &mut available).map_err(HttpError::Network)?;
                if available == 0 {
                    break;
                }
                let start = data.len();
                data.resize(start + available as usize, 0);
                let mut read = 0u32;
                WinHttpReadData(request.0, data[start..].as_mut_ptr().cast(), available, &mut read)
                    .map_err(HttpError::Network)?;
                data.truncate(start + read as usize);
            }
            let body = String::from_utf8(data).map_err(|_| HttpError::Encoding)?;
            Ok(Response { status, body })
        }
    }
}
