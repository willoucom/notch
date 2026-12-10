//! Checks the Outlook 365 components' access end to end (specs OTK and OTC):
//! WAM sign-in, then the Graph Inbox and calendar requests, with the
//! `CLIENT_ID` of `src/microsoft365/auth.rs`, decrypted by `build.rs` (SOPS and
//! its key: `docs/installation.md`). Prints
//! neither the token nor any message or event content.
//!
//!     cargo run --example outlook365_probe

// The probe does not use every item of the modules it borrows.
#![allow(dead_code)]

#[path = "../src/microsoft365/mod.rs"]
mod microsoft365;
#[path = "../src/components/outlook365_calendar/events.rs"]
mod events;
#[path = "../src/components/outlook365/inbox.rs"]
mod inbox;
#[path = "../src/log.rs"]
mod log;
#[path = "../src/memory.rs"]
mod memory;
#[path = "../src/storage.rs"]
mod storage;
#[path = "../src/fixed_data/mod.rs"]
mod fixed_data;

use microsoft365::auth::{Auth, TokenError};
use microsoft365::graph::{Client, GraphError};
use microsoft365::time;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

fn main() {
    if let Err(message) = run() {
        eprintln!("FAILED: {message}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| format!("RoInitialize: {e}"))?;
    let client = Client::new().map_err(|e| format!("WinHTTP: {e}"))?;

    println!("== Mail (Mail.Read)");
    let mail_token = token("https://graph.microsoft.com/Mail.Read")?;
    let inbox = inbox::fetch(&client, &mail_token).map_err(graph)?;
    println!("   Inbox: {} unread, {} latest", inbox.unread, inbox.latest.len());
    for message in &inbox.latest {
        println!("   - link host: {}", host(&message.web_link));
    }

    println!("== Calendar (Calendars.Read)");
    let calendar_token = token("https://graph.microsoft.com/Calendars.Read")?;
    let events = events::fetch(&client, &calendar_token).map_err(graph)?;
    println!("   {} events kept in the next 7 days", events.len());
    for event in &events {
        let start = time::system(event.start);
        let minutes = (event.end - event.start) / time::MINUTE;
        println!(
            "   - {:02}/{:02} {:02}:{:02} UTC, {minutes} min, location: {}, link host: {}",
            start.wDay,
            start.wMonth,
            start.wHour,
            start.wMinute,
            if event.location.is_empty() { "no" } else { "yes" },
            host(&event.web_link)
        );
    }
    println!("All checks passed.");
    Ok(())
}

/// Silent sign-in, then the Windows dialog if needed, then silent again.
fn token(scope: &'static str) -> Result<String, String> {
    let mut auth = Auth::new(scope).map_err(|e| format!("account provider: {e}"))?;
    println!("1. Silent sign-in...");
    let token = match auth.silent() {
        Ok(token) => token,
        Err(TokenError::NeedsSignIn) => {
            println!("   sign-in required: opening the Windows dialog...");
            let owner = unsafe { GetForegroundWindow() };
            auth.interactive(owner).map_err(|e| format!("interactive sign-in: {e}"))?
        }
        Err(e) => return Err(format!("silent sign-in: {e}")),
    };
    println!("   OK (token of {} characters)", token.len());
    println!("2. Silent sign-in again...");
    auth.silent().map_err(|e| format!("second silent sign-in: {e}"))?;
    println!("   OK");
    Ok(token)
}

fn graph(error: GraphError) -> String {
    format!("Graph: {error}")
}

fn host(link: &str) -> &str {
    link.split('/').nth(2).unwrap_or("?")
}
