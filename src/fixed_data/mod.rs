//! Measurement with a fixed data set (spec SKL, AC52 to AC60, design
//! "Measurement with a fixed data set"). Only the measurement build
//! (`--features fixed-data`) reads `--fixed-data`: in any other build,
//! `active()` is always `None` and the code behind it is not linked (D4).
//!
//! Self-contained (no `crate::` import): also compiled by the probes in
//! `examples/`, which include the network clients that call its hooks.

// The measurement build uses only the accounts; the answers are served by
// `examples/fixed_data/` and checked by the tests (design D9).
#[cfg(any(test, feature = "fixed-data"))]
#[cfg_attr(not(test), allow(dead_code))]
pub mod answers;

use std::ffi::c_void;

#[cfg(feature = "fixed-data")]
use std::sync::OnceLock;

/// The mode, from the arguments `--fixed-data[=id,id…]` and `--fixed-data-port=N`.
// Only built by the measurement build and the tests.
#[cfg_attr(not(feature = "fixed-data"), allow(dead_code))]
#[derive(Debug, PartialEq)]
pub struct FixedData {
    /// Ids of the enabled components, in `REGISTRY` order; the clock is always one.
    pub components: Vec<&'static str>,
    /// Port of the local server on `127.0.0.1`; 0 when none was given, so
    /// that every connection is refused (AC60).
    pub port: u16,
}

#[cfg(feature = "fixed-data")]
static MODE: OnceLock<FixedData> = OnceLock::new();

/// The mode, when the measurement build was started with `--fixed-data`.
#[inline(always)]
pub fn active() -> Option<&'static FixedData> {
    #[cfg(feature = "fixed-data")]
    {
        MODE.get()
    }
    #[cfg(not(feature = "fixed-data"))]
    {
        None
    }
}

/// Reads the arguments once, at start; `known` are the component ids, in
/// `REGISTRY` order. An unknown component id is an error, so that a
/// measurement never runs with fewer components than asked.
#[cfg(feature = "fixed-data")]
pub fn init(args: &[String], known: &[&'static str]) -> Result<(), String> {
    if let Some(mode) = parse(args, known)? {
        let _ = MODE.set(mode);
    }
    Ok(())
}

/// Where every request goes in fixed-data mode (design "Requests").
const LOCAL_HOST: &str = "127.0.0.1";
/// Port used when no server was given: nothing listens there, so the
/// connection is refused as when the network is cut (AC60).
const CLOSED_PORT: u16 = 1;
/// The Microsoft 365 token of fixed-data mode, used without WAM (design D7).
const MICROSOFT_TOKEN: &str = "fixed-data";

/// The host and port to connect to: in fixed-data mode, every host leads to
/// the local server, so that no request leaves the computer (AC52).
#[inline(always)]
pub fn connect_target(host: &str, port: u16) -> (&str, u16) {
    match active() {
        Some(mode) => (LOCAL_HOST, if mode.port == 0 { CLOSED_PORT } else { mode.port }),
        None => (host, port),
    }
}

/// In fixed-data mode, makes the request accept the local server's
/// self-signed certificate (design D8); otherwise does nothing.
#[inline(always)]
pub fn accept_local_certificate(request: *mut c_void) {
    if active().is_some() {
        use windows::Win32::Networking::WinHttp::*;
        let flags = SECURITY_FLAG_IGNORE_UNKNOWN_CA | SECURITY_FLAG_IGNORE_CERT_CN_INVALID | SECURITY_FLAG_IGNORE_CERT_DATE_INVALID;
        unsafe {
            let _ = WinHttpSetOption(Some(request), WINHTTP_OPTION_SECURITY_FLAGS, Some(&flags.to_ne_bytes()));
        }
    }
}

/// In fixed-data mode, the kept sign-ins of a credential prefix, as the
/// Credential Manager would give them (`(address, secret)`); `None` otherwise.
/// Nothing is read from or written to the Credential Manager in that mode.
#[inline(always)]
pub fn kept_sign_ins(prefix: &str) -> Option<Vec<(String, String)>> {
    #[cfg(feature = "fixed-data")]
    {
        active().map(|_| answers::kept_sign_ins(prefix))
    }
    #[cfg(not(feature = "fixed-data"))]
    {
        let _ = prefix;
        None
    }
}

/// In fixed-data mode, the Microsoft 365 token, used without WAM (design D7).
#[inline(always)]
pub fn microsoft_token() -> Option<&'static str> {
    active().map(|_| MICROSOFT_TOKEN)
}

/// `None` without `--fixed-data` (spec AC54).
#[cfg(any(test, feature = "fixed-data"))]
fn parse(args: &[String], known: &[&'static str]) -> Result<Option<FixedData>, String> {
    let mut listed: Option<Option<Vec<String>>> = None;
    let mut port = 0u16;
    for arg in args {
        if arg == "--fixed-data" {
            listed = Some(None);
        } else if let Some(list) = arg.strip_prefix("--fixed-data=") {
            listed = Some(Some(list.split(',').map(str::trim).filter(|id| !id.is_empty()).map(String::from).collect()));
        } else if let Some(number) = arg.strip_prefix("--fixed-data-port=") {
            port = number.parse().map_err(|_| format!("not a port: {number}"))?;
        }
    }
    let Some(listed) = listed else { return Ok(None) };
    if let Some(ids) = &listed
        && let Some(unknown) = ids.iter().find(|id| !known.contains(&id.as_str()))
    {
        return Err(format!("unknown component: {unknown}"));
    }
    let components = known
        .iter()
        .copied()
        .filter(|id| *id == "clock" || listed.as_ref().is_none_or(|ids| ids.iter().any(|listed| listed == id)))
        .collect();
    Ok(Some(FixedData { components, port }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry_ids() -> Vec<&'static str> {
        crate::components::REGISTRY.iter().map(|descriptor| descriptor.id).collect()
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn without_the_argument_the_mode_is_off() {
        // SKL AC59: without `--fixed-data`, settings and accounts are the build's own.
        assert_eq!(parse(&args(&["notch.exe", "--measure-tabs", "--fixed-data-port=8443"]), &registry_ids()), Ok(None));
    }

    #[test]
    fn no_list_enables_every_component() {
        // SKL AC52: every component is enabled, in the registry order.
        let mode = parse(&args(&["--fixed-data", "--fixed-data-port=50123"]), &registry_ids()).unwrap().unwrap();
        assert_eq!(mode.components, registry_ids());
        assert_eq!(mode.port, 50123);
    }

    #[test]
    fn a_list_enables_only_its_components_and_the_clock() {
        // SKL AC54: `--fixed-data=clock,gitlab` enables the clock and GitLab only.
        let mode = parse(&args(&["--fixed-data=gitlab,clock"]), &registry_ids()).unwrap().unwrap();
        assert_eq!(mode.components, ["clock", "gitlab"]);
        // The clock is always enabled.
        let mode = parse(&args(&["--fixed-data=outlook365"]), &registry_ids()).unwrap().unwrap();
        assert_eq!(mode.components, ["clock", "outlook365"]);
    }

    #[test]
    fn an_unknown_component_or_port_is_an_error() {
        assert_eq!(
            parse(&args(&["--fixed-data=clock,gitlba"]), &registry_ids()),
            Err("unknown component: gitlba".into())
        );
        assert!(parse(&args(&["--fixed-data", "--fixed-data-port=x"]), &registry_ids()).is_err());
    }

    #[test]
    fn without_a_port_connections_are_refused() {
        // SKL AC60: no server given, port 0.
        assert_eq!(parse(&args(&["--fixed-data"]), &registry_ids()).unwrap().unwrap().port, 0);
    }
}
