//! Checks the Google Calendar component's access end to end (spec GCL, design
//! "Risks checked first"): sign-in in the browser with the scopes of design
//! D1, the address from the ID token, the events of the primary calendar,
//! the format of their times and links, and opening an event in its own
//! account. Prints neither a token nor any event title or location.
//!
//!     cargo run --example google_calendar_probe
//!
//! Signs in when no account is kept, then checks every kept account.
//! `cargo run --example google_calendar_probe add` signs in one more account
//! first.

// The probe does not use every item of the modules it borrows.
#![allow(dead_code)]

#[path = "../src/storage.rs"]
mod storage;
#[path = "../src/fixed_data/mod.rs"]
mod fixed_data;
#[path = "../src/google/mod.rs"]
mod google;
#[path = "../src/oauth.rs"]
mod oauth;
#[path = "../src/credentials.rs"]
mod credentials;
#[path = "../src/log.rs"]
mod log;
#[path = "../src/memory.rs"]
mod memory;

use google::GOOGLE_CALENDAR;
use google::auth::{self, AuthError};
use google::http::{Client, Host};
use google::store;
use windows::Data::Json::JsonObject;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Time::FileTimeToSystemTime;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::HSTRING;

/// 7 days in `FILETIME` ticks (100 ns).
const DAYS_7: u64 = 7 * 24 * 3600 * 10_000_000;

fn main() {
    if let Err(message) = run() {
        eprintln!("FAILED: {message}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| format!("RoInitialize: {e}"))?;
    let client = Client::new().map_err(|e| format!("WinHTTP: {e}"))?;
    let add = std::env::args().nth(1).as_deref() == Some("add");
    if add || store::load_all(GOOGLE_CALENDAR.prefix).is_empty() {
        println!("== Sign-in: the browser opens Google's page (5 minutes)");
        let signed_in = auth::sign_in(&client, &GOOGLE_CALENDAR, None).map_err(auth_error)?;
        println!("   OK: address read from the ID token");
        store::save(GOOGLE_CALENDAR.prefix, &signed_in.address, &signed_in.refresh)
            .map_err(|e| format!("store: {e}"))?;
    }
    let accounts = store::load_all(GOOGLE_CALENDAR.prefix);
    println!("{} kept sign-ins", accounts.len());
    for (number, (address, refresh)) in accounts.iter().enumerate() {
        println!("== Account {}: refreshing", number + 1);
        let tokens = auth::refresh(&client, refresh).map_err(auth_error)?;
        println!("   OK (access token valid {} s)", tokens.expires_in.as_secs());
        check(&client, address, &tokens.access)?;
    }
    println!("All checks passed.");
    Ok(())
}

/// The events of the next 7 days of the primary calendar.
fn check(client: &Client, address: &str, access: &str) -> Result<(), String> {
    let now = unsafe { GetSystemTimeAsFileTime() };
    let ticks = (u64::from(now.dwHighDateTime) << 32) | u64::from(now.dwLowDateTime);
    let (from, to) = (iso(ticks), iso(ticks + DAYS_7));
    let path = format!(
        "/calendar/v3/calendars/primary/events?timeMin={from}&timeMax={to}&singleEvents=true&orderBy=startTime&maxResults=50&timeZone=UTC"
    );
    let response = client.get(Host::Calendar, &path, access).map_err(|e| format!("events: {e}"))?;
    if response.status != 200 {
        return Err(format!("events: HTTP {} {}", response.status, response.body));
    }
    println!("   events.list on primary with calendar.events.owned.readonly: OK");
    let json = JsonObject::Parse(&HSTRING::from(&response.body)).map_err(|e| format!("events: {e}"))?;
    let items = json.GetNamedArray(&HSTRING::from("items")).map_err(|e| format!("items: {e}"))?;
    println!("   {} events", items.Size().unwrap_or(0));
    let mut first_link = None;
    for index in 0..items.Size().unwrap_or(0) {
        let Ok(item) = items.GetObjectAt(index) else { continue };
        let start = item.GetNamedObject(&HSTRING::from("start")).ok();
        let date_time = start.as_ref().map(|start| string(start, "dateTime")).unwrap_or_default();
        let link = string(&item, "htmlLink");
        // The time zone suffix only: `Z` or an offset.
        let zone = date_time.get(19..).unwrap_or_default();
        println!(
            "   - type: {}, status: {}, start: {}, link: {}",
            string(&item, "eventType"),
            string(&item, "status"),
            if date_time.is_empty() { "all day".to_string() } else { format!("time ending in `{zone}`") },
            link_shape(&link)
        );
        if first_link.is_none() && !date_time.is_empty() && !link.is_empty() {
            first_link = Some(link);
        }
    }
    if let Some(link) = first_link.as_deref().and_then(|link| google::event_link(address, link)) {
        println!("   opening the first timed event: check it shows that event in this account");
        google::open_link(&link);
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    Ok(())
}


/// Scheme, host and path of a link, without its query (which names the event).
fn link_shape(link: &str) -> String {
    link.split(['?', '#']).next().unwrap_or_default().to_string()
}

/// `2026-12-07T10:15:00Z` of UTC `FILETIME` ticks.
fn iso(ticks: u64) -> String {
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut t = SYSTEMTIME::default();
    let _ = unsafe { FileTimeToSystemTime(&file, &mut t) };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

fn string(object: &JsonObject, name: &str) -> String {
    object.GetNamedString(&HSTRING::from(name)).map(|s| s.to_string()).unwrap_or_default()
}

fn auth_error(error: AuthError) -> String {
    format!("sign-in: {error}")
}
