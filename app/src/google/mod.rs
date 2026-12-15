//! Google access for the Google components (specs GML and GCL): loopback
//! sign-in, kept sign-ins, HTTP client, worker thread. Each component gives
//! its `Service` and keeps its own accounts.
//!
//! Self-contained (no `crate::` import outside this module, except the shared
//! `crate::oauth`): also compiled by `examples/gmail_probe.rs` and
//! `examples/google_calendar_probe.rs`.

pub mod auth;
pub mod http;
pub mod store;
pub mod worker;

use std::time::Duration;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

/// What differs from one Google component to another (spec GCL, design D3).
pub struct Service {
    /// In the page shown after a sign-in: "Notch is signed in to Gmail".
    pub name: &'static str,
    /// Space-separated.
    pub scopes: &'static str,
    /// Target name prefix of its kept sign-ins in the Credential Manager,
    /// after `storage::ROOT` and a slash (SKL "Debug builds kept apart").
    pub prefix: &'static str,
    /// Delay between two rounds of checks.
    pub period: Duration,
    /// The address of the account that has just signed in.
    pub address: fn(&http::Client, &auth::Tokens) -> Result<String, auth::AuthError>,
}

pub const GMAIL: Service = Service {
    name: "Gmail",
    // Headers and labels, not the message body (spec GML, design D1).
    scopes: "https://www.googleapis.com/auth/gmail.metadata",
    prefix: "Gmail/",
    period: Duration::from_secs(60),
    address: auth::gmail_address,
};

pub const GOOGLE_CALENDAR: Service = Service {
    name: "Google Calendar",
    // Events of the calendars the user owns, and the account's address
    // (spec GCL, design D1 and D2).
    scopes: "https://www.googleapis.com/auth/calendar.events.owned.readonly openid email",
    prefix: "GoogleCalendar/",
    period: Duration::from_secs(5 * 60),
    address: auth::id_token_address,
};

/// Link that opens a message in Gmail on the web, in the account `address`
/// (checked by the T1 probe of spec GML: Google documents no such link).
pub fn message_link(address: &str, id: &str) -> String {
    format!("https://mail.google.com/mail/?authuser={}#inbox/{}", auth::encode(address), auth::encode(id))
}

/// Link that opens an event in Google Calendar on the web, in the account
/// `address`, from the event's `htmlLink`. Google documents no such link:
/// `htmlLink` itself opens in the browser's active account, this one opens
/// the event in the given account (spec GCL, design "Risks checked first").
pub fn event_link(address: &str, html_link: &str) -> Option<String> {
    let query = html_link.split_once('?')?.1;
    let eid = query.split('&').find_map(|pair| pair.strip_prefix("eid=")).filter(|eid| !eid.is_empty())?;
    Some(format!("https://calendar.google.com/calendar/r/eventedit/{eid}?authuser={}", auth::encode(address)))
}

/// Opens a Gmail or Google Calendar on the web link in the default browser.
pub fn open_link(link: &str) {
    if is_google_web_link(link) {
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

fn is_google_web_link(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().to_ascii_lowercase();
    host == "mail.google.com" || host == "calendar.google.com"
}

#[cfg(test)]
mod tests {
    use super::{event_link, is_google_web_link};

    #[test]
    fn only_gmail_and_calendar_web_links_open() {
        assert!(is_google_web_link("https://mail.google.com/mail/?authuser=a@b.c#inbox/abc"));
        assert!(is_google_web_link("https://Mail.Google.com/mail/u/0/"));
        assert!(is_google_web_link("https://calendar.google.com/calendar/event?eid=abc&authuser=a%40b.c"));
        assert!(!is_google_web_link("http://mail.google.com/mail/"));
        assert!(!is_google_web_link("https://mail.google.com.example.com/x"));
        assert!(!is_google_web_link("https://mail.google.com@example.com/x"));
        assert!(!is_google_web_link("https://calendar.google.com.example.com/x"));
        assert!(!is_google_web_link("file:///C:/Windows/notepad.exe"));
    }

    #[test]
    fn event_link_in_its_own_account() {
        // GCL AC9: the `eid` of `htmlLink`, opened with the account's address.
        assert_eq!(
            event_link("ada@example.com", "https://www.google.com/calendar/event?eid=aHQz").as_deref(),
            Some("https://calendar.google.com/calendar/r/eventedit/aHQz?authuser=ada%40example.com")
        );
        assert_eq!(event_link("ada@example.com", "https://www.google.com/calendar/event"), None);
    }
}
