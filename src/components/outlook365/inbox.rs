//! Inbox request: one Graph `$batch` call returning the unread counter and
//! the 5 latest unread messages.

use windows::Data::Json::JsonObject;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::core::HSTRING;

use crate::microsoft365::graph::{Client, GraphError, string_or_empty};
use crate::microsoft365::time::parse_utc;

const BATCH_PATH: &str = "/v1.0/$batch";
pub const MAX_MESSAGES: usize = 5;

/// `$filter` and `$orderby` must name `receivedDateTime` in the same order,
/// otherwise Graph rejects the query as inefficient.
const BATCH_BODY: &str = concat!(
    r#"{"requests":["#,
    r#"{"id":"count","method":"GET","url":"/me/mailFolders/inbox?$select=unreadItemCount"},"#,
    r#"{"id":"latest","method":"GET","url":"/me/mailFolders/inbox/messages"#,
    r#"?$filter=receivedDateTime%20ge%201900-01-01T00:00:00Z%20and%20isRead%20eq%20false"#,
    r#"&$orderby=receivedDateTime%20desc&$top=5&$select=id,subject,from,receivedDateTime,webLink"}"#,
    r#"]}"#
);

#[derive(Clone, Debug)]
pub struct Message {
    pub id: String,
    pub sender: String,
    pub subject: String,
    /// UTC.
    pub received: SYSTEMTIME,
    pub web_link: String,
}

#[derive(Clone, Debug)]
pub struct Inbox {
    pub unread: u32,
    /// Newest first, at most `MAX_MESSAGES`.
    pub latest: Vec<Message>,
}

/// Blocks for the duration of the request.
pub fn fetch(client: &Client, token: &str) -> Result<Inbox, GraphError> {
    parse_batch(&client.post(BATCH_PATH, token, BATCH_BODY.as_bytes())?)
}

fn parse_batch(text: &str) -> Result<Inbox, GraphError> {
    let root = JsonObject::Parse(&HSTRING::from(text))?;
    let responses = root.GetNamedArray(&HSTRING::from("responses"))?;
    let mut unread = None;
    let mut latest = None;
    for index in 0..responses.Size()? {
        let response = responses.GetObjectAt(index)?;
        let status = response.GetNamedNumber(&HSTRING::from("status"))? as u32;
        match status {
            200 => {}
            401 => return Err(GraphError::Unauthorized),
            429 => return Err(GraphError::Throttled(None)),
            other => return Err(GraphError::Status(other)),
        }
        let body = response.GetNamedObject(&HSTRING::from("body"))?;
        match response.GetNamedString(&HSTRING::from("id"))?.to_string().as_str() {
            "count" => unread = Some(body.GetNamedNumber(&HSTRING::from("unreadItemCount"))? as u32),
            "latest" => latest = Some(parse_messages(&body)?),
            _ => {}
        }
    }
    match (unread, latest) {
        (Some(unread), Some(latest)) => Ok(Inbox { unread, latest }),
        _ => Err(GraphError::Parse("missing batch response".into())),
    }
}

fn parse_messages(body: &JsonObject) -> Result<Vec<Message>, GraphError> {
    let values = body.GetNamedArray(&HSTRING::from("value"))?;
    let mut messages = Vec::new();
    for index in 0..values.Size()?.min(MAX_MESSAGES as u32) {
        let item = values.GetObjectAt(index)?;
        let sender = item
            .GetNamedObject(&HSTRING::from("from"))
            .and_then(|from| from.GetNamedObject(&HSTRING::from("emailAddress")))
            .map(|address| {
                let name = string_or_empty(&address, "name");
                if name.is_empty() { string_or_empty(&address, "address") } else { name }
            })
            .unwrap_or_default();
        let received = string_or_empty(&item, "receivedDateTime");
        messages.push(Message {
            id: string_or_empty(&item, "id"),
            sender,
            subject: string_or_empty(&item, "subject"),
            received: parse_utc(&received).ok_or_else(|| GraphError::Parse(format!("date {received}")))?,
            web_link: string_or_empty(&item, "webLink"),
        });
    }
    Ok(messages)
}
