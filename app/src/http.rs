//! HTTPS over WinHTTP for any host, shared by GitLab (spec GLB, design D6)
//! and GitHub (spec GHB, design D6): one session, one connection per host and
//! port, kept by the worker so that TLS connections are reused. The session's
//! user agent is the `User-Agent` header GitHub requires.
//!
//! Self-contained: also compiled by the probes in `examples/`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::fmt;

use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

const TIMEOUT_MS: i32 = 15_000;

#[derive(Debug)]
pub enum HttpError {
    /// Not an `https://` URL.
    Url,
    /// No connection, DNS, TLS or timeout.
    Network(windows::core::Error),
    /// The body is not UTF-8.
    Encoding,
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Url => f.write_str("not an https URL"),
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

/// `https://host[:port]/path?query` split for WinHTTP.
#[derive(Debug, PartialEq)]
pub struct Target<'a> {
    pub host: &'a str,
    pub port: u16,
    /// Starts with `/`.
    pub path: String,
}

pub fn split(url: &str) -> Option<Target<'_>> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (authority, 443),
    };
    if host.is_empty() {
        return None;
    }
    let path = path.split('#').next().unwrap_or_default();
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Some(Target { host, port, path })
}

pub struct Client {
    /// Dropped before the session.
    connections: RefCell<HashMap<(String, u16), Handle>>,
    session: Handle,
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
            Ok(Self { connections: RefCell::new(HashMap::new()), session })
        }
    }

    /// `GET`, with a bearer token when given. Blocks for the duration of the request.
    pub fn get(&self, url: &str, token: Option<&str>) -> Result<Response, HttpError> {
        let mut headers = String::from("Accept: application/json\r\n");
        if let Some(token) = token {
            headers.push_str(&format!("Authorization: Bearer {token}\r\n"));
        }
        self.request(url, w!("GET"), &headers, &[])
    }

    /// `POST` of an `application/x-www-form-urlencoded` body.
    pub fn post_form(&self, url: &str, body: &str) -> Result<Response, HttpError> {
        let headers = "Content-Type: application/x-www-form-urlencoded\r\nAccept: application/json\r\n";
        self.request(url, w!("POST"), headers, body.as_bytes())
    }

    /// `POST` of a JSON body with a bearer token.
    pub fn post_json(&self, url: &str, token: &str, body: &str) -> Result<Response, HttpError> {
        let headers =
            format!("Content-Type: application/json\r\nAccept: application/json\r\nAuthorization: Bearer {token}\r\n");
        self.request(url, w!("POST"), &headers, body.as_bytes())
    }

    fn request(&self, url: &str, method: PCWSTR, headers: &str, body: &[u8]) -> Result<Response, HttpError> {
        let target = split(url).ok_or(HttpError::Url)?;
        let key = (target.host.to_ascii_lowercase(), target.port);
        let mut connections = self.connections.borrow_mut();
        let connection = match connections.entry(key) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let handle = unsafe {
                    // Spec SKL, fixed-data mode: the local server instead.
                    let (host, port) = crate::fixed_data::connect_target(target.host, target.port);
                    Handle::new(WinHttpConnect(self.session.0, &HSTRING::from(host), port, 0))?
                };
                entry.insert(handle)
            }
        };
        unsafe {
            let request = Handle::new(WinHttpOpenRequest(
                connection.0,
                method,
                &HSTRING::from(target.path.as_str()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            crate::fixed_data::accept_local_certificate(request.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_https_urls() {
        assert_eq!(
            split("https://gitlab.com/api/graphql"),
            Some(Target { host: "gitlab.com", port: 443, path: "/api/graphql".into() })
        );
        assert_eq!(
            split("https://git.example.com:8443/gitlab/oauth/token?x=1#frag"),
            Some(Target { host: "git.example.com", port: 8443, path: "/gitlab/oauth/token?x=1".into() })
        );
        assert_eq!(split("https://gitlab.com"), Some(Target { host: "gitlab.com", port: 443, path: "/".into() }));
        assert_eq!(split("http://gitlab.com/"), None);
        assert_eq!(split("https://user@gitlab.com/"), None);
        assert_eq!(split("https://:443/"), None);
        assert_eq!(split("https://gitlab.com:abc/"), None);
    }
}
