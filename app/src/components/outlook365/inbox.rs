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
            429 => return Err(GraphError::Throttled(retry_after(&response))),
            other => {
                let said = response.GetNamedObject(&HSTRING::from("body")).map(|body| crate::microsoft365::graph::error_said(&body.Stringify().unwrap_or_default().to_string())).unwrap_or_default();
                return Err(GraphError::Status(other, said));
            }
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

/// The `Retry-After` header of a throttled sub-response, in seconds: Graph
/// usually throttles inside the batch, under an outer 200 (design OTK "Graph request").
fn retry_after(response: &JsonObject) -> Option<u32> {
    let headers = response.GetNamedObject(&HSTRING::from("headers")).ok()?;
    string_or_empty(&headers, "Retry-After").trim().parse().ok()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_fixed_data_set() {
        // SKL AC52: 120 unread (`99+`), 5 listed messages longer than their row.
        let inbox = parse_batch(&crate::fixed_data::answers::test_body("POST", BATCH_PATH, "", "")).unwrap();
        assert_eq!(inbox.unread, 120);
        assert_eq!(inbox.latest.len(), MAX_MESSAGES);
        assert!(inbox.latest.iter().all(|message| message.sender.len() == 40 && message.subject.len() == 120));
    }

    fn message(id: &str, from: &str) -> String {
        format!(
            r#"{{"id":"{id}","subject":"Subject {id}","from":{from},
                "receivedDateTime":"2026-12-04T09:05:33Z","webLink":"https://outlook.office365.com/{id}"}}"#
        )
    }

    fn batch(unread: u32, messages: &[String]) -> String {
        format!(
            r#"{{"responses":[
                {{"id":"latest","status":200,"body":{{"value":[{}]}}}},
                {{"id":"count","status":200,"body":{{"unreadItemCount":{unread}}}}}]}}"#,
            messages.join(",")
        )
    }

    #[test]
    fn parses_counter_and_messages() {
        // OTK AC2, AC5: the counter, then sender, subject and received time of each message.
        let inbox = parse_batch(&batch(
            3,
            &[
                message("b", r#"{"emailAddress":{"name":"Ada","address":"ada@example.com"}}"#),
                message("a", r#"{"emailAddress":{"name":"","address":"bob@example.com"}}"#),
                message("z", "null"),
            ],
        ))
        .unwrap();
        assert_eq!(inbox.unread, 3);
        let senders: Vec<&str> = inbox.latest.iter().map(|m| m.sender.as_str()).collect();
        assert_eq!(senders, ["Ada", "bob@example.com", ""]);
        let first = &inbox.latest[0];
        assert_eq!((first.id.as_str(), first.subject.as_str()), ("b", "Subject b"));
        assert_eq!((first.received.wHour, first.received.wMinute), (9, 5));
        assert_eq!(first.web_link, "https://outlook.office365.com/b");
    }

    #[test]
    fn keeps_five_messages() {
        // OTK AC5: 7 unread messages, the 5 most recent are kept.
        let messages: Vec<String> = (0..7).map(|i| message(&i.to_string(), "null")).collect();
        let inbox = parse_batch(&batch(7, &messages)).unwrap();
        let ids: Vec<&str> = inbox.latest.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["0", "1", "2", "3", "4"]);
    }

    #[test]
    fn maps_failed_responses() {
        let failed = |status: u32| format!(r#"{{"responses":[{{"id":"count","status":{status},"body":{{}}}}]}}"#);
        assert!(matches!(parse_batch(&failed(401)), Err(GraphError::Unauthorized)));
        assert!(matches!(parse_batch(&failed(429)), Err(GraphError::Throttled(None))));
        assert!(matches!(parse_batch(&failed(500)), Err(GraphError::Status(500, _))));
        // Design OTK "Graph request": the sub-response's Retry-After is honored.
        let throttled = r#"{"responses":[{"id":"count","status":429,"headers":{"Retry-After":"30"},"body":{}}]}"#;
        assert!(matches!(parse_batch(throttled), Err(GraphError::Throttled(Some(30)))));
        assert!(matches!(parse_batch(&batch(1, &[]).replace("latest", "other")), Err(GraphError::Parse(_))));
    }
}
