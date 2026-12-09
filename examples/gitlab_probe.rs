//! Checks the GitLab component's access end to end (spec GLB, design "Risks
//! checked first"). Prints no token.
//!
//!     $env:NOTCH_GITLAB_CLIENT_ID = "<application ID>"
//!     cargo run --example gitlab_probe                    # GitLab.com, browser sign-in
//!     cargo run --example gitlab_probe -- oauth <base>    # an instance, its application ID in NOTCH_GITLAB_CLIENT_ID
//!     cargo run --example gitlab_probe -- port <base>     # browser sign-in with port 7181 instead of 7180
//!     $env:NOTCH_GITLAB_TOKEN = "<personal access token>"
//!     cargo run --example gitlab_probe -- token <base>    # personal access token
//!     cargo run --example gitlab_probe -- mr <base> <project path> <iid>
//!
//! A browser sign-in keeps its refresh token in the Credential Manager
//! (`Notch/GitLabProbe/<host>`), so that the next runs and `mr` start from it.

#![allow(dead_code)]

#[path = "../src/gitlab/http.rs"]
mod http;
#[path = "../src/oauth.rs"]
mod oauth;
#[path = "../src/storage.rs"]
mod storage;
#[path = "../src/fixed_data/mod.rs"]
mod fixed_data;
#[path = "../src/credentials.rs"]
mod credentials;

use std::net::TcpListener;

use http::Client;
use oauth::{CodeError, Pkce, encode, receive_code};
use windows::Data::Json::{JsonObject, JsonValueType};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

const PREFIX: &str = "GitLabProbe/";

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
    let mode = args.first().map(String::as_str).unwrap_or("oauth");
    let base = args.get(1).map(|b| b.trim_end_matches('/').to_string()).unwrap_or_else(|| "https://gitlab.com".into());

    let discovery = discover(&client, &base)?;
    match mode {
        "oauth" | "port" => {
            let client_id = std::env::var("NOTCH_GITLAB_CLIENT_ID").map_err(|_| "NOTCH_GITLAB_CLIENT_ID is not set")?;
            check_client_id(&client, &discovery, &client_id)?;
            let port = if mode == "port" { 7181 } else { 7180 };
            let token = match kept(&base) {
                Some(refresh) if mode == "oauth" => refresh_rotation(&client, &discovery, &client_id, &base, &refresh)?,
                _ => sign_in(&client, &discovery, &client_id, &base, port)?,
            };
            explore(&client, &base, &token)
        }
        "token" => {
            let token = std::env::var("NOTCH_GITLAB_TOKEN").map_err(|_| "NOTCH_GITLAB_TOKEN is not set")?;
            check_token(&client, &base, &token)?;
            explore(&client, &base, &token)
        }
        "mr" => {
            let token = access_token(&client, &discovery, &base)?;
            let project = args.get(2).ok_or("project path missing")?;
            let iid = args.get(3).ok_or("iid missing")?;
            merge_request(&client, &base, &token, project, iid)
        }
        _ => Err(format!("unknown mode {mode}")),
    }
}

struct Discovery {
    authorize: String,
    token: String,
}

/// Design "Adding an account", step 2 (spec AC5).
fn discover(client: &Client, base: &str) -> Result<Discovery, String> {
    let url = format!("{base}/.well-known/openid-configuration");
    let response = client.get(&url, None).map_err(|e| format!("discovery: {e}"))?;
    println!("discovery: HTTP {}", response.status);
    let json = parse(&response.body).map_err(|_| "discovery: not JSON (not a GitLab instance?)")?;
    let authorize = string(&json, "authorization_endpoint");
    let token = string(&json, "token_endpoint");
    println!("  authorization_endpoint {authorize}\n  token_endpoint {token}");
    if authorize.is_empty() || token.is_empty() {
        return Err("discovery: endpoints missing".into());
    }
    Ok(Discovery { authorize, token })
}

/// Risk "Unknown application ID": a code exchange with a dummy code.
fn check_client_id(client: &Client, discovery: &Discovery, client_id: &str) -> Result<(), String> {
    for (label, id) in [("known", client_id), ("unknown", "0000000000000000000000000000000000000000000000000000000000000000")] {
        let body = format!(
            "client_id={}&code=dummy&grant_type=authorization_code&redirect_uri={}&code_verifier={}",
            encode(id),
            encode("http://127.0.0.1:7180/callback"),
            "a".repeat(43)
        );
        let response = client.post_form(&discovery.token, &body).map_err(|e| format!("token: {e}"))?;
        let error = parse(&response.body).map(|json| string(&json, "error")).unwrap_or_else(|_| response.body.clone());
        println!("application ID check, {label} ID: HTTP {} error={error}", response.status);
    }
    Ok(())
}

fn redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/callback")
}

/// Risk "Loopback redirect": browser sign-in with PKCE on a fixed port.
fn sign_in(client: &Client, discovery: &Discovery, client_id: &str, base: &str, port: u16) -> Result<String, String> {
    let pkce = Pkce::new()?;
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("port {port}: {e}"))?;
    let redirect = redirect_uri(port);
    let url = format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope=read_api&code_challenge={}&code_challenge_method=S256&state={}",
        discovery.authorize,
        encode(client_id),
        encode(&redirect),
        pkce.challenge,
        pkce.state
    );
    println!("opening the browser on port {port}");
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
    let never = std::sync::atomic::AtomicBool::new(false);
    let code = receive_code(&listener, &pkce.state, "GitLab", "gitlab-probe-timeout", &never).map_err(|e| match e {
        CodeError::TimedOut => "no answer from the browser in 5 minutes".to_string(),
        e => e.to_string(),
    })?;
    println!("code received on port {port}");
    let body = format!(
        "client_id={}&code={}&code_verifier={}&grant_type=authorization_code&redirect_uri={}",
        encode(client_id),
        encode(&code),
        pkce.verifier,
        encode(&redirect)
    );
    let json = token_request(client, &discovery.token, &body)?;
    keep(base, &json)
}

fn token_request(client: &Client, url: &str, body: &str) -> Result<JsonObject, String> {
    let response = client.post_form(url, body).map_err(|e| format!("token: {e}"))?;
    let json = parse(&response.body).map_err(|_| format!("token: HTTP {} not JSON", response.status))?;
    if response.status != 200 {
        return Err(format!("token: HTTP {} {} {}", response.status, string(&json, "error"), string(&json, "error_description")));
    }
    println!(
        "token: expires_in={} scope={} refresh_token={} token_type={}",
        number(&json, "expires_in"),
        string(&json, "scope"),
        if string(&json, "refresh_token").is_empty() { "no" } else { "yes" },
        string(&json, "token_type")
    );
    Ok(json)
}

/// Keeps the refresh token, returns the access token.
fn keep(base: &str, json: &JsonObject) -> Result<String, String> {
    let refresh = string(json, "refresh_token");
    if !refresh.is_empty() {
        let size = credentials::save(PREFIX, host(base), &refresh).map_err(|e| format!("store: {e}"))?;
        println!("refresh token kept ({size} bytes encrypted)");
    }
    Ok(string(json, "access_token"))
}

fn host(base: &str) -> &str {
    base.strip_prefix("https://").unwrap_or(base)
}

fn kept(base: &str) -> Option<String> {
    credentials::load_all(PREFIX).into_iter().find(|(address, _)| address == host(base)).map(|(_, token)| token)
}

/// Risk "Refresh token rotation".
fn refresh_rotation(client: &Client, discovery: &Discovery, client_id: &str, base: &str, refresh: &str) -> Result<String, String> {
    let body = format!("client_id={}&grant_type=refresh_token&refresh_token={}", encode(client_id), encode(refresh));
    let json = token_request(client, &discovery.token, &body)?;
    let new = string(&json, "refresh_token");
    println!("refresh: new refresh token {}", if new.is_empty() { "absent" } else if new == refresh { "identical" } else { "different (rotated)" });
    if new != refresh && !new.is_empty() {
        let again = format!("client_id={}&grant_type=refresh_token&refresh_token={}", encode(client_id), encode(refresh));
        let response = client.post_form(&discovery.token, &again).map_err(|e| e.to_string())?;
        println!("refresh with the old refresh token: HTTP {}", response.status);
    }
    keep(base, &json)
}

fn access_token(client: &Client, discovery: &Discovery, base: &str) -> Result<String, String> {
    if let Ok(token) = std::env::var("NOTCH_GITLAB_TOKEN") {
        return Ok(token);
    }
    let client_id = std::env::var("NOTCH_GITLAB_CLIENT_ID").map_err(|_| "NOTCH_GITLAB_CLIENT_ID is not set")?;
    let refresh = kept(base).ok_or("no kept sign-in: run the oauth mode first")?;
    let body = format!("client_id={}&grant_type=refresh_token&refresh_token={}", encode(&client_id), encode(&refresh));
    let json = token_request(client, &discovery.token, &body)?;
    keep(base, &json)
}

/// Risk "Personal access token".
fn check_token(client: &Client, base: &str, token: &str) -> Result<(), String> {
    let response = client.get(&format!("{base}/api/v4/personal_access_tokens/self"), Some(token)).map_err(|e| e.to_string())?;
    println!("personal_access_tokens/self: HTTP {}", response.status);
    if let Ok(json) = parse(&response.body) {
        let scopes = json
            .GetNamedArray(&HSTRING::from("scopes"))
            .map(|a| (0..a.Size().unwrap_or(0)).filter_map(|i| a.GetStringAt(i).ok()).map(|s| s.to_string()).collect::<Vec<_>>().join(","))
            .unwrap_or_default();
        println!("  scopes={scopes} expires_at={} active={}", string(&json, "expires_at"), raw(&json, "active"));
    }
    println!("token page: {base}/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api");
    Ok(())
}

fn graphql(client: &Client, base: &str, token: &str, query: &str, variables: &str) -> Result<JsonObject, String> {
    let body = format!("{{\"query\":{},\"variables\":{variables}}}", quote(query));
    let response = client.post_json(&format!("{base}/api/graphql"), token, &body).map_err(|e| e.to_string())?;
    let json = parse(&response.body).map_err(|_| format!("graphql: HTTP {} not JSON", response.status))?;
    if let Ok(errors) = json.GetNamedArray(&HSTRING::from("errors")) {
        return Err(format!("graphql: HTTP {} {}", response.status, errors.Stringify().map(|s| s.to_string()).unwrap_or_default()));
    }
    json.GetNamedObject(&HSTRING::from("data")).map_err(|_| format!("graphql: HTTP {} no data", response.status))
}

/// Risks "GraphQL fields", "Groups", "Query cost".
fn explore(client: &Client, base: &str, token: &str) -> Result<(), String> {
    let data = graphql(client, base, token, "{ metadata { version } currentUser { username } queryComplexity { score limit } }", "{}")?;
    println!("metadata/currentUser: {}", stringify(&data));

    for type_name in ["MergeRequest", "Note", "Discussion", "Group", "CurrentUser", "UserCore"] {
        let query = format!("{{ __type(name: \"{type_name}\") {{ fields {{ name args {{ name }} }} }} }}");
        let data = graphql(client, base, token, &query, "{}")?;
        let fields = data.GetNamedObject(&HSTRING::from("__type")).and_then(|t| t.GetNamedArray(&HSTRING::from("fields")));
        let wanted = [
            "approved", "approvedBy", "reviewers", "draft", "updatedAt", "createdAt", "notes", "webUrl", "state", "author",
            "project", "mergeRequests", "groups", "resolvable", "resolved", "discussion", "system", "body", "username",
            "groupMemberships",
        ];
        if let Ok(fields) = fields {
            let present: Vec<String> = (0..fields.Size().unwrap_or(0))
                .filter_map(|i| fields.GetObjectAt(i).ok())
                .filter_map(|f| {
                    let name = string(&f, "name");
                    if !wanted.contains(&name.as_str()) {
                        return None;
                    }
                    let args = f.GetNamedArray(&HSTRING::from("args")).ok().map(|a| {
                        (0..a.Size().unwrap_or(0)).filter_map(|i| a.GetObjectAt(i).ok()).map(|o| string(&o, "name")).collect::<Vec<_>>()
                    });
                    Some(match args {
                        Some(args) if !args.is_empty() => format!("{name}({})", args.join(",")),
                        _ => name,
                    })
                })
                .collect();
            println!("{type_name}: {}", present.join(" "));
        } else {
            println!("{type_name}: type not found");
        }
    }

    let groups = graphql(
        client,
        base,
        token,
        "{ currentUser { groups(first: 100) { count nodes { fullPath parent { fullPath } } pageInfo { hasNextPage } } } }",
        "{}",
    )?;
    println!("groups: {}", stringify(&groups));

    let paths = paths(&groups);
    for path in paths.iter().take(3) {
        for include in [false, true] {
            let query = "query($path: ID!, $sub: Boolean) { group(fullPath: $path) { mergeRequests(state: opened, includeSubgroups: $sub, first: 100) { count } } }";
            let variables = format!("{{\"path\":{},\"sub\":{include}}}", quote(path));
            match graphql(client, base, token, query, &variables) {
                Ok(data) => println!("{path} includeSubgroups={include}: {}", stringify(&data)),
                Err(e) => println!("{path} includeSubgroups={include}: {e}"),
            }
        }
    }

    if let Some(path) = paths.first() {
        for size in [5, 10, 20] {
            let query = format!(
                "query($path: ID!) {{ queryComplexity {{ score limit }} group(fullPath: $path) {{ mergeRequests(state: opened, includeSubgroups: true, first: {size}) {{ nodes {{ {MR_FIELDS} }} }} }} }}"
            );
            let variables = format!("{{\"path\":{}}}", quote(path));
            match graphql(client, base, token, &query, &variables) {
                Ok(data) => {
                    let complexity = data.GetNamedObject(&HSTRING::from("queryComplexity")).map(|o| stringify(&o)).unwrap_or_default();
                    let text = stringify(&data);
                    println!("page of {size} merge requests with notes: complexity {complexity}, {} bytes", text.len());
                }
                Err(e) => println!("page of {size}: {e}"),
            }
        }
    }
    println!("All checks run.");
    Ok(())
}

const MR_FIELDS: &str = "id iid title webUrl draft state createdAt updatedAt approved author { username name } project { fullPath name } approvedBy { nodes { username name } } reviewers { nodes { username name } } notes(last: 100) { nodes { system body createdAt author { username name } discussion { id resolvable resolved } } }";

/// Risk "`updatedAt`": run before and after an action on the merge request.
fn merge_request(client: &Client, base: &str, token: &str, project: &str, iid: &str) -> Result<(), String> {
    let query = "query($project: ID!, $iid: String!) { project(fullPath: $project) { mergeRequest(iid: $iid) { iid updatedAt diffHeadSha resolvableDiscussionsCount resolvedDiscussionsCount userNotesCount approved draft approvedBy { nodes { username } } reviewers { nodes { username } } notes(last: 5) { nodes { system createdAt author { username } discussion { resolvable resolved } } } } } }";
    let variables = format!("{{\"project\":{},\"iid\":{}}}", quote(project), quote(iid));
    let data = graphql(client, base, token, query, &variables)?;
    println!("{}", stringify(&data));
    Ok(())
}

fn paths(groups: &JsonObject) -> Vec<String> {
    let nodes = groups
        .GetNamedObject(&HSTRING::from("currentUser"))
        .and_then(|u| u.GetNamedObject(&HSTRING::from("groups")))
        .and_then(|g| g.GetNamedArray(&HSTRING::from("nodes")));
    let Ok(nodes) = nodes else { return Vec::new() };
    (0..nodes.Size().unwrap_or(0)).filter_map(|i| nodes.GetObjectAt(i).ok()).map(|n| string(&n, "fullPath")).collect()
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
