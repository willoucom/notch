//! GitHub access for the GitHub component (spec GHB): adding an account
//! (device flow), kept sign-ins, GraphQL queries, the rules of "new", worker
//! thread; the accounts it shares with GitHub issues (spec GHI, design D1).
//!
//! Self-contained apart from the shared `crate::http`, `crate::credentials`,
//! `crate::fixed_data` and `crate::log` (design D6).

pub mod accounts;
pub mod auth;
pub mod graphql;
pub mod news;
pub mod store;
pub mod worker;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

/// Client ID of Notch's OAuth App, registered once by its author
/// (`docs/maintainer/github-registration.md`, design D8). Empty in a build
/// without it: the sign-in then fails.
pub const CLIENT_ID: &str = match option_env!("NOTCH_GITHUB_CLIENT_ID") {
    Some(id) => id,
    None => "",
};

/// `owner/name` from what the user typed: `owner/name`, or the address of the
/// repository on github.com (spec "Watched repositories"). `None` otherwise.
pub fn parse_repository(input: &str) -> Option<String> {
    let input = input.trim().trim_end_matches('/');
    let input = input.strip_suffix(".git").unwrap_or(input);
    let path = match input.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http") => {
            let (host, path) = rest.split_once('/')?;
            let host = host.to_ascii_lowercase();
            if host != "github.com" && host != "www.github.com" {
                return None;
            }
            path
        }
        Some(_) => return None,
        None => input.strip_prefix("github.com/").unwrap_or(input),
    };
    let mut parts = path.split(['?', '#']).next()?.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    // The address of an issue or a tab of the repository names it too.
    let valid = |part: &str, dots: bool| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || (dots && c == '.'))
    };
    (valid(owner, false) && valid(name, true) && name != "." && name != "..").then(|| format!("{owner}/{name}"))
}

/// Whether `link` is an `https://github.com/` link.
pub fn is_github_link(link: &str) -> bool {
    link.strip_prefix("https://github.com/").is_some_and(|rest| !rest.is_empty() && !rest.contains(['\\', ' ']))
}

/// Opens `link` in the default browser when it is a github.com link.
pub fn open_link(link: &str) {
    if is_github_link(link) {
        open(link);
    }
}

/// Opens `url` in the default browser, on a short-lived thread:
/// `ShellExecuteW` dispatches window messages while it runs (as
/// `gitlab::open`).
pub fn open(url: &str) {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let url = HSTRING::from(url);
    let _ = std::thread::Builder::new().name("open-link".into()).spawn(move || unsafe {
        ShellExecuteW(None, w!("open"), &url, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    });
}

/// ISO 8601 UTC of a Unix time in seconds, as GitHub gives its times
/// (`2026-12-08T12:34:01Z`), so that both are ordered as text.
pub fn iso(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3_600, rest % 3_600 / 60, rest % 60)
}

/// Unix seconds of an ISO 8601 UTC time as GitHub gives it; 0 when unreadable.
pub fn unix(iso: &str) -> i64 {
    let number = |range: std::ops::Range<usize>| iso.get(range).and_then(|text| text.parse::<i64>().ok());
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) =
        (number(0..4), number(5..7), number(8..10), number(11..13), number(14..16), number(17..19))
    else {
        return 0;
    };
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + hour * 3_600 + minute * 60 + second
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repositories_typed_as_name_or_address() {
        // GHB AC21: `owner/name` or its github.com address.
        assert_eq!(parse_repository("willoucom/notch").as_deref(), Some("willoucom/notch"));
        assert_eq!(parse_repository(" https://github.com/willoucom/notch/ ").as_deref(), Some("willoucom/notch"));
        assert_eq!(parse_repository("https://github.com/willoucom/notch.git").as_deref(), Some("willoucom/notch"));
        assert_eq!(parse_repository("https://github.com/willoucom/notch/issues/10").as_deref(), Some("willoucom/notch"));
        assert_eq!(parse_repository("github.com/rust-lang/rust.vim").as_deref(), Some("rust-lang/rust.vim"));
        assert_eq!(parse_repository("https://gitlab.com/willoucom/notch"), None);
        assert_eq!(parse_repository("willoucom"), None);
        assert_eq!(parse_repository("willoucom/"), None);
        assert_eq!(parse_repository("a b/c"), None);
        assert_eq!(parse_repository("ftp://github.com/a/b"), None);
        assert_eq!(parse_repository("a/.."), None);
    }

    #[test]
    fn links_open_only_on_github() {
        assert!(is_github_link("https://github.com/willoucom/notch/pull/63#issuecomment-1"));
        assert!(!is_github_link("http://github.com/willoucom/notch"));
        assert!(!is_github_link("https://github.com.example.org/x"));
        assert!(!is_github_link("https://github.com/"));
        assert!(!is_github_link("file:///C:/Windows/notepad.exe"));
    }

    #[test]
    fn times_round_trip() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_796_848_305), "2026-12-09T20:31:45Z");
        assert_eq!(unix("2026-12-09T20:31:45Z"), 1_796_848_305);
        assert_eq!(unix("2024-02-29T23:59:59Z"), unix("2024-03-01T00:00:00Z") - 1);
        assert_eq!(unix("garbage"), 0);
        for seconds in [951_782_400, 1_709_251_199, 4_102_444_800] {
            assert_eq!(unix(&iso(seconds)), seconds);
        }
    }
}
