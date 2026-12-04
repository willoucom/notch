//! Checks the Outlook 365 component's access end to end (spec 004, task T1):
//! WAM sign-in, then the Graph Inbox request, with the `CLIENT_ID` of
//! `auth.rs`. Needs no configuration. Never prints the token.
//!
//!     cargo run --example outlook365_probe

#[path = "../src/components/outlook365/auth.rs"]
mod auth;
// The probe does not use every field.
#[allow(dead_code)]
#[path = "../src/components/outlook365/graph.rs"]
mod graph;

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
    let mut auth = auth::Auth::new().map_err(|e| format!("account provider: {e}"))?;

    println!("1. Silent sign-in...");
    let token = match auth.silent() {
        Ok(token) => token,
        Err(auth::TokenError::NeedsSignIn) => {
            println!("   sign-in required: opening the Windows dialog...");
            let owner = unsafe { GetForegroundWindow() };
            auth.interactive(owner).map_err(|e| format!("interactive sign-in: {e}"))?
        }
        Err(e) => return Err(format!("silent sign-in: {e}")),
    };
    println!("   OK (token of {} characters)", token.len());

    println!("2. Graph Inbox request...");
    let client = graph::Client::new().map_err(|e| format!("WinHTTP: {e}"))?;
    let inbox = client.inbox(&token).map_err(|e| format!("Graph: {e}"))?;
    println!("   OK: {} unread", inbox.unread);
    for message in &inbox.latest {
        let t = message.received;
        let host = message.web_link.split('/').nth(2).unwrap_or("?");
        println!(
            "   - {:04}-{:02}-{:02} {:02}:{:02} UTC | {} | {} | link host: {host}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, message.sender, message.subject
        );
    }

    println!("3. Silent sign-in again...");
    auth.silent().map_err(|e| format!("second silent sign-in: {e}"))?;
    println!("   OK");
    println!("All checks passed.");
    Ok(())
}
