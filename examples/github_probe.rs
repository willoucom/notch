//! Checks the GitHub component's access end to end (spec GHB, design "Risks
//! checked first"). Prints no token.
//!
//!     cargo run --example github_probe                          # device flow sign-in
//!     cargo run --example github_probe -- refresh               # refresh of the kept token
//!     cargo run --example github_probe -- searches [repo ...]   # the searches of design "Queries"
//!     cargo run --example github_probe -- item <owner/name> <number>   # updatedAt and timeline
//!     cargo run --example github_probe -- repos <n>             # a watched-repository search with n repo: qualifiers
//!     cargo run --example github_probe -- issues                # the issue searches of spec ISS (design D7)
//!     cargo run --example github_probe -- issue <owner/name> <number>  # assignees, bodies, mentions, updatedAt
//!
//! The client ID comes from `secrets/github.enc.env` through `build.rs`
//! (`NOTCH_GITHUB_CLIENT_ID`). The sign-in keeps its token in the Credential
//! Manager (`Notch/GitHubProbe/github.com`), so that the next runs start from it.

#![allow(dead_code)]

#[path = "../src/http.rs"]
mod http;
#[path = "../src/storage.rs"]
mod storage;
#[path = "../src/fixed_data/mod.rs"]
mod fixed_data;
#[path = "../src/credentials.rs"]
mod credentials;

use std::time::{Duration, Instant};

use http::Client;
use windows::Data::Json::{JsonArray, JsonObject, JsonValueType};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

const PREFIX: &str = "GitHubProbe/";
const ADDRESS: &str = "github.com";
const CLIENT_ID: Option<&str> = option_env!("NOTCH_GITHUB_CLIENT_ID");
const SCOPES: &str = "repo read:org";
const GRAPHQL: &str = "https://api.github.com/graphql";

fn main() {
    if let Err(message) = run() {
        eprintln!("FAILED: {message}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| format!("RoInitialize: {e}"))?;
    let client = Client::new().map_err(|e| format!("WinHTTP: {e}"))?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str).unwrap_or("signin") {
        "signin" => {
            let token = sign_in(&client)?;
            let login = viewer(&client, &token)?;
            println!("viewer: {login}");
            Ok(())
        }
        "searches" => searches(&client, &kept()?, &args[1..]),
        "refresh" => refresh(&client),
        "item" => {
            let (Some(repo), Some(num)) = (args.get(1), args.get(2)) else { return Err("item <owner/name> <number>".into()) };
            item(&client, &kept()?, repo, num)
        }
        "repos" => {
            let n: usize = args.get(1).and_then(|n| n.parse().ok()).ok_or("repos <n>")?;
            repos(&client, &kept()?, n)
        }
        "issues" => issues(&client, &kept()?),
        "issue" => {
            let (Some(repo), Some(num)) = (args.get(1), args.get(2)) else { return Err("issue <owner/name> <number>".into()) };
            issue(&client, &kept()?, repo, num)
        }
        other => Err(format!("unknown mode {other}")),
    }
}

/// Risk "Device flow".
fn sign_in(client: &Client) -> Result<String, String> {
    let client_id = CLIENT_ID.filter(|id| !id.is_empty()).ok_or("NOTCH_GITHUB_CLIENT_ID was not decrypted by build.rs")?;
    let response = client
        .post_form("https://github.com/login/device/code", &format!("client_id={client_id}&scope={}", SCOPES.replace(' ', "%20")))
        .map_err(|e| format!("device code: {e}"))?;
    let json = parse(&response.body).map_err(|_| format!("device code: HTTP {} not JSON: {}", response.status, response.body))?;
    if response.status != 200 || string(&json, "device_code").is_empty() {
        return Err(format!("device code: HTTP {} {}", response.status, stringify(&json)));
    }
    let device_code = string(&json, "device_code");
    let uri = string(&json, "verification_uri");
    let mut interval = number(&json, "interval").max(1.0) as u64;
    let expires = Instant::now() + Duration::from_secs(number(&json, "expires_in") as u64);
    println!("device code: HTTP 200, verification_uri={uri}, expires_in={}, interval={interval}", number(&json, "expires_in"));
    println!();
    println!("    Type this code on GitHub's page: {}", string(&json, "user_code"));
    println!();
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(uri), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
    let body = format!("client_id={client_id}&device_code={device_code}&grant_type=urn:ietf:params:oauth:grant-type:device_code");
    let mut pending = 0;
    loop {
        if Instant::now() > expires {
            return Err("expired before the user accepted".into());
        }
        std::thread::sleep(Duration::from_secs(interval));
        let response = client.post_form("https://github.com/login/oauth/access_token", &body).map_err(|e| format!("token: {e}"))?;
        let json = parse(&response.body).map_err(|_| format!("token: HTTP {} not JSON", response.status))?;
        match string(&json, "error").as_str() {
            "" => {
                let token = string(&json, "access_token");
                println!(
                    "token: HTTP {} after {pending} pending answers, token_type={} scope={} refresh_token={} expires_in={} refresh_token_expires_in={}",
                    response.status,
                    string(&json, "token_type"),
                    string(&json, "scope"),
                    if string(&json, "refresh_token").is_empty() { "no" } else { "yes" },
                    raw(&json, "expires_in"),
                    raw(&json, "refresh_token_expires_in"),
                );
                let size = credentials::save(PREFIX, ADDRESS, &format!("{token}\n{}", string(&json, "refresh_token")))
                    .map_err(|e| format!("store: {e}"))?;
                println!("token kept ({size} bytes encrypted)");
                return Ok(token);
            }
            "authorization_pending" => pending += 1,
            "slow_down" => {
                interval = number(&json, "interval").max(interval as f64 + 5.0) as u64;
                println!("slow_down: interval now {interval}");
            }
            error => return Err(format!("token: HTTP {} {error} {}", response.status, string(&json, "error_description"))),
        }
    }
}

/// The kept access token.
fn kept() -> Result<String, String> {
    Ok(kept_pair()?.0)
}

/// The kept access and refresh tokens.
fn kept_pair() -> Result<(String, String), String> {
    let blob = credentials::load_all(PREFIX)
        .into_iter()
        .find(|(address, _)| address == ADDRESS)
        .map(|(_, blob)| blob)
        .ok_or("no kept token: run the sign-in first")?;
    let (access, refresh) = blob.split_once('\n').unwrap_or((&blob, ""));
    Ok((access.to_string(), refresh.to_string()))
}

/// Risk "Token expiry": a refresh without client secret, the rotation of the
/// refresh token, and the old tokens refused afterwards.
fn refresh(client: &Client) -> Result<(), String> {
    let client_id = CLIENT_ID.filter(|id| !id.is_empty()).ok_or("NOTCH_GITHUB_CLIENT_ID was not decrypted by build.rs")?;
    let (old_access, old_refresh) = kept_pair()?;
    if old_refresh.is_empty() {
        return Err("no kept refresh token: run the sign-in again".into());
    }
    let body = format!("client_id={client_id}&grant_type=refresh_token&refresh_token={old_refresh}");
    let response = client.post_form("https://github.com/login/oauth/access_token", &body).map_err(|e| format!("refresh: {e}"))?;
    let json = parse(&response.body).map_err(|_| format!("refresh: HTTP {} not JSON", response.status))?;
    if !string(&json, "error").is_empty() {
        return Err(format!("refresh: HTTP {} {} {}", response.status, string(&json, "error"), string(&json, "error_description")));
    }
    let access = string(&json, "access_token");
    let new_refresh = string(&json, "refresh_token");
    println!(
        "refresh: HTTP {} without client secret, expires_in={} new refresh token={}",
        response.status,
        raw(&json, "expires_in"),
        if new_refresh.is_empty() { "no" } else if new_refresh == old_refresh { "same" } else { "rotated" }
    );
    credentials::save(PREFIX, ADDRESS, &format!("{access}\n{new_refresh}")).map_err(|e| format!("store: {e}"))?;
    println!("new access token: viewer {}", viewer(client, &access)?);
    let again = client.post_form("https://github.com/login/oauth/access_token", &body).map_err(|e| format!("refresh: {e}"))?;
    let again = parse(&again.body).map_err(|_| "refresh again: not JSON")?;
    println!("old refresh token again: error={}", string(&again, "error"));
    match graphql(client, &old_access, "{ viewer { login } }", "{}") {
        Ok(_) => println!("old access token: still accepted"),
        Err(error) => println!("old access token: refused ({})", error.chars().take(80).collect::<String>()),
    }
    Ok(())
}

fn viewer(client: &Client, token: &str) -> Result<String, String> {
    let data = graphql(client, token, "{ viewer { login } rateLimit { limit remaining cost } }", "{}")?;
    print_rate(&data);
    Ok(string(&data.GetNamedObject(&HSTRING::from("viewer")).map_err(|_| "no viewer")?, "login"))
}

const LIGHT: &str = "... on Issue { id number title url createdAt updatedAt author { login } repository { nameWithOwner } } \
                     ... on PullRequest { id number title url createdAt updatedAt author { login } repository { nameWithOwner } }";

/// Risks "Searches", "Rate limit".
fn searches(client: &Client, token: &str, watched: &[String]) -> Result<(), String> {
    let login = viewer(client, token)?;
    println!("viewer: {login}");
    let mut queries = vec![
        format!("is:open author:{login}"),
        format!("is:open assignee:{login}"),
        format!("is:open is:pr review-requested:{login}"),
        format!("is:open is:pr user-review-requested:{login}"),
        format!("is:open is:pr team-review-requested:{login}"),
    ];
    if !watched.is_empty() {
        let repos: Vec<String> = watched.iter().map(|r| format!("repo:{r}")).collect();
        queries.push(format!("is:issue is:open {} created:>=2020-01-01", repos.join(" ")));
    }
    for query in queries {
        search(client, token, &query, true)?;
    }
    Ok(())
}

fn search(client: &Client, token: &str, query: &str, list: bool) -> Result<usize, String> {
    let gql = format!(
        "query($q: String!) {{ search(type: ISSUE, query: $q, first: 100) {{ issueCount nodes {{ __typename {LIGHT} }} pageInfo {{ hasNextPage }} }} rateLimit {{ cost remaining }} }}"
    );
    let started = Instant::now();
    let data = graphql(client, token, &gql, &format!("{{\"q\":{}}}", quote(query)));
    let elapsed = started.elapsed().as_millis();
    let data = match data {
        Ok(data) => data,
        Err(error) => {
            println!("search [{query}] ({} chars): {error}", query.len());
            return Ok(0);
        }
    };
    let search = data.GetNamedObject(&HSTRING::from("search")).map_err(|_| "no search")?;
    let count = number(&search, "issueCount") as usize;
    let rate = data.GetNamedObject(&HSTRING::from("rateLimit")).map_err(|_| "no rateLimit")?;
    println!(
        "search [{query}] ({} chars): {count} results, cost {} remaining {}, {elapsed} ms",
        query.len(),
        number(&rate, "cost"),
        number(&rate, "remaining")
    );
    if list {
        for node in array(&search, "nodes") {
            let repo = node.GetNamedObject(&HSTRING::from("repository")).map(|r| string(&r, "nameWithOwner")).unwrap_or_default();
            println!(
                "    {} {repo}#{} updated {} by {}",
                string(&node, "__typename"),
                number(&node, "number"),
                string(&node, "updatedAt"),
                node.GetNamedObject(&HSTRING::from("author")).map(|a| string(&a, "login")).unwrap_or_default()
            );
        }
    }
    Ok(count)
}

/// Risks "`updatedAt`", "Commit pushed": the item's light fields and timeline.
fn item(client: &Client, token: &str, repo: &str, num: &str) -> Result<(), String> {
    let (owner, name) = repo.split_once('/').ok_or("owner/name")?;
    let common = "... on IssueComment { createdAt url author { login } } \
        ... on AssignedEvent { createdAt actor { login } assignee { ... on User { login } } }";
    let pr_only = "... on PullRequestReview { submittedAt createdAt state url author { login } } \
        ... on PullRequestCommit { commit { oid committedDate authoredDate author { user { login } } committer { user { login } } } } \
        ... on HeadRefForcePushedEvent { createdAt actor { login } } \
        ... on ReviewRequestedEvent { createdAt actor { login } requestedReviewer { __typename ... on User { login } ... on Team { slug } } }";
    // Issues have no review, commit or review request events.
    let issue_events = format!("timelineItems(last: 50, itemTypes: [ISSUE_COMMENT, ASSIGNED_EVENT]) {{ totalCount nodes {{ __typename {common} }} }}");
    let pr_events = format!(
        "timelineItems(last: 50, itemTypes: [ISSUE_COMMENT, PULL_REQUEST_REVIEW, PULL_REQUEST_COMMIT, HEAD_REF_FORCE_PUSHED_EVENT, REVIEW_REQUESTED_EVENT, ASSIGNED_EVENT]) {{ totalCount nodes {{ __typename {common} {pr_only} }} }}"
    );
    let gql = format!(
        "query($o: String!, $n: String!, $i: Int!) {{ repository(owner: $o, name: $n) {{ issueOrPullRequest(number: $i) {{ __typename \
         ... on Issue {{ id title updatedAt {issue_events} }} ... on PullRequest {{ id title updatedAt {pr_events} }} }} }} rateLimit {{ cost remaining }} }}"
    );
    let variables = format!("{{\"o\":{},\"n\":{},\"i\":{num}}}", quote(owner), quote(name));
    let data = graphql(client, token, &gql, &variables)?;
    print_rate(&data);
    let node = data
        .GetNamedObject(&HSTRING::from("repository"))
        .and_then(|r| r.GetNamedObject(&HSTRING::from("issueOrPullRequest")))
        .map_err(|_| "no such item")?;
    println!("{} {} updatedAt={} title={}", string(&node, "__typename"), string(&node, "id"), string(&node, "updatedAt"), string(&node, "title"));
    let timeline = node.GetNamedObject(&HSTRING::from("timelineItems")).map_err(|_| "no timeline")?;
    println!("timeline: {} events", number(&timeline, "totalCount"));
    for event in array(&timeline, "nodes") {
        let mut copy = stringify(&event);
        copy.truncate(400);
        println!("    {copy}");
    }
    Ok(())
}

/// Risk "Searches": how many `repo:` qualifiers one search accepts, with the
/// viewer's own repositories.
fn repos(client: &Client, token: &str, n: usize) -> Result<(), String> {
    let data = graphql(client, token, "{ viewer { repositories(first: 100, orderBy: {field: PUSHED_AT, direction: DESC}) { nodes { nameWithOwner } } } }", "{}")?;
    let list = data
        .GetNamedObject(&HSTRING::from("viewer"))
        .and_then(|v| v.GetNamedObject(&HSTRING::from("repositories")))
        .map_err(|_| "no repositories")?;
    let names: Vec<String> = array(&list, "nodes").iter().map(|r| string(r, "nameWithOwner")).take(n).collect();
    println!("{} repositories", names.len());
    let repos: Vec<String> = names.iter().map(|r| format!("repo:{r}")).collect();
    search(client, token, &format!("is:issue is:open {} created:>=2020-01-01", repos.join(" ")), false)?;
    Ok(())
}

/// Spec ISS, risk "`commenter:` and `mentions:`": what the issue searches find.
fn issues(client: &Client, token: &str) -> Result<(), String> {
    let login = viewer(client, token)?;
    println!("viewer: {login}");
    for query in [format!("is:issue is:open commenter:{login}"), format!("is:issue is:open mentions:{login}")] {
        search(client, token, &query, true)?;
    }
    Ok(())
}

/// Spec ISS, risks "`assignees` and `body`", "`updatedAt`" and "`MentionedEvent`":
/// an issue's assignees, the mentions of the viewer in its body and comments,
/// its `MentionedEvent`s, and the cost of the query with the bodies.
fn issue(client: &Client, token: &str, repo: &str, num: &str) -> Result<(), String> {
    let login = viewer(client, token)?;
    let (owner, name) = repo.split_once('/').ok_or("owner/name")?;
    let gql = "query($o: String!, $n: String!, $i: Int!) { repository(owner: $o, name: $n) { issue(number: $i) { \
        id updatedAt createdAt body author { login } assignees(first: 10) { nodes { login } } \
        timelineItems(last: 50, itemTypes: [ISSUE_COMMENT, ASSIGNED_EVENT, MENTIONED_EVENT]) { nodes { __typename \
        ... on IssueComment { createdAt body author { login } } \
        ... on AssignedEvent { createdAt actor { login } assignee { ... on User { login } } } \
        ... on MentionedEvent { createdAt actor { login } } } } } } rateLimit { cost remaining } }";
    let variables = format!("{{\"o\":{},\"n\":{},\"i\":{num}}}", quote(owner), quote(name));
    let data = graphql(client, token, gql, &variables)?;
    print_rate(&data);
    let node = data
        .GetNamedObject(&HSTRING::from("repository"))
        .and_then(|r| r.GetNamedObject(&HSTRING::from("issue")))
        .map_err(|_| "no such issue")?;
    let author = |object: &JsonObject, field: &str| object.GetNamedObject(&HSTRING::from(field)).map(|a| string(&a, "login")).unwrap_or_default();
    let mention = format!("@{login}");
    println!(
        "Issue {} createdAt={} updatedAt={} author={} body mentions viewer={}",
        string(&node, "id"),
        string(&node, "createdAt"),
        string(&node, "updatedAt"),
        author(&node, "author"),
        string(&node, "body").contains(&mention)
    );
    let assignees = node.GetNamedObject(&HSTRING::from("assignees")).map_err(|_| "no assignees")?;
    let logins: Vec<String> = array(&assignees, "nodes").iter().map(|a| string(a, "login")).collect();
    println!("assignees: {logins:?}");
    let timeline = node.GetNamedObject(&HSTRING::from("timelineItems")).map_err(|_| "no timeline")?;
    for event in array(&timeline, "nodes") {
        match string(&event, "__typename").as_str() {
            "IssueComment" => println!(
                "    IssueComment {} by {} mentions viewer={} body {} chars",
                string(&event, "createdAt"),
                author(&event, "author"),
                string(&event, "body").contains(&mention),
                string(&event, "body").chars().count()
            ),
            "MentionedEvent" => println!("    MentionedEvent {} actor {}", string(&event, "createdAt"), author(&event, "actor")),
            _ => {
                let mut copy = stringify(&event);
                copy.truncate(200);
                println!("    {copy}");
            }
        }
    }
    Ok(())
}

fn print_rate(data: &JsonObject) {
    if let Ok(rate) = data.GetNamedObject(&HSTRING::from("rateLimit")) {
        println!("rateLimit: {}", stringify(&rate));
    }
}

fn graphql(client: &Client, token: &str, query: &str, variables: &str) -> Result<JsonObject, String> {
    let body = format!("{{\"query\":{},\"variables\":{variables}}}", quote(query));
    let response = client.post_json(GRAPHQL, token, &body).map_err(|e| e.to_string())?;
    let json = parse(&response.body).map_err(|_| format!("graphql: HTTP {} not JSON: {}", response.status, response.body))?;
    if let Ok(errors) = json.GetNamedArray(&HSTRING::from("errors")) {
        return Err(format!("graphql: HTTP {} {}", response.status, errors.Stringify().map(|s| s.to_string()).unwrap_or_default()));
    }
    json.GetNamedObject(&HSTRING::from("data")).map_err(|_| format!("graphql: HTTP {} no data: {}", response.status, response.body))
}

fn array(object: &JsonObject, name: &str) -> Vec<JsonObject> {
    let Ok(items) = object.GetNamedArray(&HSTRING::from(name)) else { return Vec::new() };
    let items: JsonArray = items;
    (0..items.Size().unwrap_or(0)).filter_map(|i| items.GetObjectAt(i).ok()).collect()
}

fn parse(text: &str) -> Result<JsonObject, ()> {
    JsonObject::Parse(&HSTRING::from(text)).map_err(|_| ())
}

fn stringify(object: &JsonObject) -> String {
    object.Stringify().map(|s| s.to_string()).unwrap_or_default()
}

fn string(object: &JsonObject, name: &str) -> String {
    match object.GetNamedValue(&HSTRING::from(name)) {
        Ok(value) if value.ValueType().ok() == Some(JsonValueType::String) => value.GetString().map(|s| s.to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

fn raw(object: &JsonObject, name: &str) -> String {
    object.GetNamedValue(&HSTRING::from(name)).and_then(|v| v.Stringify()).map(|s| s.to_string()).unwrap_or_default()
}

fn number(object: &JsonObject, name: &str) -> f64 {
    object.GetNamedNumber(&HSTRING::from(name)).unwrap_or(0.0)
}

/// JSON string literal.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
