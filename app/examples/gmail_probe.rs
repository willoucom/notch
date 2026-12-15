//! Checks the Gmail component's access end to end (spec GML, design "Risks
//! checked first"): sign-in in the browser with the `CLIENT_ID` of
//! `src/google/auth.rs`, kept sign-in, token refresh, then the Gmail API
//! requests. Prints neither a token nor any message content.
//!
//!     cargo run --example gmail_probe
//!
//! Signs in when no account is kept, then checks every kept account.
//! `cargo run --example gmail_probe add` signs in one more account first.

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

use google::GMAIL;
use google::auth::{self, AuthError};
use google::http::{Client, Host};
use google::store;
use windows::Data::Json::{JsonArray, JsonObject};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::HSTRING;

/// Size limit of a Credential Manager blob (`CRED_MAX_CREDENTIAL_BLOB_SIZE`).
const CREDENTIAL_BLOB_MAX: usize = 5 * 512;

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
    if add || store::load_all(GMAIL.prefix).is_empty() {
        sign_in(&client)?;
    }
    let accounts = store::load_all(GMAIL.prefix);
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

fn sign_in(client: &Client) -> Result<(), String> {
    println!("== Sign-in: the browser opens Google's page (5 minutes)");
    let signed_in = auth::sign_in(client, &GMAIL, None).map_err(auth_error)?;
    println!("   OK (access token valid {} s)", signed_in.tokens.expires_in.as_secs());
    let size = store::save(GMAIL.prefix, &signed_in.address, &signed_in.refresh).map_err(|e| format!("store: {e}"))?;
    println!("   refresh token kept: {size} encrypted bytes (limit {CREDENTIAL_BLOB_MAX})");
    let kept = store::load_all(GMAIL.prefix).into_iter().any(|kept| kept == (signed_in.address.clone(), signed_in.refresh.clone()));
    if !kept {
        return Err("the kept sign-in does not read back".into());
    }
    println!("   kept sign-in reads back: OK");
    Ok(())
}

/// The Gmail API requests of one account.
fn check(client: &Client, email: &str, access: &str) -> Result<(), String> {
    let inbox = get(client, "/gmail/v1/users/me/labels/INBOX", access)?;
    let unread = inbox.GetNamedNumber(&HSTRING::from("messagesUnread")).map_err(|e| format!("messagesUnread: {e}"))?;
    println!("   INBOX: {unread} unread");

    let list = get(client, "/gmail/v1/users/me/messages?labelIds=INBOX&labelIds=UNREAD&maxResults=5", access)?;
    let messages = list.GetNamedArray(&HSTRING::from("messages")).ok();
    let ids = messages.as_ref().map(ids).unwrap_or_default();
    println!("   unread list: {} ids", ids.len());

    let mut dates = Vec::new();
    for id in &ids {
        let path = format!(
            "/gmail/v1/users/me/messages/{id}?format=metadata&metadataHeaders=From&metadataHeaders=Subject&metadataHeaders=Date"
        );
        let message = get(client, &path, access)?;
        let internal_date = string(&message, "internalDate");
        let headers = header_names(&message);
        println!(
            "   - internalDate: {}, headers: {}",
            if internal_date.is_empty() { "missing" } else { "present" },
            headers.join(", ")
        );
        dates.push(internal_date.parse::<u64>().unwrap_or(0));
    }
    println!("   newest first: {}", if dates.windows(2).all(|pair| pair[0] >= pair[1]) { "yes" } else { "no" });

    if let Some(id) = ids.first() {
        let link = google::message_link(email, id);
        println!("   opening the newest unread message's link in the browser: check it shows that message");
        google::open_link(&link);
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    Ok(())
}

fn get(client: &Client, path: &str, token: &str) -> Result<JsonObject, String> {
    let response = client.get(Host::Gmail, path, token).map_err(|e| format!("GET {path}: {e}"))?;
    if response.status != 200 {
        return Err(format!("GET {path}: HTTP {} {}", response.status, response.body));
    }
    JsonObject::Parse(&HSTRING::from(&response.body)).map_err(|e| format!("GET {path}: {e}"))
}

fn ids(messages: &JsonArray) -> Vec<String> {
    (0..messages.Size().unwrap_or(0))
        .filter_map(|i| messages.GetObjectAt(i).ok())
        .map(|message| string(&message, "id"))
        .collect()
}

fn header_names(message: &JsonObject) -> Vec<String> {
    let Ok(headers) = message
        .GetNamedObject(&HSTRING::from("payload"))
        .and_then(|payload| payload.GetNamedArray(&HSTRING::from("headers")))
    else {
        return Vec::new();
    };
    (0..headers.Size().unwrap_or(0))
        .filter_map(|i| headers.GetObjectAt(i).ok())
        .map(|header| string(&header, "name"))
        .collect()
}

fn string(object: &JsonObject, name: &str) -> String {
    object.GetNamedString(&HSTRING::from(name)).map(|s| s.to_string()).unwrap_or_default()
}

fn auth_error(error: AuthError) -> String {
    format!("sign-in: {error}")
}
