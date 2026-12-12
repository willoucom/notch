//! GraphQL queries of the GitLab component (design "Queries") and their
//! parsing: the account's groups, the light fields of the open merge requests
//! of a group, and the last 100 notes of some merge requests.

use windows::Data::Json::{JsonArray, JsonObject, JsonValueType};
use windows::core::HSTRING;

use crate::http::Client;

/// Merge requests whose notes are read in one query (design "Queries").
pub const NOTES_BATCH: usize = 10;

#[derive(Debug, PartialEq)]
pub enum GqlError {
    /// HTTP 401: the token is no longer valid.
    Unauthorized,
    /// GitLab refused a field of the query: the instance is too old (design D12).
    Schema,
    /// The query costs more than the instance's maximum complexity: a notes
    /// batch is split in two (design "Queries").
    TooComplex,
    /// Network, rate limit, GitLab error, with its cause for the log (spec LOG,
    /// design D5).
    Unavailable(String),
}

/// The cause written to the log (spec LOG, design D5).
impl std::fmt::Display for GqlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("sign-in refused (HTTP 401)"),
            Self::Schema => f.write_str("the instance does not know a field Notch reads"),
            Self::TooComplex => f.write_str("query too complex for the instance, even for one merge request"),
            Self::Unavailable(cause) => f.write_str(cause),
        }
    }
}

/// An answer that is not what the query asks for.
fn unexpected() -> GqlError {
    GqlError::Unavailable("unexpected answer".into())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub username: String,
    pub name: String,
}

/// The light fields of an open merge request (design D3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Light {
    pub id: String,
    pub iid: String,
    pub title: String,
    pub web_url: String,
    pub draft: bool,
    /// ISO 8601 UTC, as GitLab gives it (`2026-12-08T12:34:01Z`): ordered as text.
    pub created_at: String,
    pub approved: bool,
    pub author: Person,
    pub project_path: String,
    pub project_name: String,
    pub approvers: Vec<Person>,
    pub reviewers: Vec<Person>,
    pub signals: Signals,
}

/// What tells that a merge request's notes must be read again (design D3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Signals {
    pub updated_at: String,
    pub head_sha: String,
    pub user_notes: u32,
    pub resolvable: u32,
    pub resolved: u32,
}

/// One note, as the board rules need it (design D5).
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub system: bool,
    /// A system note "added N commit(s)": a commit push.
    pub push: bool,
    pub created_at: String,
    pub author: Person,
    pub discussion: String,
    /// In a thread (a resolvable discussion), as opposed to a plain comment.
    pub resolvable: bool,
    pub resolved: bool,
}

const LIGHT: &str = "id iid title webUrl draft createdAt updatedAt diffHeadSha userNotesCount resolvableDiscussionsCount resolvedDiscussionsCount approved author { username name } project { fullPath name } approvedBy { nodes { username name } } reviewers { nodes { username name } }";
const NOTES: &str = "notes(last: 100) { nodes { system body createdAt author { username name } discussion { id resolvable resolved } } }";

/// Runs a query; `variables` is a JSON object. Any error fails it.
pub fn query(client: &Client, base: &str, token: &str, query: &str, variables: &str) -> Result<JsonObject, GqlError> {
    run(client, base, token, query, variables, false)
}

/// Runs a query whose answer may be partial: the fields GitLab could not
/// resolve are `null`, the others are kept.
fn query_partial(client: &Client, base: &str, token: &str, query: &str, variables: &str) -> Result<JsonObject, GqlError> {
    run(client, base, token, query, variables, true)
}

fn run(client: &Client, base: &str, token: &str, query: &str, variables: &str, partial: bool) -> Result<JsonObject, GqlError> {
    let body = format!("{{\"query\":{},\"variables\":{variables}}}", quote(query));
    let response =
        client.post_json(&format!("{base}/api/graphql"), token, &body).map_err(|error| GqlError::Unavailable(error.to_string()))?;
    if response.status == 401 {
        return Err(GqlError::Unauthorized);
    }
    let json = parse(&response.body).ok_or_else(|| GqlError::Unavailable(format!("HTTP {}, answer not JSON", response.status)))?;
    data(&json, response.status, partial)
}

/// The `data` of an answer, or why there is none. With `partial`, errors that
/// do not concern the schema leave the `data` GitLab could give.
fn data(json: &JsonObject, status: u32, partial: bool) -> Result<JsonObject, GqlError> {
    if let Ok(errors) = json.GetNamedArray(&HSTRING::from("errors")) {
        let schema = objects(&errors).any(|error| {
            let message = string(&error, "message");
            message.contains("doesn't exist on type") || message.contains("Unknown argument")
        });
        if schema {
            return Err(GqlError::Schema);
        }
        if objects(&errors).any(|error| string(&error, "message").contains("exceeds max complexity")) {
            return Err(GqlError::TooComplex);
        }
        if !partial || status != 200 {
            let messages: Vec<String> = objects(&errors).map(|error| string(&error, "message")).collect();
            return Err(GqlError::Unavailable(format!("HTTP {status}: {}", messages.join("; "))));
        }
    }
    if status != 200 {
        return Err(GqlError::Unavailable(format!("HTTP {status}")));
    }
    json.GetNamedObject(&HSTRING::from("data")).map_err(|_| GqlError::Unavailable(format!("HTTP {status}, no data in the answer")))
}

pub fn username(client: &Client, base: &str, token: &str) -> Result<String, GqlError> {
    let data = query(client, base, token, "{ currentUser { username } }", "{}")?;
    let user = object(&data, "currentUser").ok_or_else(unexpected)?;
    Some(string(&user, "username")).filter(|name| !name.is_empty()).ok_or_else(unexpected)
}

/// The groups to query: those whose parent is not a group of the account,
/// every page read (design "Queries", step 1).
pub fn groups(client: &Client, base: &str, token: &str) -> Result<Vec<String>, GqlError> {
    let mut all = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let variables = format!("{{\"after\":{}}}", after.as_deref().map_or("null".into(), quote));
        let data = query(
            client,
            base,
            token,
            "query($after: String) { currentUser { groups(first: 100, after: $after) { nodes { fullPath parent { fullPath } } pageInfo { hasNextPage endCursor } } } }",
            &variables,
        )?;
        let connection = object(&data, "currentUser").and_then(|user| object(&user, "groups")).ok_or_else(unexpected)?;
        all.extend(nodes(&connection).map(|group| {
            (string(&group, "fullPath"), object(&group, "parent").map(|parent| string(&parent, "fullPath")))
        }));
        match next_page(&connection) {
            Some(cursor) => after = Some(cursor),
            None => break,
        }
    }
    Ok(top_groups(all))
}

/// Groups whose parent is not in the list: `includeSubgroups` covers the
/// others (T1).
fn top_groups(groups: Vec<(String, Option<String>)>) -> Vec<String> {
    let paths: Vec<&str> = groups.iter().map(|(path, _)| path.as_str()).collect();
    let mut top: Vec<String> = groups
        .iter()
        .filter(|(path, parent)| !path.is_empty() && parent.as_deref().is_none_or(|parent| !paths.contains(&parent)))
        .map(|(path, _)| path.clone())
        .collect();
    top.sort();
    top.dedup();
    top
}

/// The open merge requests of `group` and its subgroups, light fields only,
/// every page read (design "Queries", steps 2 and 3).
pub fn open_merge_requests(client: &Client, base: &str, token: &str, group: &str, first: u32) -> Result<Vec<Light>, GqlError> {
    let text = format!(
        "query($path: ID!, $after: String) {{ group(fullPath: $path) {{ mergeRequests(state: opened, includeSubgroups: true, first: {first}, after: $after) {{ nodes {{ {LIGHT} }} pageInfo {{ hasNextPage endCursor }} }} }} }}"
    );
    let mut all = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let variables = format!("{{\"path\":{},\"after\":{}}}", quote(group), after.as_deref().map_or("null".into(), quote));
        let data = query(client, base, token, &text, &variables)?;
        // A group the user no longer sees answers `null`: no merge request.
        let Some(connection) = object(&data, "group").and_then(|group| object(&group, "mergeRequests")) else { break };
        all.extend(nodes(&connection).map(|node| light(&node)));
        match next_page(&connection) {
            Some(cursor) if first > 1 => after = Some(cursor),
            _ => break,
        }
    }
    Ok(all)
}

/// The last 100 notes of each merge request `(project path, iid)`, in one
/// query with aliases; at most `NOTES_BATCH` at a time. `None` for a merge
/// request whose notes GitLab could not give: the others are kept.
pub fn notes(client: &Client, base: &str, token: &str, requests: &[(String, String)]) -> Result<Vec<Option<Vec<Note>>>, GqlError> {
    let mut run = |batch: &[(String, String)]| {
        let (text, variables) = notes_query(batch);
        query_partial(client, base, token, &text, &variables)
    };
    let mut result = Vec::with_capacity(requests.len());
    for batch in requests.chunks(NOTES_BATCH) {
        notes_batch(&mut run, batch, &mut result)?;
    }
    Ok(result)
}

/// One batch of `notes`, split in two halves as long as the instance finds
/// the query too complex: its maximum complexity, and how it counts, vary from
/// one instance to another (design "Queries").
fn notes_batch(
    run: &mut impl FnMut(&[(String, String)]) -> Result<JsonObject, GqlError>,
    batch: &[(String, String)],
    result: &mut Vec<Option<Vec<Note>>>,
) -> Result<(), GqlError> {
    match run(batch) {
        Ok(data) => {
            result.extend(batch_notes(&data, batch.len()));
            Ok(())
        }
        Err(GqlError::TooComplex) if batch.len() > 1 => {
            let (first, second) = batch.split_at(batch.len() / 2);
            notes_batch(run, first, result)?;
            notes_batch(run, second, result)
        }
        Err(error) => Err(error),
    }
}

fn batch_notes(data: &JsonObject, count: usize) -> Vec<Option<Vec<Note>>> {
    (0..count)
        .map(|index| {
            let connection = object(data, &format!("m{index}"))
                .and_then(|project| object(&project, "mergeRequest"))
                .and_then(|request| object(&request, "notes"))?;
            Some(nodes(&connection).map(|node| note(&node)).collect())
        })
        .collect()
}

fn notes_query(batch: &[(String, String)]) -> (String, String) {
    let parameters: Vec<String> = (0..batch.len()).map(|i| format!("$p{i}: ID!, $i{i}: String!")).collect();
    let fields: Vec<String> =
        (0..batch.len()).map(|i| format!("m{i}: project(fullPath: $p{i}) {{ mergeRequest(iid: $i{i}) {{ {NOTES} }} }}")).collect();
    let values: Vec<String> =
        batch.iter().enumerate().map(|(i, (path, iid))| format!("\"p{i}\":{},\"i{i}\":{}", quote(path), quote(iid))).collect();
    (format!("query({}) {{ {} }}", parameters.join(", "), fields.join(" ")), format!("{{{}}}", values.join(",")))
}

fn light(node: &JsonObject) -> Light {
    let project = object(node, "project");
    Light {
        id: string(node, "id"),
        iid: string(node, "iid"),
        title: string(node, "title"),
        web_url: string(node, "webUrl"),
        draft: boolean(node, "draft"),
        created_at: string(node, "createdAt"),
        approved: boolean(node, "approved"),
        author: object(node, "author").map(|author| person(&author)).unwrap_or_default(),
        project_path: project.as_ref().map(|project| string(project, "fullPath")).unwrap_or_default(),
        project_name: project.as_ref().map(|project| string(project, "name")).unwrap_or_default(),
        approvers: people(node, "approvedBy"),
        reviewers: people(node, "reviewers"),
        signals: Signals {
            updated_at: string(node, "updatedAt"),
            head_sha: string(node, "diffHeadSha"),
            user_notes: count(node, "userNotesCount"),
            resolvable: count(node, "resolvableDiscussionsCount"),
            resolved: count(node, "resolvedDiscussionsCount"),
        },
    }
}

fn note(node: &JsonObject) -> Note {
    let system = boolean(node, "system");
    let discussion = object(node, "discussion");
    Note {
        system,
        // Only a system note's text is read; a comment's is not kept.
        push: system && is_push(&string(node, "body")),
        created_at: string(node, "createdAt"),
        author: object(node, "author").map(|author| person(&author)).unwrap_or_default(),
        discussion: discussion.as_ref().map(|d| string(d, "id")).unwrap_or_default(),
        resolvable: discussion.as_ref().is_some_and(|d| boolean(d, "resolvable")),
        resolved: discussion.as_ref().is_some_and(|d| boolean(d, "resolved")),
    }
}

/// GitLab's system note for a commit push: "added 1 commit", "added 3 commits".
fn is_push(body: &str) -> bool {
    body.strip_prefix("added ")
        .and_then(|rest| rest.split_once(' '))
        .is_some_and(|(count, rest)| count.bytes().all(|b| b.is_ascii_digit()) && !count.is_empty() && rest.starts_with("commit"))
}

fn person(object: &JsonObject) -> Person {
    Person { username: string(object, "username"), name: string(object, "name") }
}

fn people(node: &JsonObject, name: &str) -> Vec<Person> {
    object(node, name).map(|connection| nodes(&connection).map(|p| person(&p)).collect()).unwrap_or_default()
}

fn next_page(connection: &JsonObject) -> Option<String> {
    let info = object(connection, "pageInfo")?;
    if !boolean(&info, "hasNextPage") {
        return None;
    }
    Some(string(&info, "endCursor")).filter(|cursor| !cursor.is_empty())
}

fn nodes(connection: &JsonObject) -> impl Iterator<Item = JsonObject> {
    let array = connection.GetNamedArray(&HSTRING::from("nodes")).ok();
    array.into_iter().flat_map(|array| objects(&array).collect::<Vec<_>>())
}

fn objects(array: &JsonArray) -> impl Iterator<Item = JsonObject> + '_ {
    (0..array.Size().unwrap_or(0)).filter_map(|i| array.GetObjectAt(i).ok())
}

pub(super) fn parse(text: &str) -> Option<JsonObject> {
    JsonObject::Parse(&HSTRING::from(text)).ok()
}

/// A member that is an object; `None` when absent or `null`.
pub(super) fn object(parent: &JsonObject, name: &str) -> Option<JsonObject> {
    let value = parent.GetNamedValue(&HSTRING::from(name)).ok()?;
    if value.ValueType().ok()? != JsonValueType::Object {
        return None;
    }
    value.GetObject().ok()
}

pub(super) fn string(parent: &JsonObject, name: &str) -> String {
    match parent.GetNamedValue(&HSTRING::from(name)) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::String) => {
            value.GetString().map(|s| s.to_string()).unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn boolean(parent: &JsonObject, name: &str) -> bool {
    match parent.GetNamedValue(&HSTRING::from(name)) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::Boolean) => value.GetBoolean().unwrap_or(false),
        _ => false,
    }
}

fn count(parent: &JsonObject, name: &str) -> u32 {
    match parent.GetNamedValue(&HSTRING::from(name)) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::Number) => value.GetNumber().unwrap_or(0.0) as u32,
        _ => 0,
    }
}

/// A JSON string literal.
pub(super) fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_fixed_data_set() {
        // SKL AC52: two accounts, 120 merge requests in the action columns
        // (`99+`), more than 10 in every column of both lanes ("N more").
        use crate::components::gitlab::columns::{self, Column};
        use crate::components::kanban_board::MAX_ROWS;
        use crate::fixed_data::answers::{self, test_body};
        use crate::gitlab::facts::{MergeRequest, summarize};

        let ask = |token: &str, query: &str, variables: &str| {
            let body = format!("{{\"query\":{},\"variables\":{variables}}}", quote(query));
            data(&parse(&test_body("POST", "/api/graphql", &body, token)).unwrap(), 200, true).unwrap()
        };
        let mut accounts = Vec::new();
        for token in [answers::GITLAB_TOKEN_A, answers::GITLAB_TOKEN_B] {
            let user = ask(token, "{ currentUser { username } }", "{}");
            let me = string(&object(&user, "currentUser").unwrap(), "username");
            assert_eq!(me, answers::GITLAB_USER);
            let groups = ask(token, "query($after: String) { currentUser { groups(first: 100, after: $after) { nodes { fullPath parent { fullPath } } } } }", "{}");
            let connection = object(&object(&groups, "currentUser").unwrap(), "groups").unwrap();
            assert_eq!(next_page(&connection), None);
            let all = nodes(&connection)
                .map(|group| (string(&group, "fullPath"), object(&group, "parent").map(|parent| string(&parent, "fullPath"))))
                .collect();
            let mut lights = Vec::new();
            for group in top_groups(all) {
                let answer = ask(token, "query($path: ID!) { group(fullPath: $path) { mergeRequests(state: opened, first: 100) { nodes } } }", &format!("{{\"path\":{}}}", quote(&group)));
                let connection = object(&object(&answer, "group").unwrap(), "mergeRequests").unwrap();
                lights.extend(nodes(&connection).map(|node| light(&node)));
            }
            let mut requests = Vec::new();
            for batch in lights.chunks(NOTES_BATCH) {
                let wanted: Vec<(String, String)> =
                    batch.iter().map(|light| (light.project_path.clone(), light.iid.clone())).collect();
                let (query, variables) = notes_query(&wanted);
                for (light, notes) in batch.iter().zip(batch_notes(&ask(token, &query, &variables), batch.len())) {
                    let notes = notes.expect("the notes of every merge request");
                    assert!(!notes.is_empty());
                    requests.push(MergeRequest { light: light.clone(), summary: summarize(&notes, &me) });
                }
            }
            assert!(requests.iter().all(|request| request.light.title.len() == 120 && request.light.reviewers.len() == 3));
            accounts.push((format!("{me}@{token}"), me, requests));
        }
        let board: Vec<columns::Placed> =
            accounts.iter().flat_map(|(account, me, requests)| columns::place(account, me, requests)).collect();
        assert_eq!(columns::count(&board), 120);
        assert_eq!(columns::counter(columns::count(&board)).as_deref(), Some("99+"));
        for column in Column::MINE.into_iter().chain(Column::OTHERS) {
            let total = columns::ordered(&board, column).len();
            assert!(total > MAX_ROWS, "{}: {total} merge requests", column.name());
        }
    }

    #[test]
    fn only_top_most_groups_are_queried() {
        // T1: `includeSubgroups` returns the merge requests of the subgroups.
        let groups = vec![
            ("team".to_string(), None),
            ("team/sub".to_string(), Some("team".to_string())),
            ("other/sub".to_string(), Some("other".to_string())),
            ("team/sub/deep".to_string(), Some("team/sub".to_string())),
        ];
        assert_eq!(top_groups(groups), ["other/sub", "team"]);
    }

    #[test]
    fn parses_light_fields() {
        // Shape of a GitLab.com answer (T1).
        let json = parse(
            r#"{"data":{"group":{"mergeRequests":{"nodes":[{"id":"gid://gitlab/MergeRequest/1","iid":"1","title":"Fix","webUrl":"https://gitlab.com/team/app/-/merge_requests/1","draft":false,"createdAt":"2026-12-08T12:24:16Z","updatedAt":"2026-12-08T12:36:52Z","diffHeadSha":"c0a5e6e2","userNotesCount":1,"resolvableDiscussionsCount":1,"resolvedDiscussionsCount":1,"approved":true,"author":{"username":"ada","name":"Ada"},"project":{"fullPath":"team/app","name":"App"},"approvedBy":{"nodes":[{"username":"bob","name":"Bob"}]},"reviewers":{"nodes":[{"username":"bob","name":"Bob"},{"username":"cy","name":"Cy"}]}}],"pageInfo":{"hasNextPage":false,"endCursor":"x"}}}}}"#,
        )
        .unwrap();
        let data = data(&json, 200, false).unwrap();
        let connection = object(&object(&data, "group").unwrap(), "mergeRequests").unwrap();
        let lights: Vec<Light> = nodes(&connection).map(|node| light(&node)).collect();
        assert_eq!(next_page(&connection), None);
        assert_eq!(lights.len(), 1);
        let light = &lights[0];
        assert_eq!((light.iid.as_str(), light.project_path.as_str(), light.project_name.as_str()), ("1", "team/app", "App"));
        assert!(light.approved && !light.draft);
        assert_eq!(light.author, Person { username: "ada".into(), name: "Ada".into() });
        assert_eq!(light.approvers.len(), 1);
        assert_eq!(light.reviewers.len(), 2);
        assert_eq!(
            light.signals,
            Signals { updated_at: "2026-12-08T12:36:52Z".into(), head_sha: "c0a5e6e2".into(), user_notes: 1, resolvable: 1, resolved: 1 }
        );
    }

    #[test]
    fn parses_notes_without_keeping_comment_text() {
        let node = parse(
            r#"{"system":true,"body":"added 2 commits\n\n* abc - Fix","createdAt":"2026-12-08T12:35:52Z","author":{"username":"ada","name":"Ada"},"discussion":{"id":"d1","resolvable":false,"resolved":false}}"#,
        )
        .unwrap();
        let push = note(&node);
        assert!(push.system && push.push);
        let node = parse(
            r#"{"system":false,"body":"added 2 commits","createdAt":"2026-12-08T12:34:01Z","author":{"username":"bob","name":"Bob"},"discussion":{"id":"d2","resolvable":true,"resolved":false}}"#,
        )
        .unwrap();
        let comment = note(&node);
        assert!(!comment.system && !comment.push && comment.resolvable && !comment.resolved);
        assert_eq!(comment.discussion, "d2");
    }

    #[test]
    fn push_notes() {
        assert!(is_push("added 1 commit"));
        assert!(is_push("added 12 commits\n\n* abc"));
        assert!(!is_push("added a label"));
        assert!(!is_push("approved this merge request"));
        assert!(!is_push("added  commit"));
    }

    #[test]
    fn schema_errors_tell_an_old_instance() {
        // Design D12, GLB AC4: an instance too old refuses a field Notch reads.
        let refused = parse(r#"{"errors":[{"message":"Field 'diffHeadSha' doesn't exist on type 'MergeRequest'"}]}"#).unwrap();
        assert_eq!(data(&refused, 200, false).err(), Some(GqlError::Schema));
        assert_eq!(data(&refused, 200, true).err(), Some(GqlError::Schema));
        let other = parse(r#"{"errors":[{"message":"Internal server error"}]}"#).unwrap();
        assert_eq!(data(&other, 200, false).err(), Some(GqlError::Unavailable("HTTP 200: Internal server error".into())));
        assert_eq!(data(&other, 200, true).err(), Some(GqlError::Unavailable("HTTP 200, no data in the answer".into())));
        let no_data = parse(r#"{"message":"500"}"#).unwrap();
        assert_eq!(data(&no_data, 500, false).err(), Some(GqlError::Unavailable("HTTP 500".into())));
    }

    #[test]
    fn no_network_is_the_cause() {
        // LOG AC7: without network, the cause is the WinHTTP error.
        let unresolved = windows::core::Error::from_hresult(windows::core::HRESULT(0x8007_2EE7_u32 as i32));
        let cause = GqlError::Unavailable(crate::http::HttpError::Network(unresolved).to_string()).to_string();
        assert!(cause.starts_with("network: 0x80072ee7"), "{cause}");
    }

    #[test]
    fn causes_name_what_gitlab_said() {
        // LOG AC4: GitLab's error message is the cause; LOG AC6: a refused sign-in.
        let refused = parse(r#"{"errors":[{"message":"Rate limit exceeded"},{"message":"Try later"}]}"#).unwrap();
        let error = data(&refused, 429, false).unwrap_err();
        assert_eq!(error.to_string(), "HTTP 429: Rate limit exceeded; Try later");
        assert_eq!(GqlError::Unauthorized.to_string(), "sign-in refused (HTTP 401)");
    }

    #[test]
    fn too_complex_query() {
        // GLB AC2: a self-managed instance with a lower maximum complexity.
        let refused = parse(r#"{"errors":[{"message":"Query has complexity of 390, which exceeds max complexity of 300"}]}"#).unwrap();
        assert_eq!(data(&refused, 200, false).err(), Some(GqlError::TooComplex));
        assert_eq!(data(&refused, 200, true).err(), Some(GqlError::TooComplex));
    }

    #[test]
    fn too_complex_notes_batch_is_split() {
        // GLB AC2: an instance refusing more than 3 merge requests per notes
        // query still gives the notes of all of them, in order.
        let requests: Vec<(String, String)> = (0..NOTES_BATCH).map(|i| ("team/app".to_string(), i.to_string())).collect();
        let mut sizes = Vec::new();
        let mut run = |batch: &[(String, String)]| {
            sizes.push(batch.len());
            if batch.len() > 3 {
                return Err(GqlError::TooComplex);
            }
            let fields: Vec<String> = batch
                .iter()
                .enumerate()
                .map(|(i, (_, iid))| {
                    format!(r#""m{i}":{{"mergeRequest":{{"notes":{{"nodes":[{{"system":false,"body":"x","createdAt":"{iid}","author":{{"username":"bob","name":"Bob"}},"discussion":null}}]}}}}}}"#)
                })
                .collect();
            Ok(parse(&format!("{{{}}}", fields.join(","))).unwrap())
        };
        let mut result = Vec::new();
        notes_batch(&mut run, &requests, &mut result).unwrap();
        let read: Vec<String> = result.into_iter().map(|notes| notes.unwrap()[0].created_at.clone()).collect();
        let expected: Vec<String> = (0..NOTES_BATCH).map(|i| i.to_string()).collect();
        assert_eq!(read, expected);
        assert!(sizes.iter().filter(|&&size| size <= 3).sum::<usize>() == NOTES_BATCH);

        // A single merge request still too complex fails the round as before.
        let mut refuse = |_: &[(String, String)]| Err(GqlError::TooComplex);
        assert_eq!(notes_batch(&mut refuse, &requests[..1], &mut Vec::new()), Err(GqlError::TooComplex));
    }

    #[test]
    fn notes_of_a_partial_answer() {
        // GLB AC28: one merge request whose notes GitLab cannot give does not
        // keep the others from being read.
        let json = parse(
            r#"{"errors":[{"message":"Internal server error","path":["m1","mergeRequest","notes"]}],"data":{"m0":{"mergeRequest":{"notes":{"nodes":[{"system":false,"body":"x","createdAt":"t1","author":{"username":"bob","name":"Bob"},"discussion":{"id":"d1","resolvable":true,"resolved":false}}]}}},"m1":{"mergeRequest":{"notes":null}}}}"#,
        )
        .unwrap();
        // The light query and the others stay strict.
        assert_eq!(data(&json, 200, false).err(), Some(GqlError::Unavailable("HTTP 200: Internal server error".into())));
        let notes = batch_notes(&data(&json, 200, true).unwrap(), 2);
        assert_eq!(notes[0].as_ref().map(Vec::len), Some(1));
        assert_eq!(notes[1], None);
    }

    #[test]
    fn notes_query_with_aliases() {
        let (text, variables) = notes_query(&[("team/app".into(), "1".into()), ("team/web".into(), "7".into())]);
        assert!(text.starts_with("query($p0: ID!, $i0: String!, $p1: ID!, $i1: String!) { m0: project(fullPath: $p0) { mergeRequest(iid: $i0) {"));
        assert!(text.contains("m1: project(fullPath: $p1)"));
        assert_eq!(variables, r#"{"p0":"team/app","i0":"1","p1":"team/web","i1":"7"}"#);
    }

    #[test]
    fn json_strings() {
        assert_eq!(quote("a\"b\\c\nd\u{1}"), r#""a\"b\\c\nd\u0001""#);
    }
}
