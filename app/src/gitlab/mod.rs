//! GitLab access for the GitLab component (spec GLB): adding an account
//! (browser sign-in or personal access token), kept sign-ins, GraphQL
//! queries, worker thread.
//!
//! Self-contained (no `crate::` import outside this module, except the shared
//! `crate::oauth`, `crate::credentials` and `crate::http`): also compiled by
//! `examples/gitlab_probe.rs`.

pub mod auth;
pub mod facts;
pub mod graphql;
pub mod store;
pub mod worker;

use crate::http;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

/// The oldest GitLab version Notch was checked on (design D12), named when an
/// instance refuses Notch's query (spec AC4).
pub const MIN_VERSION: &str = "19.7";
/// GitLab.com, the address "Add account" is filled in with.
pub const GITLAB_COM: &str = "https://gitlab.com";
/// The loopback port of the browser sign-in (design D8).
pub const REDIRECT_PORT: u16 = 7180;
pub const REDIRECT_URI: &str = "http://127.0.0.1:7180/callback";
/// Application ID of Notch on GitLab.com, registered once by its author
/// (`docs/maintainer/gitlab-registration.md`, design D7). Empty in a build
/// without it: GitLab.com then refuses the sign-in.
pub const CLIENT_ID: &str = match option_env!("NOTCH_GITLAB_CLIENT_ID") {
    Some(id) => id,
    None => "",
};

/// The base address of an instance from what the user typed: trimmed,
/// `https://` added when no scheme is given, no trailing `/`; a path is kept,
/// for an instance under a sub-path. `None` for another scheme or no host.
pub fn normalize_address(input: &str) -> Option<String> {
    let input = input.trim();
    let rest = match input.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => rest,
        Some(_) => return None,
        None => input,
    };
    let rest = rest.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let (host, path) = rest.split_once('/').map_or((rest, ""), |(host, path)| (host, path));
    if host.is_empty() || host.contains(['@', ' ']) {
        return None;
    }
    let base = if path.is_empty() {
        format!("https://{}", host.to_ascii_lowercase())
    } else {
        format!("https://{}/{path}", host.to_ascii_lowercase())
    };
    http::split(&base).is_some().then_some(base)
}

/// The account's host as listed: the base address without its scheme.
pub fn host(base: &str) -> &str {
    base.strip_prefix("https://").unwrap_or(base)
}

/// Whether `base` is GitLab.com, where Notch has its own application.
pub fn is_gitlab_com(base: &str) -> bool {
    base == GITLAB_COM
}

/// The instance's personal access token page, with the name and the scope
/// filled in (checked in T1).
pub fn token_page(base: &str) -> String {
    format!("{base}/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api")
}

/// Whether `link` is an `https://` link of the instance `base` (same host and
/// port, under its path).
pub fn is_link_of(link: &str, base: &str) -> bool {
    let (Some(target), Some(instance)) = (http::split(link), http::split(base)) else { return false };
    target.host.eq_ignore_ascii_case(instance.host)
        && target.port == instance.port
        && (instance.path == "/" || target.path == instance.path || target.path.starts_with(&format!("{}/", instance.path)))
}

/// Opens `link` in the default browser when it belongs to one of `bases`.
pub fn open_link(link: &str, bases: &[String]) {
    if bases.iter().any(|base| is_link_of(link, base)) {
        open(link);
    }
}

/// Opens `url` in the default browser, on a short-lived thread:
/// `ShellExecuteW` dispatches window messages while it runs (as
/// `google::open`).
pub fn open(url: &str) {
    // A click gave Notch the right to bring a window to the front: pass it on.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let url = HSTRING::from(url);
    let _ = std::thread::Builder::new().name("open-link".into()).spawn(move || unsafe {
        ShellExecuteW(None, w!("open"), &url, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_typed_addresses() {
        assert_eq!(normalize_address("gitlab.com").as_deref(), Some("https://gitlab.com"));
        assert_eq!(normalize_address("  https://GitLab.Example.com/ ").as_deref(), Some("https://gitlab.example.com"));
        assert_eq!(normalize_address("HTTPS://git.example.com:8443").as_deref(), Some("https://git.example.com:8443"));
        assert_eq!(normalize_address("example.com/gitlab/").as_deref(), Some("https://example.com/gitlab"));
        assert_eq!(normalize_address("https://gitlab.com/?x=1#y").as_deref(), Some("https://gitlab.com"));
        assert_eq!(normalize_address("http://gitlab.example.com"), None);
        assert_eq!(normalize_address("ftp://gitlab.example.com"), None);
        assert_eq!(normalize_address(""), None);
        assert_eq!(normalize_address("https://"), None);
        assert_eq!(normalize_address("user@gitlab.com"), None);
        assert_eq!(normalize_address("git lab.com"), None);
    }

    #[test]
    fn links_open_only_on_an_account_instance() {
        let bases = ["https://gitlab.com".to_string(), "https://example.com/gitlab".to_string()];
        let of = |link: &str| bases.iter().any(|base| is_link_of(link, base));
        assert!(of("https://gitlab.com/group/project/-/merge_requests/1"));
        assert!(of("https://GitLab.com/group/project/-/merge_requests/1"));
        assert!(of("https://example.com/gitlab/group/project/-/merge_requests/2"));
        assert!(!of("https://example.com/other/project/-/merge_requests/2"));
        assert!(!of("https://example.com/gitlabx/project"));
        assert!(!of("http://gitlab.com/group/project"));
        assert!(!of("https://gitlab.com.example.org/x"));
        assert!(!of("https://gitlab.com:8443/x"));
        assert!(!of("file:///C:/Windows/notepad.exe"));
    }

    #[test]
    fn token_page_fills_name_and_scope() {
        // GLB AC36: the link to the instance's personal access token page.
        assert_eq!(
            token_page("https://example.com/gitlab"),
            "https://example.com/gitlab/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api"
        );
    }
}
