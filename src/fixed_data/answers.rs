//! The fixed data set (spec SKL, AC52, AC53, design "Data set"): the
//! accounts of fixed-data mode and the answers of the local server. Every
//! time is relative to the launch time, so that two launches on different
//! days show the same rows; names are generic.
//!
//! Self-contained (no `crate::` import, standard library only): also compiled
//! by the local server, `examples/fixed_data/`.

use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

/// GitLab instances of the two fixed accounts; requests to them reach the
/// local server, which tells them apart by their token.
pub const GITLAB_A: &str = "https://gitlab-a.example.test";
pub const GITLAB_B: &str = "https://gitlab-b.example.test";
pub const GITLAB_TOKEN_A: &str = "fixed-data-gitlab-a";
pub const GITLAB_TOKEN_B: &str = "fixed-data-gitlab-b";
/// The user of both GitLab accounts.
pub const GITLAB_USER: &str = "someone";
/// The GitHub account (spec GHB AC25), its refresh token and access token.
pub const GITHUB_USER: &str = "someone";
pub const GITHUB_REFRESH_TOKEN: &str = "fixed-data-github-refresh";
pub const GITHUB_TOKEN: &str = "fixed-data-github";
/// The Google account of each Google component, and its refresh token.
pub const GOOGLE_ADDRESS: &str = "someone@example.test";
pub const GOOGLE_REFRESH_TOKEN: &str = "fixed-data-google";

/// Unread messages of each mailbox: the counter shows `99+`.
pub const UNREAD: u32 = 120;
/// Messages listed by a mailbox (spec MBX).
pub const LISTED: usize = 5;
/// Events after the one in progress, over the next 7 days.
pub const EVENTS: u64 = 20;
/// Merge requests per account in each action column ("Feedback to address",
/// "Updated since your feedback", "To review"): 120 for the two accounts.
pub const PER_ACTION_COLUMN: usize = 20;
/// Merge requests per account in each other column.
pub const PER_OTHER_COLUMN: usize = 12;

/// The kept sign-ins of a credential prefix (`src/credentials.rs`), as
/// `(address, secret)`: one Google account per Google component, two GitLab
/// accounts with personal access tokens (design D7).
pub fn kept_sign_ins(prefix: &str) -> Vec<(String, String)> {
    match prefix {
        "Gmail/" | "GoogleCalendar/" => vec![(GOOGLE_ADDRESS.into(), GOOGLE_REFRESH_TOKEN.into())],
        // `gitlab::store::Kept` encoding: way, base, application ID, secret.
        "GitLab/" => [(GITLAB_A, GITLAB_TOKEN_A), (GITLAB_B, GITLAB_TOKEN_B)]
            .iter()
            .map(|(base, token)| (format!("{GITLAB_USER}@{}", host(base)), format!("token\n{base}\n\n{token}")))
            .collect(),
        // `github::store::Kept` encoding: refresh token, baseline (0: everything is after it).
        "GitHub/" => vec![(GITHUB_USER.into(), format!("{GITHUB_REFRESH_TOKEN}\n0"))],
        _ => Vec::new(),
    }
}

/// An answer of the local server.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub status: u16,
    /// Extra header lines, each ending with `\r\n`.
    pub headers: String,
    pub body: String,
}

impl Answer {
    fn json(body: String) -> Self {
        Self { status: 200, headers: String::new(), body }
    }
}

/// The data set of one launch.
pub struct DataSet {
    /// Seconds since 1970-01-01 UTC.
    launch: u64,
    /// The running version: the update check finds no newer release.
    version: String,
    /// Multiplies the merge requests of each column, to measure what one more
    /// kept merge request costs (`scripts/measure.ps1 -Scale`); 1 by default.
    scale: usize,
    /// The scenario of spec SKL (AC67): the rounds of GitHub issues counted so
    /// far, `None` without `--scenario` (design D16, D17).
    scenario: Option<AtomicUsize>,
}

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

impl DataSet {
    pub fn new(launch: u64, version: &str) -> Self {
        Self { launch, version: version.into(), scale: 1, scenario: None }
    }

    pub fn scaled(self, scale: usize) -> Self {
        Self { scale: scale.max(1), ..self }
    }

    /// GitHub issues answered with the scenario instead of `GITHUB_ISSUES`
    /// (`--scenario`, spec SKL AC67).
    pub fn scenario(self) -> Self {
        Self { scenario: Some(AtomicUsize::new(0)), ..self }
    }

    /// The answer to a request, by method, path (without the query), body and
    /// bearer token; `None` when the data set has none.
    pub fn answer(&self, method: &str, path: &str, body: &str, token: &str) -> Option<Answer> {
        match (method, path) {
            // Microsoft Graph (spec OTK, OTC).
            ("POST", "/v1.0/$batch") => Some(Answer::json(self.graph_inbox())),
            ("GET", "/v1.0/me/calendarView") => Some(Answer::json(self.graph_events())),
            // Google (spec GML, GCL).
            ("POST", "/token") => Some(Answer::json(
                r#"{"access_token":"fixed-data-google-access","expires_in":3600,"token_type":"Bearer"}"#.into(),
            )),
            ("GET", "/gmail/v1/users/me/labels/INBOX") => {
                Some(Answer::json(format!(r#"{{"id":"INBOX","messagesTotal":{UNREAD},"messagesUnread":{UNREAD}}}"#)))
            }
            ("GET", "/gmail/v1/users/me/messages") => Some(Answer::json(gmail_list())),
            ("GET", "/calendar/v3/calendars/primary/events") => Some(Answer::json(self.google_events())),
            // GitHub releases (spec UPD).
            ("GET", "/willoucom/notch/releases/latest") => Some(Answer {
                status: 302,
                headers: format!("Location: https://github.com/willoucom/notch/releases/tag/v{}\r\n", self.version),
                body: String::new(),
            }),
            // GitLab (spec GLB).
            ("POST", "/api/graphql") => self.gitlab(body, token).map(Answer::json),
            // GitHub (spec GHB).
            ("POST", "/login/oauth/access_token") => Some(Answer::json(format!(
                r#"{{"access_token":"{GITHUB_TOKEN}","expires_in":28800,"refresh_token":"{GITHUB_REFRESH_TOKEN}","refresh_token_expires_in":15724800,"token_type":"bearer","scope":"read:org,repo"}}"#
            ))),
            ("POST", "/graphql") if token == GITHUB_TOKEN => self.github(body).map(Answer::json),
            ("GET", path) => {
                let id = path.strip_prefix("/gmail/v1/users/me/messages/")?;
                self.gmail_message(id).map(Answer::json)
            }
            _ => None,
        }
    }

    // --- Mail ---

    /// The listed messages, newest first: `(sender, address, subject, received)`.
    fn messages(&self) -> Vec<(String, String, String, u64)> {
        (0..LISTED)
            .map(|index| {
                let sender = text(&SENDERS[index % SENDERS.len()..], 40);
                let address = format!("sender{index}@example.test");
                let subject = text(&SUBJECTS[index % SUBJECTS.len()..], 120);
                (sender, address, subject, self.launch - (index as u64 * 7 + 3) * MINUTE)
            })
            .collect()
    }

    fn graph_inbox(&self) -> String {
        let values: Vec<String> = self
            .messages()
            .iter()
            .enumerate()
            .map(|(index, (sender, address, subject, received))| {
                format!(
                    r#"{{"id":"message-{index}","subject":{},"from":{{"emailAddress":{{"name":{},"address":{}}}}},"receivedDateTime":"{}","webLink":"https://outlook.office365.com/owa/?ItemID=message-{index}"}}"#,
                    quote(subject),
                    quote(sender),
                    quote(address),
                    iso(*received),
                )
            })
            .collect();
        format!(
            r#"{{"responses":[{{"id":"count","status":200,"body":{{"unreadItemCount":{UNREAD}}}}},{{"id":"latest","status":200,"body":{{"value":[{}]}}}}]}}"#,
            values.join(",")
        )
    }

    fn gmail_message(&self, id: &str) -> Option<String> {
        let index: usize = id.strip_prefix("message-")?.parse().ok()?;
        let (sender, address, subject, received) = self.messages().into_iter().nth(index)?;
        Some(format!(
            r#"{{"id":"{id}","threadId":"{id}","labelIds":["INBOX","UNREAD"],"internalDate":"{}","payload":{{"headers":[{{"name":"From","value":{}}},{{"name":"Subject","value":{}}}]}}}}"#,
            received * 1000,
            quote(&format!("\"{sender}\" <{address}>")),
            quote(&subject),
        ))
    }

    // --- Calendars ---

    /// One event in progress, then `EVENTS` over the next 7 days:
    /// `(title, location, start, end)`.
    fn events(&self) -> Vec<(String, String, u64, u64)> {
        let first = (self.launch - 30 * MINUTE, self.launch + 30 * MINUTE);
        let next = (1..=EVENTS).map(|index| {
            let start = self.launch + index * (7 * DAY - DAY / 2) / EVENTS;
            (start, start + HOUR)
        });
        std::iter::once(first)
            .chain(next)
            .enumerate()
            .map(|(index, (start, end))| {
                (text(&SUBJECTS[index % SUBJECTS.len()..], 100), text(&PLACES[index % PLACES.len()..], 60), start, end)
            })
            .collect()
    }

    fn graph_events(&self) -> String {
        let values: Vec<String> = self
            .events()
            .iter()
            .enumerate()
            .map(|(index, (title, location, start, end))| {
                format!(
                    r#"{{"subject":{},"start":{{"dateTime":"{}","timeZone":"UTC"}},"end":{{"dateTime":"{}","timeZone":"UTC"}},"location":{{"displayName":{}}},"isAllDay":false,"isCancelled":false,"responseStatus":{{"response":"accepted"}},"webLink":"https://outlook.office365.com/owa/?ItemID=event-{index}"}}"#,
                    quote(title),
                    graph_time(*start),
                    graph_time(*end),
                    quote(location),
                )
            })
            .collect();
        format!(r#"{{"value":[{}]}}"#, values.join(","))
    }

    fn google_events(&self) -> String {
        let items: Vec<String> = self
            .events()
            .iter()
            .enumerate()
            .map(|(index, (title, location, start, end))| {
                format!(
                    r#"{{"id":"event-{index}","status":"confirmed","summary":{},"location":{},"start":{{"dateTime":"{}"}},"end":{{"dateTime":"{}"}},"htmlLink":"https://www.google.com/calendar/event?eid=event-{index}"}}"#,
                    quote(title),
                    quote(location),
                    iso(*start),
                    iso(*end),
                )
            })
            .collect();
        format!(r#"{{"items":[{}]}}"#, items.join(","))
    }

    // --- GitLab ---

    fn gitlab(&self, body: &str, token: &str) -> Option<String> {
        let account = match token {
            GITLAB_TOKEN_A => 0,
            GITLAB_TOKEN_B => 1,
            _ => return None,
        };
        if body.contains("currentUser { username }") {
            return Some(format!(r#"{{"data":{{"currentUser":{{"username":"{GITLAB_USER}"}}}}}}"#));
        }
        if body.contains("currentUser { groups(") {
            let nodes: Vec<String> = GROUPS
                .iter()
                .flat_map(|group| {
                    let top = format!("{}-{group}", ACCOUNTS[account]);
                    [
                        format!(r#"{{"fullPath":"{top}","parent":null}}"#),
                        format!(r#"{{"fullPath":"{top}/platform","parent":{{"fullPath":"{top}"}}}}"#),
                    ]
                })
                .collect();
            return Some(format!(
                r#"{{"data":{{"currentUser":{{"groups":{{"nodes":[{}],"pageInfo":{{"hasNextPage":false,"endCursor":null}}}}}}}}}}"#,
                nodes.join(",")
            ));
        }
        if body.contains("mergeRequests(state: opened") {
            let group = variable(body, "path")?;
            let nodes: Vec<String> = self
                .merge_requests(account)
                .iter()
                .filter(|request| request.project.starts_with(&format!("{group}/")))
                .map(|request| self.light(account, request))
                .collect();
            return Some(format!(
                r#"{{"data":{{"group":{{"mergeRequests":{{"nodes":[{}],"pageInfo":{{"hasNextPage":false,"endCursor":null}}}}}}}}}}"#,
                nodes.join(",")
            ));
        }
        if body.contains("mergeRequest(iid: ") {
            let requests = self.merge_requests(account);
            let mut fields = Vec::new();
            for index in 0.. {
                let (Some(path), Some(iid)) = (variable(body, &format!("p{index}")), variable(body, &format!("i{index}")))
                else {
                    break;
                };
                let notes = requests
                    .iter()
                    .find(|request| request.project == path && request.iid.to_string() == iid)
                    .map(|request| self.notes(request))
                    .unwrap_or_default();
                fields.push(format!(r#""m{index}":{{"mergeRequest":{{"notes":{{"nodes":[{notes}]}}}}}}"#));
            }
            return Some(format!(r#"{{"data":{{{}}}}}"#, fields.join(",")));
        }
        None
    }

    /// The open merge requests of an account, column by column.
    fn merge_requests(&self, account: usize) -> Vec<Request> {
        let columns = [
            (Kind::Feedback, PER_ACTION_COLUMN),
            (Kind::Ready, PER_OTHER_COLUMN),
            (Kind::Waiting, PER_OTHER_COLUMN),
            (Kind::Updated, PER_ACTION_COLUMN),
            (Kind::ToReview, PER_ACTION_COLUMN),
            (Kind::WaitingForAuthor, PER_OTHER_COLUMN),
        ];
        let projects = projects(account);
        let mut requests = Vec::new();
        for (kind, count) in columns {
            for _ in 0..count * self.scale {
                let number = requests.len();
                requests.push(Request {
                    kind,
                    number,
                    project: projects[number % projects.len()].clone(),
                    iid: 100 + number,
                    // From 2 hours to about 20 days old.
                    age: 2 * HOUR + (number as u64 * 5 * HOUR),
                });
            }
        }
        requests
    }

    fn light(&self, account: usize, request: &Request) -> String {
        let mine = matches!(request.kind, Kind::Feedback | Kind::Ready | Kind::Waiting);
        let author = if mine { GITLAB_USER } else { PEOPLE[request.number % PEOPLE.len()] };
        let reviewers: Vec<&str> = if mine {
            (0..3).map(|offset| PEOPLE[(request.number + offset) % PEOPLE.len()]).collect()
        } else {
            vec![GITLAB_USER, PEOPLE[(request.number + 1) % PEOPLE.len()], PEOPLE[(request.number + 2) % PEOPLE.len()]]
        };
        // Two approvers that are not the user nor the author, one of them not a reviewer.
        let approvers = [PEOPLE[(request.number + 1) % PEOPLE.len()], PEOPLE[(request.number + 4) % PEOPLE.len()]];
        let approved = request.kind == Kind::Ready;
        let draft = request.kind == Kind::Waiting && request.number.is_multiple_of(2);
        let name = request.project.rsplit('/').next().unwrap_or_default();
        format!(
            r#"{{"id":"gid://gitlab/MergeRequest/{account}{number}","iid":"{iid}","title":{title},"webUrl":"{base}/{project}/-/merge_requests/{iid}","draft":{draft},"createdAt":"{created}","updatedAt":"{updated}","diffHeadSha":"{sha:08x}","userNotesCount":4,"resolvableDiscussionsCount":2,"resolvedDiscussionsCount":0,"approved":{approved},"author":{author},"project":{{"fullPath":"{project}","name":"{name}"}},"approvedBy":{{"nodes":[{approvers}]}},"reviewers":{{"nodes":[{reviewers}]}}}}"#,
            number = request.number,
            iid = request.iid,
            title = quote(&text(&SUBJECTS[request.number % SUBJECTS.len()..], 120)),
            base = [GITLAB_A, GITLAB_B][account],
            project = request.project,
            created = iso(self.launch - request.age),
            updated = iso(self.launch - HOUR),
            sha = 0x1000_0000 + request.number * 7919,
            author = person(author),
            approvers = approvers.iter().map(|username| person(username)).collect::<Vec<_>>().join(","),
            reviewers = reviewers.iter().map(|username| person(username)).collect::<Vec<_>>().join(","),
        )
    }

    /// The notes that put a merge request in its column (`gitlab::facts`,
    /// `components::gitlab::columns`).
    fn notes(&self, request: &Request) -> String {
        let at = |hours: u64| iso(self.launch - hours * HOUR);
        let author = PEOPLE[request.number % PEOPLE.len()];
        let other = PEOPLE[(request.number + 2) % PEOPLE.len()];
        let third = PEOPLE[(request.number + 3) % PEOPLE.len()];
        let notes: Vec<String> = match request.kind {
            // The user pushed, then two people commented in open threads.
            Kind::Feedback => vec![
                push(GITLAB_USER, &at(30)),
                comment(other, &at(20), true, false),
                comment(third, &at(10), true, false),
                comment(other, &at(5), true, false),
            ],
            Kind::Ready | Kind::Waiting => vec![push(GITLAB_USER, &at(30)), comment(other, &at(40), true, true)],
            // The user commented, then the author pushed.
            Kind::Updated => vec![comment(GITLAB_USER, &at(30), true, false), push(author, &at(6))],
            Kind::ToReview => vec![push(author, &at(30)), comment(other, &at(20), false, false)],
            // The author pushed, then the user commented.
            Kind::WaitingForAuthor => vec![push(author, &at(30)), comment(GITLAB_USER, &at(6), true, false)],
        };
        notes.join(",")
    }

    // --- GitHub ---

    /// 7 items, all new (spec GHB AC25): 3 opened by the user, 2 assigned,
    /// 2 pull requests whose review is requested.
    fn github(&self, body: &str) -> Option<String> {
        if body.contains("viewer { login }") {
            return Some(format!(r#"{{"data":{{"viewer":{{"login":"{GITHUB_USER}"}}}}}}"#));
        }
        if body.contains("search(type: ISSUE") {
            let q = variable(body, "q")?;
            // Only GitHub issues' searches find them: GitHub's answers stay as they are.
            let issue_search_only = q.starts_with("is:issue is:open ") && !q.contains("repo:");
            // The scenario's searches find the scenario only.
            let scenario_search = issue_search_only && self.scenario.is_some();
            let items = GITHUB_ITEMS
                .iter()
                .enumerate()
                .filter(|(_, item)| !scenario_search && q.contains(&format!("{}:{GITHUB_USER}", item.search)))
                .map(|(index, item)| self.github_item(index, item));
            let issues: Vec<String> = match &self.scenario {
                Some(rounds) if issue_search_only => {
                    // A round of GitHub issues starts with its `author:` search (design D17).
                    if q.starts_with(&format!("is:issue is:open author:{GITHUB_USER}")) {
                        rounds.fetch_add(1, Ordering::Relaxed);
                    }
                    let round = self.round();
                    SCENARIO.iter().filter(|issue| issue.found(round, &q)).map(|issue| self.scenario_light(issue, round)).collect()
                }
                _ => (0..GITHUB_ISSUES)
                    .filter(|&index| issue_search_only && q.contains(&format!("{}:{GITHUB_USER}", issue_search(index))))
                    .map(|index| self.github_issue(index))
                    .collect(),
            };
            let nodes: Vec<String> = items.chain(issues).collect();
            return Some(format!(
                r#"{{"data":{{"search":{{"nodes":[{}],"pageInfo":{{"hasNextPage":false,"endCursor":null}}}}}}}}"#,
                nodes.join(",")
            ));
        }
        if body.contains("nodes(ids: $ids)") {
            let list = &body[body.find("\"ids\":[")?..];
            let list = &list[..list.find(']')?];
            // The quoted ids, in the order asked, after `"ids":[`.
            let nodes: Vec<String> = list
                .split('"')
                .skip(3)
                .step_by(2)
                .map(|id| {
                    if let Some(index) = id.strip_prefix("GH_").and_then(|n| n.parse::<usize>().ok())
                        && let Some(item) = GITHUB_ITEMS.get(index)
                    {
                        return format!(r#"{{"__typename":"{}","timelineItems":{{"nodes":[{}]}}}}"#, item.typename(), self.github_events(index, item));
                    }
                    if let Some(issue) = id.strip_prefix("GHS_").and_then(|n| n.parse::<u32>().ok()).and_then(|n| SCENARIO.iter().find(|issue| issue.number == n)) {
                        return self.scenario_timeline(issue, self.round());
                    }
                    match id.strip_prefix("GHI_").and_then(|n| n.parse::<usize>().ok()).filter(|&index| index < GITHUB_ISSUES) {
                        Some(index) => {
                            let body = if issue_search(index) == "mentions" { format!("@{GITHUB_USER} can you look at this?") } else { "Steps to reproduce below.".into() };
                            format!(r#"{{"__typename":"Issue","body":"{body}","timelineItems":{{"nodes":[{}]}}}}"#, self.github_issue_events(index))
                        }
                        None => "null".into(),
                    }
                })
                .collect();
            return Some(format!(r#"{{"data":{{"nodes":[{}]}}}}"#, nodes.join(",")));
        }
        None
    }

    /// The scenario's round: the `author:` searches counted, from 1 to
    /// `SCENARIO_ROUNDS` (design D17).
    fn round(&self) -> usize {
        self.scenario.as_ref().map_or(1, |rounds| rounds.load(Ordering::Relaxed).clamp(1, SCENARIO_ROUNDS))
    }

    /// A scenario's time: `seconds` after one hour before the launch.
    fn scenario_at(&self, seconds: u64) -> u64 {
        self.launch - HOUR + seconds
    }

    /// The comments of a scenario issue at a round: author, seconds, text.
    fn scenario_comments(issue: &ScenarioIssue, round: usize) -> Vec<(&'static str, u64, String)> {
        let mut comments = Vec::new();
        match issue.number {
            1 => {
                if round >= 2 {
                    comments.push((PEOPLE[1], 2 * MINUTE, "Seen.".to_string()));
                }
                if round >= 4 {
                    comments.push((GITHUB_USER, 4 * MINUTE, "Answered.".to_string()));
                }
            }
            // Later than #3's comment: the notification's issue at round 3.
            2 if round >= 3 => comments.push((PEOPLE[0], 3 * MINUTE + 30, format!("@{GITHUB_USER} could you look?"))),
            3 if round >= 3 => comments.push((PEOPLE[1], 3 * MINUTE, "Seen.".to_string())),
            _ => {}
        }
        comments
    }

    fn scenario_light(&self, issue: &ScenarioIssue, round: usize) -> String {
        let created = self.launch - issue.created_days * DAY;
        let updated = Self::scenario_comments(issue, round).iter().map(|(_, at, _)| self.scenario_at(*at)).max().unwrap_or(created);
        let (typename, path) = if issue.pull_request { ("PullRequest", "pull") } else { ("Issue", "issues") };
        format!(
            r#"{{"__typename":"{typename}","id":"GHS_{number}","number":{number},"title":"Scenario item {number}","url":"https://github.com/acme/app/{path}/{number}","createdAt":"{}","updatedAt":"{}","author":{{"login":"{}"}},"repository":{{"nameWithOwner":"acme/app"}},"assignees":{{"nodes":[]}}}}"#,
            iso(created),
            iso(updated),
            issue.author,
            number = issue.number,
        )
    }

    fn scenario_timeline(&self, issue: &ScenarioIssue, round: usize) -> String {
        let comments: Vec<String> = Self::scenario_comments(issue, round)
            .iter()
            .map(|(by, at, body)| {
                format!(
                    r#"{{"__typename":"IssueComment","createdAt":"{}","url":"https://github.com/acme/app/issues/{}#issuecomment-{at}","body":{},"author":{{"login":"{by}"}}}}"#,
                    iso(self.scenario_at(*at)),
                    issue.number,
                    quote(body),
                )
            })
            .collect();
        format!(r#"{{"__typename":"Issue","body":"Steps to reproduce below.","timelineItems":{{"nodes":[{}]}}}}"#, comments.join(","))
    }

    /// An issue of spec ISS's fixed data set (see `GITHUB_ISSUES`).
    fn github_issue(&self, index: usize) -> String {
        let repo = ISSUE_REPOS[index % ISSUE_REPOS.len()];
        let number = 200 + index;
        let assignees = if issue_search(index) == "assignee" { format!(r#"{{"login":"{GITHUB_USER}"}}"#) } else { String::new() };
        format!(
            r#"{{"__typename":"Issue","id":"GHI_{index}","number":{number},"title":{},"url":"https://github.com/{repo}/issues/{number}","createdAt":"{}","updatedAt":"{}","author":{{"login":"{}"}},"repository":{{"nameWithOwner":"{repo}"}},"assignees":{{"nodes":[{assignees}]}}}}"#,
            quote(&text(&SUBJECTS[index % SUBJECTS.len()..], 70)),
            iso(self.launch - (index as u64 + 2) * DAY),
            iso(self.github_issue_at(index)),
            PEOPLE[index % PEOPLE.len()],
        )
    }

    /// The latest comment of an issue: one every 7 minutes, the first 5 minutes ago.
    fn github_issue_at(&self, index: usize) -> u64 {
        self.launch - (index as u64 * 7 + 5) * MINUTE
    }

    /// "Reply expected": the user's comment, then someone else's, or a
    /// mention in the body and someone else's comment; "Waiting": someone
    /// else's comment, then the user's; "Assigned to you": no comment.
    fn github_issue_events(&self, index: usize) -> String {
        let other = PEOPLE[(index + 1) % PEOPLE.len()];
        let at = self.github_issue_at(index);
        let repo = ISSUE_REPOS[index % ISSUE_REPOS.len()];
        let number = 200 + index;
        let comment = |by: &str, at: u64| {
            format!(
                r#"{{"__typename":"IssueComment","createdAt":"{}","url":"https://github.com/{repo}/issues/{number}#issuecomment-{at}","body":"Seen.","author":{{"login":"{by}"}}}}"#,
                iso(at)
            )
        };
        match issue_search(index) {
            "mentions" => comment(other, at),
            "assignee" => String::new(),
            _ if index < REPLY_EXPECTED => format!("{},{}", comment(GITHUB_USER, at - HOUR), comment(other, at)),
            _ => format!("{},{}", comment(other, at - HOUR), comment(GITHUB_USER, at)),
        }
    }

    fn github_item(&self, index: usize, item: &GithubItem) -> String {
        let author = if item.search == "author" { GITHUB_USER } else { PEOPLE[index % PEOPLE.len()] };
        let path = if item.typename() == "Issue" { "issues" } else { "pull" };
        format!(
            r#"{{"__typename":"{}","id":"GH_{index}","number":{},"title":{},"url":"https://github.com/{}/{path}/{}","createdAt":"{}","updatedAt":"{}","author":{{"login":"{author}"}},"repository":{{"nameWithOwner":"{}"}}}}"#,
            item.typename(),
            item.number,
            quote(&text(&SUBJECTS[index % SUBJECTS.len()..], 70)),
            item.repo,
            item.number,
            iso(self.launch - 3 * DAY),
            iso(self.github_at(index)),
            item.repo,
        )
    }

    /// When the item became new: one every 9 minutes, the first 4 minutes ago.
    fn github_at(&self, index: usize) -> u64 {
        self.launch - (index as u64 * 9 + 4) * MINUTE
    }

    /// What made it new: a review request for the pull requests to review, two
    /// comments of other people for the others.
    fn github_events(&self, index: usize, item: &GithubItem) -> String {
        let other = PEOPLE[(index + 1) % PEOPLE.len()];
        let at = self.github_at(index);
        if item.search == "review-requested" {
            return format!(
                r#"{{"__typename":"ReviewRequestedEvent","createdAt":"{}","actor":{{"login":"{other}"}},"requestedReviewer":{{"__typename":"User","login":"{GITHUB_USER}"}}}}"#,
                iso(at)
            );
        }
        let path = if item.typename() == "Issue" { "issues" } else { "pull" };
        [at - HOUR, at]
            .iter()
            .map(|at| {
                format!(
                    r#"{{"__typename":"IssueComment","createdAt":"{}","url":"https://github.com/{}/{path}/{}#issuecomment-{at}","author":{{"login":"{other}"}}}}"#,
                    iso(*at),
                    item.repo,
                    item.number,
                )
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// An item of the GitHub account; the search that finds it gives its role.
struct GithubItem {
    search: &'static str,
    pull_request: bool,
    repo: &'static str,
    number: u32,
}

impl GithubItem {
    fn typename(&self) -> &'static str {
        if self.pull_request { "PullRequest" } else { "Issue" }
    }
}

const GITHUB_ITEMS: [GithubItem; 7] = [
    GithubItem { search: "author", pull_request: false, repo: "acme/app", number: 41 },
    GithubItem { search: "author", pull_request: true, repo: "acme/app", number: 57 },
    GithubItem { search: "author", pull_request: true, repo: "acme/api", number: 112 },
    GithubItem { search: "assignee", pull_request: false, repo: "acme/api", number: 98 },
    GithubItem { search: "assignee", pull_request: false, repo: "acme/app", number: 63 },
    GithubItem { search: "review-requested", pull_request: true, repo: "acme/api", number: 120 },
    GithubItem { search: "review-requested", pull_request: true, repo: "acme/app", number: 71 },
];

/// The issues of GitHub issues' fixed data set (spec GHI design
/// "Measurement"), found by its searches only: 110 in "Reply expected" and 12
/// in "Assigned to you", so that its counter shows `99+`, and 12 in "Waiting".
const GITHUB_ISSUES: usize = 134;
const REPLY_EXPECTED: usize = 110;
const ASSIGNED: usize = 12;
const ISSUE_REPOS: [&str; 4] = ["acme/app", "acme/api", "acme/web", "tools/cli"];

/// An item of the scenario of spec SKL (AC67, design "Scenario"), in `acme/app`.
struct ScenarioIssue {
    number: u32,
    author: &'static str,
    pull_request: bool,
    /// Days between its opening and the launch.
    created_days: u64,
}

const SCENARIO_ROUNDS: usize = 5;
const SCENARIO: [ScenarioIssue; 4] = [
    ScenarioIssue { number: 1, author: GITHUB_USER, pull_request: false, created_days: 3 },
    ScenarioIssue { number: 2, author: PEOPLE[0], pull_request: false, created_days: 2 },
    ScenarioIssue { number: 3, author: GITHUB_USER, pull_request: false, created_days: 1 },
    ScenarioIssue { number: 4, author: GITHUB_USER, pull_request: true, created_days: 1 },
];

impl ScenarioIssue {
    /// Whether the search `q` finds it at `round`.
    fn found(&self, round: usize, q: &str) -> bool {
        let author = q.contains(&format!("author:{GITHUB_USER}"));
        match self.number {
            1 => author || (round >= 4 && q.contains(&format!("commenter:{GITHUB_USER}"))),
            2 => round >= 3 && q.contains(&format!("mentions:{GITHUB_USER}")),
            // Closed at round 5.
            3 => author && round < SCENARIO_ROUNDS,
            _ => author,
        }
    }
}

/// The search that finds an issue of `GITHUB_ISSUES`: the assigned ones by
/// `assignee:`, one in two of "Reply expected" by `mentions:`, the others by
/// `commenter:`.
fn issue_search(index: usize) -> &'static str {
    match index {
        _ if index < REPLY_EXPECTED && index % 2 == 1 => "mentions",
        _ if (REPLY_EXPECTED..REPLY_EXPECTED + ASSIGNED).contains(&index) => "assignee",
        _ => "commenter",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Feedback,
    Ready,
    Waiting,
    Updated,
    ToReview,
    WaitingForAuthor,
}

struct Request {
    kind: Kind,
    /// Index among the account's merge requests.
    number: usize,
    /// Project path.
    project: String,
    iid: usize,
    /// Seconds since it was opened.
    age: u64,
}

/// The two accounts' group prefixes.
const ACCOUNTS: [&str; 2] = ["north", "south"];
const GROUPS: [&str; 3] = ["apps", "services", "tools"];

/// 6 projects: one in each group and one in each subgroup.
fn projects(account: usize) -> Vec<String> {
    GROUPS
        .iter()
        .flat_map(|group| {
            let top = format!("{}-{group}", ACCOUNTS[account]);
            [format!("{top}/{group}-core"), format!("{top}/platform/{group}-platform")]
        })
        .collect()
}

const PEOPLE: [&str; 6] = ["alex.martin", "sam.bernard", "robin.petit", "camille.durand", "noa.leroy", "eden.moreau"];

fn person(username: &str) -> String {
    let name: Vec<String> = username
        .split('.')
        .map(|part| part[..1].to_uppercase() + &part[1..])
        .collect();
    format!(r#"{{"username":"{username}","name":"{}"}}"#, name.join(" "))
}

fn push(author: &str, at: &str) -> String {
    format!(
        r#"{{"system":true,"body":"added 2 commits\n\n* 1a2b3c4d - Update the configuration","createdAt":"{at}","author":{},"discussion":{{"id":"push-{at}","resolvable":false,"resolved":false}}}}"#,
        person(author)
    )
}

fn comment(author: &str, at: &str, thread: bool, resolved: bool) -> String {
    format!(
        r#"{{"system":false,"body":"Could this case be covered by a test?","createdAt":"{at}","author":{},"discussion":{{"id":"comment-{author}-{at}","resolvable":{thread},"resolved":{resolved}}}}}"#,
        person(author)
    )
}

fn gmail_list() -> String {
    let ids: Vec<String> =
        (0..LISTED).map(|index| format!(r#"{{"id":"message-{index}","threadId":"message-{index}"}}"#)).collect();
    format!(r#"{{"messages":[{}],"resultSizeEstimate":{UNREAD}}}"#, ids.join(","))
}

const SENDERS: [&str; 8] = ["Alexandra", "Maximilian", "Montgomery-Fitzgerald", "Bartholomew", "Wellington", "Christiansen", "Valentina", "Rosenberg"];
const SUBJECTS: [&str; 12] = [
    "Quarterly", "planning", "review", "of", "the", "platform", "roadmap", "with", "the", "partner", "teams", "and",
];
const PLACES: [&str; 8] = ["Building", "North", "meeting", "room", "Atlantic", "third", "floor", "east wing"];

/// Words of `words`, cycled, joined by spaces, cut to exactly `length` characters.
fn text(words: &[&str], length: usize) -> String {
    let mut text = String::new();
    for word in words.iter().cycle() {
        if text.len() >= length {
            break;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
    }
    text.truncate(length);
    // A cut right after a word would end with a space.
    if text.ends_with(' ') {
        text.pop();
        text.push('.');
    }
    text
}

/// A JSON string.
fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(quoted, "\\u{:04x}", c as u32);
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// The value of a string variable `"name":"value"` of a GraphQL request body.
fn variable(body: &str, name: &str) -> Option<String> {
    let start = body.find(&format!("\"{name}\":\""))? + name.len() + 4;
    let end = body[start..].find('"')?;
    Some(body[start..start + end].to_string())
}

fn host(base: &str) -> &str {
    base.trim_start_matches("https://")
}

/// `2026-12-04T09:05:33Z`.
pub fn iso(seconds: u64) -> String {
    let (year, month, day) = civil(seconds / DAY);
    let time = seconds % DAY;
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", time / HOUR, time % HOUR / MINUTE, time % MINUTE)
}

/// `2026-12-04T09:05:33.0000000`, as Graph gives times with `timeZone` UTC.
fn graph_time(seconds: u64) -> String {
    let iso = iso(seconds);
    format!("{}.0000000", iso.trim_end_matches('Z'))
}

/// Year, month and day of a day count since 1970-01-01 (proleptic Gregorian).
fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

/// A launch time for the tests: 2026-12-09 09:25:33 UTC.
#[cfg(test)]
pub const TEST_LAUNCH: u64 = 1_796_808_333;

/// `TEST_LAUNCH` in 100 ns ticks since 1601-01-01, as the parsers give times.
#[cfg(test)]
pub const TEST_LAUNCH_TICKS: u64 = (TEST_LAUNCH + 11_644_473_600) * 10_000_000;

/// The answer's body, which the data set must have.
#[cfg(test)]
pub fn test_body(method: &str, path: &str, body: &str, token: &str) -> String {
    DataSet::new(TEST_LAUNCH, "1.0.0").answer(method, path, body, token).expect("an answer").body
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The body with its times and dates replaced, so that two launches compare.
    fn without_times(text: &str) -> String {
        let mut out = String::new();
        let mut run = String::new();
        let flush = |run: &mut String, out: &mut String| {
            let digits = run.chars().filter(char::is_ascii_digit).count();
            if run.contains('T') && digits >= 14 {
                out.push_str("<time>");
            } else if digits >= 12 && digits == run.len() {
                out.push_str("<milliseconds>");
            } else {
                out.push_str(run);
            }
            run.clear();
        };
        for c in text.chars() {
            if c.is_ascii_digit() || matches!(c, '-' | ':' | '.' | 'T') {
                run.push(c);
            } else {
                flush(&mut run, &mut out);
                out.push(c);
            }
        }
        flush(&mut run, &mut out);
        out
    }

    #[test]
    fn a_scale_multiplies_the_merge_requests() {
        // SKL design "Server", `--scale=N`: N times the merge requests of a group.
        let request = r#"{"query":"mergeRequests(state: opened","variables":{"path":"south-apps"}}"#;
        let count = |set: DataSet| set.answer("POST", "/api/graphql", request, GITLAB_TOKEN_B).expect("an answer").body.matches(r#""iid""#).count();
        let one = count(DataSet::new(TEST_LAUNCH, "1.0.0"));
        assert!(one > 0);
        assert_eq!(count(DataSet::new(TEST_LAUNCH, "1.0.0").scaled(3)), 3 * one);
        assert_eq!(count(DataSet::new(TEST_LAUNCH, "1.0.0").scaled(0)), one);
    }

    #[test]
    fn two_launches_show_the_same_rows() {
        // SKL AC53: launched on another day, at another hour, only the times differ.
        let first = DataSet::new(TEST_LAUNCH, "1.0.0");
        let later = DataSet::new(TEST_LAUNCH + 3 * DAY + 5 * HOUR + 17 * MINUTE, "1.0.0");
        let requests = [
            ("POST", "/v1.0/$batch", "", ""),
            ("GET", "/v1.0/me/calendarView", "", ""),
            ("GET", "/gmail/v1/users/me/labels/INBOX", "", ""),
            ("GET", "/gmail/v1/users/me/messages", "", ""),
            ("GET", "/gmail/v1/users/me/messages/message-3", "", ""),
            ("GET", "/calendar/v3/calendars/primary/events", "", ""),
            ("POST", "/api/graphql", r#"{"query":"{ currentUser { groups(first: 100) }"}"#, GITLAB_TOKEN_A),
            ("POST", "/api/graphql", r#"{"query":"mergeRequests(state: opened","variables":{"path":"south-apps"}}"#, GITLAB_TOKEN_B),
            (
                "POST",
                "/api/graphql",
                r#"{"query":"mergeRequest(iid: ","variables":{"p0":"north-tools/tools-core","i0":"104","p1":"north-apps/platform/apps-platform","i1":"101"}}"#,
                GITLAB_TOKEN_A,
            ),
        ];
        for (method, path, body, token) in requests {
            let a = first.answer(method, path, body, token).expect("an answer");
            let b = later.answer(method, path, body, token).expect("an answer");
            assert_eq!(without_times(&a.body), without_times(&b.body), "{method} {path}");
        }
    }

    #[test]
    fn unknown_requests_have_no_answer() {
        let data = DataSet::new(TEST_LAUNCH, "1.0.0");
        assert_eq!(data.answer("GET", "/nothing", "", ""), None);
        assert_eq!(data.answer("POST", "/api/graphql", "{ currentUser { username } }", "another-token"), None);
        assert_eq!(data.answer("GET", "/gmail/v1/users/me/messages/message-9", "", ""), None);
    }

    #[test]
    fn the_update_check_finds_the_running_version() {
        // SKL AC52: no newer release, no notification.
        let answer = DataSet::new(TEST_LAUNCH, "2026.12.3").answer("GET", "/willoucom/notch/releases/latest", "", "").unwrap();
        assert_eq!(answer.status, 302);
        assert_eq!(answer.headers, "Location: https://github.com/willoucom/notch/releases/tag/v2026.12.3\r\n");
    }

    #[test]
    fn dates_are_utc() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_796_808_333), "2026-12-09T09:25:33Z");
        assert_eq!(graph_time(1_796_808_333), "2026-12-09T09:25:33.0000000");
    }

    #[test]
    fn texts_have_their_length() {
        assert_eq!(text(&SUBJECTS, 120).len(), 120);
        assert_eq!(text(&SENDERS[2..], 40).len(), 40);
        assert_eq!(quote("a \"b\"\n"), r#""a \"b\"\n""#);
    }

    #[test]
    fn graphql_variables_are_read() {
        let body = r#"{"query":"query($p0: ID!, $i0: String!) { ... }","variables":{"p0":"north-apps/apps-core","i0":"104"}}"#;
        assert_eq!(variable(body, "p0").as_deref(), Some("north-apps/apps-core"));
        assert_eq!(variable(body, "i0").as_deref(), Some("104"));
        assert_eq!(variable(body, "p1"), None);
    }
}
