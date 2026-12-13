//! GraphQL queries of the GitHub component (design "Queries") and their
//! parsing: the viewer, the searches per role and of the watched
//! repositories, which repositories an account can read, and the timelines of
//! some items. Field names checked on github.com in T1.

use windows::Data::Json::{JsonArray, JsonObject, JsonValueType};
use windows::core::HSTRING;

use crate::http::Client;

pub const ENDPOINT: &str = "https://api.github.com/graphql";
/// Items whose timeline is read in one query (design "Queries", step 4).
pub const TIMELINE_BATCH: usize = 20;
/// Watched repositories in one search (T1: 20 `repo:` qualifiers are accepted).
pub const REPO_BATCH: usize = 20;
/// Timeline events read per item (design D5).
const EVENTS: u32 = 50;

#[derive(Debug, PartialEq)]
pub enum GqlError {
    /// HTTP 401: the access token is no longer valid.
    Unauthorized,
    /// Network, rate limit, GitHub error, with its cause for the log (spec LOG).
    Unavailable(String),
}

impl std::fmt::Display for GqlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("sign-in refused (HTTP 401)"),
            Self::Unavailable(cause) => f.write_str(cause),
        }
    }
}

fn unexpected() -> GqlError {
    GqlError::Unavailable("unexpected answer".into())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Issue,
    PullRequest,
}

/// The light fields of an issue or a pull request (design "Queries", step 3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Light {
    /// GitHub's node id.
    pub id: String,
    pub kind: Kind,
    /// `owner/name`.
    pub repo: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub author: String,
    /// ISO 8601 UTC, as GitHub gives it: ordered as text.
    pub created_at: String,
    pub updated_at: String,
    /// An issue's assignees, by login, read by GitHub issues only (spec GHI,
    /// design D6); empty otherwise.
    pub assignees: Vec<String>,
}

/// Why an item is tracked (spec "What is tracked"); several at once (AC10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Roles {
    pub author: bool,
    pub assignee: bool,
    pub review_requested: bool,
    pub watched: bool,
}

impl Roles {
    pub fn merge(self, other: Self) -> Self {
        Self {
            author: self.author | other.author,
            assignee: self.assignee | other.assignee,
            review_requested: self.review_requested | other.review_requested,
            watched: self.watched | other.watched,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Comment,
    Review,
    /// A commit of the pull request, dated by its `committedDate`.
    Commit,
    ForcePush,
    /// A review requested from `requested` (a login), or from a team (`None`).
    ReviewRequested,
    /// Assigned to `requested` (a login).
    Assigned,
}

/// One timeline event, as the rules of "new" need it (design D5).
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub kind: EventKind,
    pub at: String,
    /// Who made it: the author or actor; for a commit, its author's and its
    /// committer's GitHub logins.
    pub by: Vec<String>,
    /// The URL of a comment or a review.
    pub url: String,
    /// Whom a review was requested from or who was assigned; `None` for a team.
    pub target: Option<String>,
    /// The text of an issue's comment, read for its mentions and dropped with
    /// the timeline (spec GHI, design D5); empty otherwise.
    pub body: String,
}

/// The timeline of an item: an issue's own text, then its last events.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    /// An issue's text; empty for a pull request.
    pub body: String,
    pub events: Vec<Event>,
}

/// Runs a query; `variables` is a JSON object. With `partial`, an answer with
/// errors keeps the data GitHub could give (a repository the account cannot
/// read is `null`).
pub fn query(client: &Client, token: &str, query: &str, variables: &str, partial: bool) -> Result<JsonObject, GqlError> {
    let body = format!("{{\"query\":{},\"variables\":{variables}}}", quote(query));
    let response = client.post_json(ENDPOINT, token, &body).map_err(|error| GqlError::Unavailable(error.to_string()))?;
    if response.status == 401 {
        return Err(GqlError::Unauthorized);
    }
    let json = parse(&response.body).ok_or_else(|| GqlError::Unavailable(format!("HTTP {}, answer not JSON", response.status)))?;
    data(&json, response.status, partial)
}

/// The `data` of an answer, or why there is none.
pub(crate) fn data(json: &JsonObject, status: u32, partial: bool) -> Result<JsonObject, GqlError> {
    if status != 200 {
        let message = string(json, "message");
        return Err(GqlError::Unavailable(format!("HTTP {status} {message}").trim_end().to_string()));
    }
    if let Ok(errors) = json.GetNamedArray(&HSTRING::from("errors"))
        && (!partial || object(json, "data").is_none())
    {
        let messages: Vec<String> = objects(&errors).map(|error| string(&error, "message")).collect();
        return Err(GqlError::Unavailable(format!("HTTP {status}: {}", messages.join("; "))));
    }
    object(json, "data").ok_or_else(|| GqlError::Unavailable(format!("HTTP {status}, no data in the answer")))
}

pub fn viewer(client: &Client, token: &str) -> Result<String, GqlError> {
    let data = query(client, token, "{ viewer { login } }", "{}", false)?;
    let viewer = object(&data, "viewer").ok_or_else(unexpected)?;
    Some(string(&viewer, "login")).filter(|login| !login.is_empty()).ok_or_else(unexpected)
}

const LIGHT: &str = "__typename ... on Issue { id number title url createdAt updatedAt author { login } repository { nameWithOwner } } \
    ... on PullRequest { id number title url createdAt updatedAt author { login } repository { nameWithOwner } }";
/// The light fields of GitHub issues' searches, with the assignees (spec GHI,
/// design D6).
const ISSUE_LIGHT: &str = "__typename ... on Issue { id number title url createdAt updatedAt author { login } repository { nameWithOwner } \
    assignees(first: 10) { nodes { login } } }";

/// The three searches of an account (design "Queries", step 1), with the role
/// each gives.
pub fn role_searches(login: &str) -> [(String, Roles); 3] {
    [
        (format!("is:open author:{login}"), Roles { author: true, ..Roles::default() }),
        (format!("is:open assignee:{login}"), Roles { assignee: true, ..Roles::default() }),
        (format!("is:open is:pr review-requested:{login}"), Roles { review_requested: true, ..Roles::default() }),
    ]
}

/// The search of a batch of watched repositories (design "Queries", step 2).
pub fn watched_search(repos: &[String]) -> String {
    let qualifiers: Vec<String> = repos.iter().map(|repo| format!("repo:{repo}")).collect();
    format!("is:issue is:open sort:updated-desc {}", qualifiers.join(" "))
}

/// The items a search finds; `pages`: how many pages of 100 to read at most.
pub fn search(client: &Client, token: &str, text: &str, pages: u32) -> Result<Vec<Light>, GqlError> {
    search_with(client, token, text, pages, LIGHT)
}

/// The issues a search of GitHub issues finds, with their assignees (spec
/// GHI, design D6).
pub fn search_issues(client: &Client, token: &str, text: &str, pages: u32) -> Result<Vec<Light>, GqlError> {
    search_with(client, token, text, pages, ISSUE_LIGHT)
}

fn search_with(client: &Client, token: &str, text: &str, pages: u32, fields: &str) -> Result<Vec<Light>, GqlError> {
    let gql = format!(
        "query($q: String!, $after: String) {{ search(type: ISSUE, query: $q, first: 100, after: $after) {{ nodes {{ {fields} }} pageInfo {{ hasNextPage endCursor }} }} }}"
    );
    let mut all = Vec::new();
    let mut after: Option<String> = None;
    for _ in 0..pages.max(1) {
        let variables = format!("{{\"q\":{},\"after\":{}}}", quote(text), after.as_deref().map_or("null".into(), quote));
        let data = query(client, token, &gql, &variables, false)?;
        let connection = object(&data, "search").ok_or_else(unexpected)?;
        all.extend(search_nodes(&connection));
        match next_page(&connection) {
            Some(cursor) => after = Some(cursor),
            None => break,
        }
    }
    Ok(all)
}

pub(crate) fn search_nodes(connection: &JsonObject) -> Vec<Light> {
    nodes(connection).filter_map(|node| light(&node)).collect()
}

/// Which of `repos` the account can read: one query with an alias per
/// repository, `null` for the others.
pub fn readable(client: &Client, token: &str, repos: &[String]) -> Result<Vec<bool>, GqlError> {
    let mut result = Vec::with_capacity(repos.len());
    for batch in repos.chunks(50) {
        let fields: Vec<String> = batch
            .iter()
            .enumerate()
            .filter_map(|(i, repo)| {
                let (owner, name) = repo.split_once('/')?;
                Some(format!("r{i}: repository(owner: {}, name: {}) {{ id }}", quote(owner), quote(name)))
            })
            .collect();
        let data = query(client, token, &format!("{{ {} }}", fields.join(" ")), "{}", true)?;
        result.extend((0..batch.len()).map(|i| object(&data, &format!("r{i}")).is_some()));
    }
    Ok(result)
}

const COMMON: &str = "... on IssueComment { createdAt url author { login } } \
    ... on AssignedEvent { createdAt actor { login } assignee { ... on User { login } } }";
const PR_ONLY: &str = "... on PullRequestReview { submittedAt createdAt url author { login } } \
    ... on PullRequestCommit { commit { committedDate author { user { login } } committer { user { login } } } } \
    ... on HeadRefForcePushedEvent { createdAt actor { login } } \
    ... on ReviewRequestedEvent { createdAt actor { login } requestedReviewer { __typename ... on User { login } } }";

/// The last events of each item (node ids), `TIMELINE_BATCH` at a time.
/// `None` for an item GitHub could not give: the others are kept.
pub fn timelines(client: &Client, token: &str, ids: &[String]) -> Result<Vec<Option<Timeline>>, GqlError> {
    timelines_with(client, token, ids, false)
}

/// The timelines of GitHub issues, with the issue's text and its comments'
/// (spec GHI, design D6).
pub fn issue_timelines(client: &Client, token: &str, ids: &[String]) -> Result<Vec<Option<Timeline>>, GqlError> {
    timelines_with(client, token, ids, true)
}

fn timelines_with(client: &Client, token: &str, ids: &[String], texts: bool) -> Result<Vec<Option<Timeline>>, GqlError> {
    let mut result = Vec::with_capacity(ids.len());
    for batch in ids.chunks(TIMELINE_BATCH) {
        let (text, variables) = timelines_query(batch, texts);
        let data = query(client, token, &text, &variables, true)?;
        result.extend(batch_events(&data, batch.len()));
    }
    Ok(result)
}

/// `texts`: an issue's text and its comments' are read too, for its mentions
/// (spec GHI, design D5).
pub(crate) fn timelines_query(ids: &[String], texts: bool) -> (String, String) {
    // GitHub refuses the pull request event types on an issue (T1).
    let (body, comment_body) = if texts { ("body ", "... on IssueComment { body } ") } else { ("", "") };
    let issue = format!(
        "{body}timelineItems(last: {EVENTS}, itemTypes: [ISSUE_COMMENT, ASSIGNED_EVENT]) {{ nodes {{ __typename {comment_body}{COMMON} }} }}"
    );
    let pull = format!(
        "timelineItems(last: {EVENTS}, itemTypes: [ISSUE_COMMENT, PULL_REQUEST_REVIEW, PULL_REQUEST_COMMIT, HEAD_REF_FORCE_PUSHED_EVENT, REVIEW_REQUESTED_EVENT, ASSIGNED_EVENT]) {{ nodes {{ __typename {COMMON} {PR_ONLY} }} }}"
    );
    let text = format!(
        "query($ids: [ID!]!) {{ nodes(ids: $ids) {{ __typename ... on Issue {{ {issue} }} ... on PullRequest {{ {pull} }} }} }}"
    );
    let list: Vec<String> = ids.iter().map(|id| quote(id)).collect();
    (text, format!("{{\"ids\":[{}]}}", list.join(",")))
}

pub(crate) fn batch_events(data: &JsonObject, count: usize) -> Vec<Option<Timeline>> {
    let array = data.GetNamedArray(&HSTRING::from("nodes")).ok();
    (0..count)
        .map(|index| {
            let node = array.as_ref()?.GetObjectAt(index as u32).ok()?;
            let connection = object(&node, "timelineItems")?;
            Some(Timeline { body: string(&node, "body"), events: nodes(&connection).filter_map(|event| event_of(&event)).collect() })
        })
        .collect()
}

fn light(node: &JsonObject) -> Option<Light> {
    let kind = match string(node, "__typename").as_str() {
        "Issue" => Kind::Issue,
        "PullRequest" => Kind::PullRequest,
        _ => return None,
    };
    let id = string(node, "id");
    if id.is_empty() {
        return None;
    }
    Some(Light {
        id,
        kind,
        repo: object(node, "repository").map(|repo| string(&repo, "nameWithOwner")).unwrap_or_default(),
        number: number(node, "number"),
        title: string(node, "title"),
        url: string(node, "url"),
        // A deleted user is `null`: "ghost" on GitHub, never the user.
        author: login_of(node, "author"),
        created_at: string(node, "createdAt"),
        updated_at: string(node, "updatedAt"),
        assignees: object(node, "assignees").map(|connection| nodes(&connection).map(|user| string(&user, "login")).collect()).unwrap_or_default(),
    })
}

fn login_of(node: &JsonObject, name: &str) -> String {
    object(node, name).map(|user| string(&user, "login")).unwrap_or_default()
}

fn event_of(node: &JsonObject) -> Option<Event> {
    let event = |kind, at: String, by: Vec<String>, url: String, target: Option<String>| Event { kind, at, by, url, target, body: string(node, "body") };
    let created = string(node, "createdAt");
    Some(match string(node, "__typename").as_str() {
        "IssueComment" => event(EventKind::Comment, created, vec![login_of(node, "author")], string(node, "url"), None),
        "PullRequestReview" => {
            // A pending review has no `submittedAt` and is seen by its author only.
            let submitted = string(node, "submittedAt");
            let at = if submitted.is_empty() { created } else { submitted };
            event(EventKind::Review, at, vec![login_of(node, "author")], string(node, "url"), None)
        }
        "PullRequestCommit" => {
            let commit = object(node, "commit")?;
            let user = |role: &str| object(&commit, role).map(|person| login_of(&person, "user")).unwrap_or_default();
            event(EventKind::Commit, string(&commit, "committedDate"), vec![user("author"), user("committer")], String::new(), None)
        }
        "HeadRefForcePushedEvent" => event(EventKind::ForcePush, created, vec![login_of(node, "actor")], String::new(), None),
        "ReviewRequestedEvent" => {
            let reviewer = object(node, "requestedReviewer");
            let target = reviewer.filter(|r| string(r, "__typename") == "User").map(|r| string(&r, "login"));
            event(EventKind::ReviewRequested, created, vec![login_of(node, "actor")], String::new(), target)
        }
        "AssignedEvent" => {
            let target = Some(login_of(node, "assignee")).filter(|login| !login.is_empty());
            event(EventKind::Assigned, created, vec![login_of(node, "actor")], String::new(), target)
        }
        _ => return None,
    })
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

pub(crate) fn parse(text: &str) -> Option<JsonObject> {
    JsonObject::Parse(&HSTRING::from(text)).ok()
}

/// A member that is an object; `None` when absent or `null`.
pub(crate) fn object(parent: &JsonObject, name: &str) -> Option<JsonObject> {
    let value = parent.GetNamedValue(&HSTRING::from(name)).ok()?;
    if value.ValueType().ok()? != JsonValueType::Object {
        return None;
    }
    value.GetObject().ok()
}

pub(crate) fn string(parent: &JsonObject, name: &str) -> String {
    match parent.GetNamedValue(&HSTRING::from(name)) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::String) => value.GetString().map(|s| s.to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

pub(crate) fn number(parent: &JsonObject, name: &str) -> u32 {
    match parent.GetNamedValue(&HSTRING::from(name)) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::Number) => value.GetNumber().unwrap_or(0.0) as u32,
        _ => 0,
    }
}

fn boolean(parent: &JsonObject, name: &str) -> bool {
    match parent.GetNamedValue(&HSTRING::from(name)) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::Boolean) => value.GetBoolean().unwrap_or(false),
        _ => false,
    }
}

/// A JSON string literal.
pub(crate) fn quote(text: &str) -> String {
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

    /// A search answer recorded on github.com in T1, cut to two items.
    const SEARCH: &str = r#"{"data":{"search":{"nodes":[
        {"__typename":"PullRequest","id":"PR_kwDOQ","number":63,"title":"feat: GitLab","url":"https://github.com/willoucom/notch/pull/63","createdAt":"2026-12-01T10:00:00Z","updatedAt":"2026-12-09T22:15:03Z","author":{"login":"willoucom"},"repository":{"nameWithOwner":"willoucom/notch"}},
        {"__typename":"Issue","id":"I_kwDOQ","number":34,"title":"Authenticode","url":"https://github.com/willoucom/notch/issues/34","createdAt":"2026-11-02T08:00:00Z","updatedAt":"2026-12-03T09:00:00Z","author":null,"repository":{"nameWithOwner":"willoucom/notch"}},
        {}],"pageInfo":{"hasNextPage":true,"endCursor":"Y3Vyc29yOjI="}}}}"#;

    /// A pull request timeline recorded in T1 (willoucom/notch-probe), cut.
    const TIMELINE: &str = r#"{"data":{"nodes":[
        {"__typename":"PullRequest","timelineItems":{"nodes":[
            {"__typename":"ReviewRequestedEvent","createdAt":"2026-12-10T01:20:00Z","actor":{"login":"github-actions"},"requestedReviewer":{"__typename":"User","login":"willoucom"}},
            {"__typename":"ReviewRequestedEvent","createdAt":"2026-12-10T01:20:01Z","actor":{"login":"github-actions"},"requestedReviewer":{"__typename":"Team"}},
            {"__typename":"IssueComment","createdAt":"2026-12-10T01:21:00Z","url":"https://github.com/willoucom/notch-probe/pull/3#issuecomment-1","author":{"login":"github-actions"}},
            {"__typename":"PullRequestReview","submittedAt":"2026-12-10T01:22:00Z","createdAt":"2026-12-10T01:21:59Z","url":"https://github.com/willoucom/notch-probe/pull/3#pullrequestreview-2","author":{"login":"github-actions"}},
            {"__typename":"PullRequestCommit","commit":{"committedDate":"2026-12-10T01:23:00Z","author":{"user":null},"committer":{"user":{"login":"web-flow"}}}},
            {"__typename":"HeadRefForcePushedEvent","createdAt":"2026-12-10T01:24:00Z","actor":{"login":"willoucom"}},
            {"__typename":"AssignedEvent","createdAt":"2026-12-10T01:25:00Z","actor":{"login":"github-actions"},"assignee":{"login":"willoucom"}},
            {"__typename":"SomethingElse"}]}},
        null]}}"#;

    #[test]
    fn parses_a_search_answer() {
        let data = data(&parse(SEARCH).unwrap(), 200, false).unwrap();
        let connection = object(&data, "search").unwrap();
        let items = search_nodes(&connection);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].kind, Kind::PullRequest);
        assert_eq!((items[0].repo.as_str(), items[0].number), ("willoucom/notch", 63));
        assert_eq!(items[0].author, "willoucom");
        assert_eq!(items[0].updated_at, "2026-12-09T22:15:03Z");
        assert_eq!(items[1].kind, Kind::Issue);
        assert_eq!(items[1].author, "");
        assert_eq!(next_page(&connection).as_deref(), Some("Y3Vyc29yOjI="));
    }

    #[test]
    fn parses_a_timeline_answer() {
        let data = data(&parse(TIMELINE).unwrap(), 200, true).unwrap();
        let events = batch_events(&data, 2);
        assert_eq!(events[1], None);
        let events = &events[0].as_ref().unwrap().events;
        let kinds: Vec<EventKind> = events.iter().map(|e| e.kind).collect();
        use EventKind::*;
        assert_eq!(kinds, [ReviewRequested, ReviewRequested, Comment, Review, Commit, ForcePush, Assigned]);
        assert_eq!(events[0].target.as_deref(), Some("willoucom"));
        assert_eq!(events[1].target, None);
        assert_eq!(events[2].url, "https://github.com/willoucom/notch-probe/pull/3#issuecomment-1");
        assert_eq!(events[3].at, "2026-12-10T01:22:00Z");
        assert_eq!(events[4].by, ["", "web-flow"]);
        assert_eq!(events[5].by, ["willoucom"]);
        assert_eq!(events[6].target.as_deref(), Some("willoucom"));
    }

    #[test]
    fn errors_and_partial_answers() {
        let refused = parse(r#"{"message":"API rate limit exceeded"}"#).unwrap();
        assert_eq!(data(&refused, 403, false), Err(GqlError::Unavailable("HTTP 403 API rate limit exceeded".into())));
        let partial = parse(r#"{"data":{"r0":{"id":"R_1"},"r1":null},"errors":[{"type":"NOT_FOUND","message":"Could not resolve"}]}"#).unwrap();
        assert!(data(&partial, 200, false).is_err());
        let kept = data(&partial, 200, true).unwrap();
        assert!(object(&kept, "r0").is_some() && object(&kept, "r1").is_none());
    }

    #[test]
    fn queries_of_the_design() {
        // Design "Queries", step 1: one search per role.
        let searches = role_searches("octo");
        assert_eq!(searches[0].0, "is:open author:octo");
        assert_eq!(searches[1].0, "is:open assignee:octo");
        assert_eq!(searches[2].0, "is:open is:pr review-requested:octo");
        assert!(searches[2].1.review_requested && !searches[2].1.author);
        // Step 2: a batch of repositories in one search.
        assert_eq!(watched_search(&["a/b".into(), "c/d".into()]), "is:issue is:open sort:updated-desc repo:a/b repo:c/d");
        // Step 4: the issue list holds only the types GitHub accepts on an issue.
        let (text, variables) = timelines_query(&["I_1".into(), "PR_2".into()], false);
        assert!(text.contains("... on Issue { timelineItems(last: 50, itemTypes: [ISSUE_COMMENT, ASSIGNED_EVENT])"));
        assert!(!text.contains("body"));
        assert_eq!(variables, r#"{"ids":["I_1","PR_2"]}"#);
        // Spec GHI, design D6: the texts only in GitHub issues' timelines.
        let (text, _) = timelines_query(&["I_1".into()], true);
        assert!(text.contains("... on Issue { body timelineItems(last: 50, itemTypes: [ISSUE_COMMENT, ASSIGNED_EVENT]) { nodes { __typename ... on IssueComment { body } "));
    }

    /// An issue search answer and an issue timeline, cut from the answers of
    /// spec GHI T1 (a comment mentioning the user, an assignment).
    const ISSUE_SEARCH: &str = r#"{"data":{"search":{"nodes":[
        {"__typename":"Issue","id":"I_4","number":4,"title":"Assigned","url":"https://github.com/acme/probe/issues/4","createdAt":"2026-12-12T15:44:07Z","updatedAt":"2026-12-12T15:44:26Z","author":{"login":"someone-else"},"repository":{"nameWithOwner":"acme/probe"},"assignees":{"nodes":[{"login":"octo"}]}}],
        "pageInfo":{"hasNextPage":false}}}}"#;
    const ISSUE_TIMELINE: &str = r#"{"data":{"nodes":[
        {"__typename":"Issue","body":"No mention here.","timelineItems":{"nodes":[
            {"__typename":"IssueComment","createdAt":"2026-12-12T15:44:04Z","url":"https://github.com/acme/probe/issues/3#issuecomment-1","body":"Pinging @octo in a comment.","author":{"login":"someone-else"}}]}}]}}"#;

    #[test]
    fn parses_an_issue_with_its_assignees_and_texts() {
        // GHI AC5: the comment's text, where the mention is read.
        let data = data(&parse(ISSUE_SEARCH).unwrap(), 200, false).unwrap();
        let issues = search_nodes(&object(&data, "search").unwrap());
        assert_eq!((issues[0].kind, issues[0].assignees.as_slice()), (Kind::Issue, ["octo".to_string()].as_slice()));
        let data = super::data(&parse(ISSUE_TIMELINE).unwrap(), 200, true).unwrap();
        let timeline = batch_events(&data, 1).remove(0).unwrap();
        assert_eq!(timeline.body, "No mention here.");
        assert_eq!(timeline.events[0].body, "Pinging @octo in a comment.");
        assert_eq!(timeline.events[0].by, ["someone-else"]);
    }
}
