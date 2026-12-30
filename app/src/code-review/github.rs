//! GitHub, the data source of the pull requests of the accounts of GitHub.com.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, mpsc},
    thread,
    time::SystemTime,
};

use chrono::DateTime;
use reqwest::{StatusCode, blocking::Client, header::USER_AGENT};
use serde_json::{Value, json};

use super::{Check, Comment, DataSource, Event, PullRequest, SignInCode, Thread};
use crate::{
    Access, SignIn,
    oauth::{Answer, DeviceProvider, RenewalError, Tokens, http_client},
};

/// The name of this data source, in the options and in the names of the
/// credentials.
pub const NAME: &str = "GitHub";

/// GitHub, asked for the pull requests, for the teams of the user and for a
/// refresh token. It has no scope that only reads the private repositories.
const PROVIDER: DeviceProvider = DeviceProvider::github(&["repo", "read:org", "offline_access"]);

const API: &str = "https://api.github.com/graphql";

/// The most results that a search of GitHub gives, over all its pages.
const SEARCH_LIMIT: u64 = 1000;

/// The number of the pull requests whose data a request asks for: GitHub stops a
/// request that asks for too much.
const PULL_REQUESTS_PER_REQUEST: usize = 10;

/// The access tokens, by the refresh token that gave them and by the one that
/// GitHub gave with them.
static ACCESS_TOKENS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// GitHub itself, through its API.
pub struct GitHub;

impl DataSource for GitHub {
    fn name(&self) -> &'static str {
        NAME
    }

    fn watch(&self, provided: Box<dyn Fn(Event)>) {
        PROVIDED.set(Some(provided));
    }

    fn ask_for_sign_in_code(&self) {
        thread::spawn(|| {
            let http = http_client();
            let Some(code) = PROVIDER.sign_in_code(&http) else {
                return;
            };
            let text = code.user_code().secret().clone();
            provide(Event::CodeProvided(SignInCode {
                text: text.clone(),
                page: code.verification_uri().to_string(),
                validity: code.expires_in(),
            }));
            match PROVIDER.wait_for_answer(&http, &code) {
                Some(Answer::Accepted(tokens)) => {
                    if let Some(address) = login(&http, &tokens.access_token) {
                        let sign_in = sign_in(address, &tokens);
                        access_tokens().insert(tokens.refresh_token, tokens.access_token);
                        provide(Event::Accepted {
                            code: text,
                            sign_in,
                        });
                    }
                }
                Some(Answer::Declined) => provide(Event::Declined { code: text }),
                None => {}
            }
        });
    }

    fn check(&self, sign_in: &SignIn, check: Check) {
        let sign_in = sign_in.clone();
        thread::spawn(move || match pull_requests(&http_client(), &sign_in) {
            Ok(pull_requests) => provide(Event::Checked {
                sign_in,
                check,
                pull_requests,
            }),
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

fn sign_in(address: String, tokens: &Tokens) -> SignIn {
    SignIn {
        address,
        access: Access::RefreshToken(tokens.refresh_token.clone()),
    }
}

fn access_tokens() -> impl std::ops::DerefMut<Target = BTreeMap<String, String>> {
    ACCESS_TOKENS
        .lock()
        .expect("no thread panics with the access tokens")
}

/// The access token of this kept sign-in, renewed when there is none, or only
/// the one that GitHub has refused.
fn access_token(
    http: &Client,
    kept: &SignIn,
    refused: Option<&str>,
) -> Result<String, RenewalError> {
    let Access::RefreshToken(refresh_token) = &kept.access else {
        unreachable!("a sign-in to GitHub is a refresh token");
    };
    // Held during the renewal: two checks can overlap, and GitHub accepts a
    // refresh token only once.
    let mut access_tokens = access_tokens();
    if let Some(known) = access_tokens.get(refresh_token)
        && refused != Some(known)
    {
        return Ok(known.clone());
    }
    let tokens = PROVIDER.renew(http, refresh_token)?;
    let renewed = sign_in(kept.address.clone(), &tokens);
    if !keep(kept.clone(), renewed) {
        return Err(RenewalError::Failed);
    }
    access_tokens.retain(|_, known| refused != Some(known));
    access_tokens.insert(refresh_token.clone(), tokens.access_token.clone());
    access_tokens.insert(tokens.refresh_token, tokens.access_token.clone());
    Ok(tokens.access_token)
}

/// Waits for the domain to keep the renewed sign-in in place of the previous
/// one, and returns whether it did.
fn keep(previous: SignIn, sign_in: SignIn) -> bool {
    let (kept, keeping) = mpsc::channel();
    provide(Event::Renewed {
        previous,
        sign_in,
        kept,
    });
    keeping.recv().is_ok()
}

/// Why GitHub does not answer a request.
enum RequestError {
    /// It refuses the access token.
    Unauthorized,
    Failed,
}

/// The pull requests of the account of this kept sign-in.
fn pull_requests(http: &Client, kept: &SignIn) -> Result<Vec<PullRequest>, RenewalError> {
    let user = &kept.address;
    let access_token_known = access_token(http, kept, None)?;
    let api = Api {
        http,
        access_token: &access_token_known,
    };
    match api.pull_requests(user) {
        Ok(pull_requests) => Ok(pull_requests),
        Err(RequestError::Unauthorized) => {
            let renewed = access_token(http, kept, Some(&access_token_known))?;
            let api = Api {
                http,
                access_token: &renewed,
            };
            api.pull_requests(user).map_err(|_| RenewalError::Failed)
        }
        Err(RequestError::Failed) => Err(RenewalError::Failed),
    }
}

/// The login of the account of this access token.
fn login(http: &Client, access_token: &str) -> Option<String> {
    let answer = Api { http, access_token }.ask("{ viewer { login } }", json!({}));
    Some(answer.ok()?["viewer"]["login"].as_str()?.into())
}

/// The GraphQL API, for the account of the access token.
struct Api<'a> {
    http: &'a Client,
    access_token: &'a str,
}

impl Api<'_> {
    /// The data of the answer to this query.
    fn ask(&self, query: &str, variables: Value) -> Result<Value, RequestError> {
        let failed = |_| RequestError::Failed;
        let answer = self
            .http
            .post(API)
            // GitHub refuses a request without it.
            .header(USER_AGENT, "Notch")
            .bearer_auth(self.access_token)
            .json(&json!({"query": query, "variables": variables}))
            .send()
            .map_err(failed)?;
        if answer.status() == StatusCode::UNAUTHORIZED {
            return Err(RequestError::Unauthorized);
        }
        let mut answer: Value = answer
            .error_for_status()
            .and_then(|answer| answer.json())
            .map_err(failed)?;
        // GitHub can give a part of the data, with the errors of the other ones.
        if answer.get("errors").is_some() {
            return Err(RequestError::Failed);
        }
        Ok(answer["data"].take())
    }

    /// The open pull requests that this user has written, that wait for their
    /// review, or on which they have commented or submitted a review.
    fn pull_requests(&self, user: &str) -> Result<Vec<PullRequest>, RequestError> {
        let ids: Vec<_> = self.search(user)?.into_iter().collect();
        let mut pull_requests = Vec::new();
        for ids in ids.chunks(PULL_REQUESTS_PER_REQUEST) {
            let query = format!(
                "query($ids: [ID!]!) {{ nodes(ids: $ids) {{ ... on PullRequest {{ {} }} }} }}",
                pull_request_fields()
            );
            let answer = self.ask(&query, json!({"ids": ids}))?;
            for node in elements(&answer["nodes"])? {
                // The index of the search is late on the pull requests.
                if node["state"] == "OPEN" {
                    pull_requests.push(self.pull_request(node, user)?);
                }
            }
        }
        Ok(pull_requests)
    }

    /// The identifiers of these pull requests.
    fn search(&self, user: &str) -> Result<BTreeSet<String>, RequestError> {
        // `review-requested` also finds the requests to the teams of the user.
        let text = format!(
            "is:pr is:open (author:{user} OR review-requested:{user} OR commenter:{user} \
             OR reviewed-by:{user})"
        );
        let page = |after: &Value| {
            let query = format!(
                "query($text: String!) {{ \
                 search(query: $text, type: ISSUE_ADVANCED, first: 100, after: {after}) {{ \
                 issueCount pageInfo {{ hasNextPage endCursor }} \
                 nodes {{ ... on PullRequest {{ id }} }} }} }}"
            );
            let mut answer = self.ask(&query, json!({"text": text}))?;
            let page = answer["search"].take();
            match page["issueCount"].as_u64() {
                Some(count) if count <= SEARCH_LIMIT => Ok(page),
                _ => Err(RequestError::Failed),
            }
        };
        all_pages(page(&Value::Null)?, page)?
            .iter()
            .map(|node| Some(node["id"].as_str()?.into()))
            .collect::<Option<_>>()
            .ok_or(RequestError::Failed)
    }

    /// All the elements of this list, whose first page is in its owner.
    fn all(&self, list: &List, owner: &Value) -> Result<Vec<Value>, RequestError> {
        all_pages(owner[list.name].clone(), |after| {
            let query = format!(
                "query($owner: ID!) {{ node(id: $owner) {{ ... on {} {{ {} }} }} }}",
                list.owner,
                list.page(after)
            );
            let mut answer = self.ask(&query, json!({"owner": owner["id"]}))?;
            Ok(answer["node"][list.name].take())
        })
    }

    /// The pull request of this node, for this user.
    fn pull_request(&self, node: &Value, user: &str) -> Result<PullRequest, RequestError> {
        let mut comments = Vec::new();
        for comment in self.all(&comments_list(), node)? {
            comments.push(read_comment(&comment, &comment["createdAt"], None)?);
        }

        let mut reviews = self.all(&reviews_list(), node)?;
        // The user sees their own reviews that they have not submitted.
        reviews.retain(|review| review["submittedAt"].is_string());
        for review in &reviews {
            if review["body"].as_str().is_some_and(|text| !text.is_empty()) {
                comments.push(read_comment(review, &review["submittedAt"], None)?);
            }
        }

        for thread in self.all(&threads_list(), node)? {
            let state = if thread["isResolved"] == true {
                Thread::Resolved
            } else {
                Thread::Unresolved
            };
            for comment in self.all(&thread_comments_list(), &thread)? {
                let submitted = &comment["pullRequestReview"]["submittedAt"];
                if submitted.is_string() {
                    comments.push(read_comment(&comment, submitted, Some(state))?);
                }
            }
        }

        let direct_request = self
            .all(&review_requests_list(), node)?
            .iter()
            .any(|request| request["requestedReviewer"]["login"] == user);
        read_pull_request(node, &reviews, comments, direct_request).ok_or(RequestError::Failed)
    }
}

/// A list of a pull request, or of one of its threads, that GitHub gives page by
/// page.
struct List {
    /// The type of its owner.
    owner: &'static str,
    name: &'static str,
    /// The number of the elements of a page.
    size: u32,
    /// The fields of each element.
    fields: String,
}

impl List {
    /// The page after this cursor, or the first one after `Null`.
    fn page(&self, after: &Value) -> String {
        format!(
            "{}(first: {}, after: {after}) {{ pageInfo {{ hasNextPage endCursor }} \
             nodes {{ {} }} }}",
            self.name, self.size, self.fields
        )
    }

    fn first_page(&self) -> String {
        self.page(&Value::Null)
    }
}

fn comments_list() -> List {
    List {
        owner: "PullRequest",
        name: "comments",
        size: 100,
        fields: "author { login } createdAt".into(),
    }
}

fn reviews_list() -> List {
    List {
        owner: "PullRequest",
        name: "reviews",
        size: 100,
        fields: "author { login } state submittedAt body".into(),
    }
}

fn review_requests_list() -> List {
    List {
        owner: "PullRequest",
        name: "reviewRequests",
        size: 100,
        fields: "requestedReviewer { ... on User { login } }".into(),
    }
}

fn threads_list() -> List {
    List {
        owner: "PullRequest",
        name: "reviewThreads",
        // The list that each element holds makes a longer page count more in
        // the rate limit of GitHub.
        size: 20,
        fields: format!("id isResolved {}", thread_comments_list().first_page()),
    }
}

fn thread_comments_list() -> List {
    List {
        owner: "PullRequestReviewThread",
        name: "comments",
        size: 50,
        fields: "author { login } pullRequestReview { submittedAt }".into(),
    }
}

/// The fields of a pull request, with the first page of its lists.
fn pull_request_fields() -> String {
    let lists = [
        comments_list(),
        reviews_list(),
        review_requests_list(),
        threads_list(),
    ];
    format!(
        "id state title number url createdAt isDraft reviewDecision author {{ login }} \
         repository {{ nameWithOwner }} \
         commits(last: 1) {{ nodes {{ commit {{ committedDate }} }} }} \
         timelineItems(last: 1, itemTypes: [HEAD_REF_FORCE_PUSHED_EVENT]) {{ \
         nodes {{ ... on HeadRefForcePushedEvent {{ createdAt }} }} }} {}",
        lists.map(|list| list.first_page()).join(" ")
    )
}

/// The elements of `first` and of the pages that follow it, each one given by
/// `next` from the cursor of the previous one.
fn all_pages(
    first: Value,
    next: impl Fn(&Value) -> Result<Value, RequestError>,
) -> Result<Vec<Value>, RequestError> {
    let mut page = first;
    let mut all = Vec::new();
    loop {
        all.extend_from_slice(elements(&page["nodes"])?);
        if page["pageInfo"]["hasNextPage"] != true {
            return Ok(all);
        }
        page = next(&page["pageInfo"]["endCursor"])?;
    }
}

fn elements(list: &Value) -> Result<&[Value], RequestError> {
    list.as_array()
        .map(Vec::as_slice)
        .ok_or(RequestError::Failed)
}

fn read_comment(
    node: &Value,
    submitted: &Value,
    thread: Option<Thread>,
) -> Result<Comment, RequestError> {
    Ok(Comment {
        author: author(node).into(),
        time: time(submitted).ok_or(RequestError::Failed)?,
        thread,
    })
}

/// The login of the author. GitHub gives none for a deleted account, which its
/// site displays as `ghost`.
fn author(node: &Value) -> &str {
    node["author"]["login"].as_str().unwrap_or("ghost")
}

/// The pull request of this node, with its submitted reviews.
fn read_pull_request(
    node: &Value,
    reviews: &[Value],
    comments: Vec<Comment>,
    direct_request: bool,
) -> Option<PullRequest> {
    let mut opinions: Vec<_> = reviews
        .iter()
        // Only an approval or a request for changes can be dismissed.
        .filter(|review| review["state"] != "COMMENTED")
        .map(|review| Some((time(&review["submittedAt"])?, review)))
        .collect::<Option<_>>()?;
    opinions.sort_by_key(|(submitted, _)| *submitted);
    // The last one of each user.
    let opinions: BTreeMap<_, _> = opinions
        .iter()
        .map(|(_, review)| (author(review), &review["state"]))
        .collect();
    let approvers: Vec<String> = opinions
        .iter()
        .filter(|(_, state)| **state == "APPROVED")
        .map(|(user, _)| (*user).into())
        .collect();
    // GitHub gives no decision when the repository does not require a review.
    let approved = match node["reviewDecision"].as_str() {
        Some(decision) => decision == "APPROVED",
        None => {
            !approvers.is_empty()
                && opinions
                    .values()
                    .all(|state| **state != "CHANGES_REQUESTED")
        }
    };
    let last_commit = time(&node["commits"]["nodes"][0]["commit"]["committedDate"])?;
    let last_force_push = &node["timelineItems"]["nodes"][0]["createdAt"];
    Some(PullRequest {
        title: node["title"].as_str()?.into(),
        number: node["number"].as_u64()?,
        repository: node["repository"]["nameWithOwner"].as_str()?.into(),
        link: node["url"].as_str()?.into(),
        author: author(node).into(),
        created: time(&node["createdAt"])?,
        draft: node["isDraft"].as_bool()?,
        last_push: time(last_force_push).map_or(last_commit, |push| push.max(last_commit)),
        approvers,
        direct_request,
        approved,
        comments,
    })
}

fn time(value: &Value) -> Option<SystemTime> {
    Some(DateTime::parse_from_rfc3339(value.as_str()?).ok()?.into())
}
