//! Microsoft 365 access shared by the Outlook 365 components (spec OTC, D1,
//! D6): WAM sign-in, Graph client, worker thread. The enabled components
//! share one worker thread and one HTTP session; each has its own token.
//!
//! Self-contained (no `crate::` import outside this module, `crate::log` and
//! `crate::fixed_data` aside): also compiled by `examples/outlook365_probe.rs`.

pub mod auth;
pub mod graph;
pub mod time;
pub mod worker;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

/// Opens a message or an event in the default browser, only on an Outlook
/// on the web link.
///
/// `ShellExecuteW` dispatches window messages while it runs: called on the UI
/// thread, the island's own messages (mouse leave) would arrive while the
/// click is being handled and be lost. It runs on a short-lived thread instead.
pub fn open_link(link: &str) {
    if !is_outlook_link(link) {
        return;
    }
    // The click gave Notch the right to bring a window to the front: pass it on.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let link = HSTRING::from(link);
    let _ = std::thread::Builder::new().name("open-link".into()).spawn(move || unsafe {
        ShellExecuteW(None, w!("open"), &link, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    });
}

fn is_outlook_link(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().to_ascii_lowercase();
    host == "outlook.office.com" || host == "outlook.office365.com"
}

#[cfg(test)]
mod tests {
    use super::is_outlook_link;

    #[test]
    fn only_outlook_web_links_open() {
        assert!(is_outlook_link("https://outlook.office365.com/owa/?ItemID=abc"));
        assert!(is_outlook_link("https://Outlook.Office.com/mail/id"));
        assert!(!is_outlook_link("http://outlook.office.com/mail"));
        assert!(!is_outlook_link("https://outlook.office.com.example.com/x"));
        assert!(!is_outlook_link("https://outlook.office.com@example.com/x"));
        assert!(!is_outlook_link("file:///C:/Windows/notepad.exe"));
    }
}
