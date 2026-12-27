//! Outlook, the data source of the mailboxes of Microsoft accounts.

use std::{cell::RefCell, thread};

use chrono::DateTime;
use reqwest::blocking::Client;
use serde_json::Value;

use super::{Check, DataSource, Email, Event, LATEST};
use crate::{
    IslandWindow, SignIn, System, microsoft,
    oauth::{RenewalError, get, http_client},
};

/// The name of this data source, in the options and in the names of the
/// credentials.
pub const NAME: &str = "Outlook";

/// The reading of the emails, without their body and without their attachments.
const SCOPE: &str = "https://graph.microsoft.com/Mail.ReadBasic";

/// The inbox of the account of the access token.
const INBOX: &str = "https://graph.microsoft.com/v1.0/me/mailFolders/inbox";

/// Outlook itself, through Microsoft Graph.
pub struct Outlook;

impl DataSource for Outlook {
    fn name(&self) -> &'static str {
        NAME
    }

    fn watch(&self, provided: Box<dyn Fn(Event)>) {
        PROVIDED.set(Some(provided));
    }

    fn open_sign_in_screen(&self, island: &IslandWindow, _: &dyn System, again: Option<&SignIn>) {
        microsoft::open_sign_in_window(island, SCOPE, again, |sign_in| {
            provide(sign_in.map_or(Event::Declined, Event::Accepted));
        });
    }

    fn check(&self, sign_in: &SignIn, check: Check) {
        let sign_in = sign_in.clone();
        thread::spawn(move || match microsoft::access_token(&sign_in, SCOPE) {
            Ok(access_token) => {
                let http = http_client();
                if let Some(emails) = emails(&http, &access_token)
                    && let Some(unread_count) = unread_count(&http, &access_token)
                {
                    provide(Event::Checked {
                        sign_in,
                        check,
                        emails,
                        unread_count,
                    });
                }
            }
            Err(RenewalError::Refused) => provide(Event::Refused { sign_in, check }),
            Err(RenewalError::Failed) => {}
        });
    }
}

thread_local! {
    /// The callback of `watch`, which stays in the thread of the event loop.
    static PROVIDED: Callback = const { RefCell::new(None) };
}

type Callback = RefCell<Option<Box<dyn Fn(Event)>>>;

/// Gives the event to the callback of `watch`, from any thread.
fn provide(event: Event) {
    // It fails only once the event loop has stopped, with the application.
    let _ = slint::invoke_from_event_loop(move || {
        PROVIDED.with_borrow(|provided| {
            if let Some(provided) = provided {
                provided(event);
            }
        });
    });
}

/// The most recent unread messages of the inbox, or `None` when Outlook does not
/// give them.
fn emails(http: &Client, access_token: &str) -> Option<Vec<Email>> {
    let count = LATEST.to_string();
    let list = get(
        http,
        access_token,
        format!("{INBOX}/messages"),
        &[
            // Microsoft Graph only sorts by a property that is the first one of
            // the filter: every message is received after this date.
            (
                "$filter",
                "receivedDateTime ge 1970-01-01T00:00:00Z and isRead eq false",
            ),
            ("$orderby", "receivedDateTime desc"),
            ("$top", &count),
            ("$select", "subject,from,receivedDateTime,webLink"),
        ],
    )?;
    list["value"].as_array()?.iter().map(email).collect()
}

/// The number of all the unread messages of the inbox, or `None` when Outlook
/// does not give it.
fn unread_count(http: &Client, access_token: &str) -> Option<u32> {
    let inbox = get(http, access_token, INBOX, &[("$select", "unreadItemCount")])?;
    inbox["unreadItemCount"].as_u64()?.try_into().ok()
}

fn email(message: &Value) -> Option<Email> {
    let sender = &message["from"]["emailAddress"];
    let received = DateTime::parse_from_rfc3339(message["receivedDateTime"].as_str()?).ok()?;
    Some(Email {
        subject: message["subject"].as_str().unwrap_or_default().into(),
        sender_name: sender["name"]
            .as_str()
            .filter(|name| !name.is_empty())
            .map(Into::into),
        sender_address: sender["address"].as_str().unwrap_or_default().into(),
        received: received.into(),
        link: message["webLink"].as_str()?.into(),
    })
}
