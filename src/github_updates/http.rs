//! HTTPS to `github.com` over WinHTTP (spec UPD, design D3): opened for one
//! check or one download, closed right after.

use std::ffi::c_void;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const TIMEOUT_MS: i32 = 30_000;
/// In UTF-16 units; a `Location` of a release tag is far shorter.
const LOCATION_CAPACITY: usize = 2048;

/// WinHTTP handle closed on drop.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() { Err(windows::core::Error::from_thread()) } else { Ok(Self(raw)) }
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
    github: Handle,
    _session: Handle,
}

impl Client {
    pub fn new() -> Result<Self> {
        unsafe {
            let session = Handle::new(WinHttpOpen(
                w!("Notch"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS)?;
            // Spec SKL, fixed-data mode: the local server instead.
            let (host, port) = crate::fixed_data::connect_target("github.com", INTERNET_DEFAULT_HTTPS_PORT);
            let github = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
            Ok(Self { github, _session: session })
        }
    }

    /// The `Location` of the redirect answered to `GET path`, without
    /// following it. `None` when the answer is not a redirect.
    pub fn redirect(&self, path: &str) -> Result<Option<String>> {
        let request = self.send(path, false)?;
        if !(300..400).contains(&status(&request)?) {
            return Ok(None);
        }
        let mut buffer = vec![0u16; LOCATION_CAPACITY];
        let mut size = (buffer.len() * size_of::<u16>()) as u32;
        unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_LOCATION,
                PCWSTR::null(),
                Some(buffer.as_mut_ptr().cast()),
                &mut size,
                std::ptr::null_mut(),
            )?;
        }
        Ok(Some(String::from_utf16_lossy(&buffer[..size as usize / size_of::<u16>()])))
    }

    /// The body of `GET path`, following redirects (release files are served
    /// by another host). Any answer other than 200 is an error.
    pub fn get(&self, path: &str) -> Result<Vec<u8>> {
        let request = self.send(path, true)?;
        let status = status(&request)?;
        if status != 200 {
            // The status, for the log (spec LOG, design D5).
            return Err(windows::core::Error::new(E_FAIL, format!("HTTP {status}")));
        }
        let mut data = Vec::new();
        loop {
            let mut available = 0u32;
            unsafe { WinHttpQueryDataAvailable(request.0, &mut available)? };
            if available == 0 {
                return Ok(data);
            }
            let start = data.len();
            data.resize(start + available as usize, 0);
            let mut read = 0u32;
            unsafe { WinHttpReadData(request.0, data[start..].as_mut_ptr().cast(), available, &mut read)? };
            data.truncate(start + read as usize);
        }
    }

    fn send(&self, path: &str, follow_redirects: bool) -> Result<Handle> {
        unsafe {
            let request = Handle::new(WinHttpOpenRequest(
                self.github.0,
                w!("GET"),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            crate::fixed_data::accept_local_certificate(request.0);
            if !follow_redirects {
                let option = WINHTTP_DISABLE_REDIRECTS.to_ne_bytes();
                WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&option))?;
            }
            WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
            Ok(request)
        }
    }
}

fn status(request: &Handle) -> Result<u32> {
    let mut status = 0u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut size,
            std::ptr::null_mut(),
        )?;
    }
    Ok(status)
}
