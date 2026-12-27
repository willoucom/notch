//! Gmail, the data source of the mailboxes of Google accounts.

use std::{
    cell::RefCell,
    thread,
    time::{Duration, UNIX_EPOCH},
};

use reqwest::{Url, blocking::Client};
use serde_json::Value;

use super::{Check, DataSource, Email, Event, LATEST};
use crate::{
    Access, IslandWindow, SignIn, System,
    oauth::{self, Provider, RenewalError, google_parameters, http_client},
};

/// The name of this data source, in the options and in the names of the
/// credentials.
pub const NAME: &str = "Gmail";

/// Google, asked for the headers and the labels of the emails, not their
/// content. With this scope, Gmail refuses the search parameter `q`: the emails
/// are chosen by their labels.
const GOOGLE: Provider = Provider::google("https://www.googleapis.com/auth/gmail.metadata");

/// The mailbox of the account of the access token.
const API: &str = "https://gmail.googleapis.com/gmail/v1/users/me";

/// Gmail itself, through its API.
pub struct Gmail;

impl DataSource for Gmail {
    fn name(&self) -> &'static str {
        NAME
    }

    fn watch(&self, provided: Box<dyn Fn(Event)>) {
        PROVIDED.set(Some(provided));
    }

    fn open_sign_in_screen(&self, _: &IslandWindow, system: &dyn System, again: Option<&SignIn>) {
        let address = again.map(|sign_in| &*sign_in.address);
        let page = GOOGLE.sign_in_page(&google_parameters(address), |tokens| {
            let Some(tokens) = tokens else {
                provide(Event::Declined);
                return;
            };
            if let Some(address) = address_of(&http_client(), &tokens.access_token) {
                provide(Event::Accepted(SignIn {
                    address,
                    access: Access::RefreshToken(tokens.refresh_token),
                }));
            }
        });
        system.open_in_browser(page.as_str());
    }

    fn check(&self, sign_in: &SignIn, check: Check) {
        let sign_in = sign_in.clone();
        thread::spawn(move || {
            let http = http_client();
            match GOOGLE.renew(&http, &sign_in) {
                Ok(access_token) => {
                    if let Some(emails) = emails(&http, &access_token, &sign_in.address)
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
            }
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

fn address_of(http: &Client, access_token: &str) -> Option<String> {
    let profile = get(http, access_token, "profile", &[])?;
    Some(profile["emailAddress"].as_str()?.into())
}

/// The most recent unread messages of the inbox, or `None` when Gmail does not
/// give them.
fn emails(http: &Client, access_token: &str, address: &str) -> Option<Vec<Email>> {
    let count = LATEST.to_string();
    let list = get(
        http,
        access_token,
        "messages",
        &[
            ("labelIds", "INBOX"),
            ("labelIds", "UNREAD"),
            ("maxResults", &count),
        ],
    )?;
    // Without any message, Gmail gives no list.
    let Some(messages) = list["messages"].as_array() else {
        return Some(Vec::new());
    };
    messages
        .iter()
        .map(|message| {
            let id = message["id"].as_str()?;
            let message = get(
                http,
                access_token,
                &format!("messages/{id}"),
                &[
                    ("format", "metadata"),
                    ("metadataHeaders", "Subject"),
                    ("metadataHeaders", "From"),
                ],
            )?;
            email(&message, id, address)
        })
        .collect()
}

/// The number of all the unread messages of the inbox, or `None` when Gmail does
/// not give it.
fn unread_count(http: &Client, access_token: &str) -> Option<u32> {
    let inbox = get(http, access_token, "labels/INBOX", &[])?;
    inbox["messagesUnread"].as_u64()?.try_into().ok()
}

/// The answer of the API of Gmail, or `None` when the request fails.
fn get(
    http: &Client,
    access_token: &str,
    path: &str,
    parameters: &[(&str, &str)],
) -> Option<Value> {
    oauth::get(http, access_token, format!("{API}/{path}"), parameters)
}

fn email(message: &Value, id: &str, address: &str) -> Option<Email> {
    let header = |name: &str| {
        let headers = message["payload"]["headers"].as_array()?;
        headers.iter().find(|header| {
            header["name"]
                .as_str()
                .is_some_and(|found| found.eq_ignore_ascii_case(name))
        })?["value"]
            .as_str()
    };
    let (sender_name, sender_address) = sender(header("From").unwrap_or_default());
    // In milliseconds, in a string.
    let received = message["internalDate"].as_str()?.parse().ok()?;
    Some(Email {
        subject: header("Subject").unwrap_or_default().into(),
        sender_name,
        sender_address,
        received: UNIX_EPOCH + Duration::from_millis(received),
        link: link(id, address),
    })
}

/// The URL of the message in the webmail, in the account of its mailbox.
fn link(id: &str, address: &str) -> String {
    let mut link = Url::parse_with_params("https://mail.google.com/mail/", [("authuser", address)])
        .expect("the URL of the webmail is valid");
    link.set_fragment(Some(&format!("inbox/{id}")));
    link.into()
}

/// The name, if there is one, and the address of the first sender of a `From`
/// header: `name <address>`, the name between quotation marks or not, or the
/// address alone.
fn sender(from: &str) -> (Option<String>, String) {
    let mut text = String::new();
    let mut quoted = false;
    let mut characters = from.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => quoted = !quoted,
            '\\' if quoted => text.extend(characters.next()),
            '<' if !quoted => {
                let address = characters.take_while(|character| *character != '>');
                let name = text.trim();
                return (
                    (!name.is_empty()).then(|| name.into()),
                    address.collect::<String>().trim().into(),
                );
            }
            ',' if !quoted => break,
            _ => text.push(character),
        }
    }
    (None, text.trim().into())
}
