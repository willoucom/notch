//! Google access for the Gmail component (spec GML): loopback sign-in, kept
//! sign-ins, HTTP client, worker thread.
//!
//! Self-contained (no `crate::` import outside this module): also compiled
//! by `examples/gmail_probe.rs`.

pub mod auth;
pub mod http;
pub mod store;
pub mod worker;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

/// Link that opens a message in Gmail on the web, in the account `address`
/// (checked by the T1 probe of spec GML: Google documents no such link).
pub fn message_link(address: &str, id: &str) -> String {
    format!("https://mail.google.com/mail/?authuser={}#inbox/{}", auth::encode(address), auth::encode(id))
}

/// Opens a Gmail on the web link in the default browser.
pub fn open_link(link: &str) {
    if is_gmail_link(link) {
        open(link);
    }
}

/// Opens `url` in the default browser.
///
/// `ShellExecuteW` dispatches window messages while it runs: called on the UI
/// thread, the island's own messages would arrive in the middle of a click.
/// It runs on a short-lived thread instead.
pub(crate) fn open(url: &str) {
    // A click gave Notch the right to bring a window to the front: pass it on.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let url = HSTRING::from(url);
    let _ = std::thread::Builder::new().name("open-link".into()).spawn(move || unsafe {
        ShellExecuteW(None, w!("open"), &url, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    });
}

fn is_gmail_link(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().to_ascii_lowercase();
    host == "mail.google.com"
}

#[cfg(test)]
mod tests {
    use super::is_gmail_link;

    #[test]
    fn only_gmail_web_links_open() {
        assert!(is_gmail_link("https://mail.google.com/mail/?authuser=a@b.c#inbox/abc"));
        assert!(is_gmail_link("https://Mail.Google.com/mail/u/0/"));
        assert!(!is_gmail_link("http://mail.google.com/mail/"));
        assert!(!is_gmail_link("https://mail.google.com.example.com/x"));
        assert!(!is_gmail_link("https://mail.google.com@example.com/x"));
        assert!(!is_gmail_link("file:///C:/Windows/notepad.exe"));
    }
}
