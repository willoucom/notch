//! GitLab, the data source of the merge requests of the accounts of GitLab.com and
//! of the self-managed instances of GitLab.

use std::{cell::RefCell, collections::BTreeMap, sync::mpsc, thread, time::SystemTime};

use chrono::DateTime;
use reqwest::{StatusCode, blocking::Client};
use serde_json::{Value, json};

use super::{
    Addition, Check, Comment, DataSource, Event, Failure, GitLabSource, OAuthClient, PullRequest,
    SignInCode, Thread,
};
use crate::{
    Access, SignIn,
    oauth::{AccessTokens, Answer, CodeError, DeviceProvider, RenewalError, Tokens, http_client},
};

/// The name of this data source, in the options and in the names of the
/// credentials.
pub const NAME: &str = "GitLab";

/// What gives access to the merge requests.
const SCOPES: &[&str] = &["read_api"];

/// The number of the merge requests that a request asks for first: GitLab stops a
/// request that asks for too much.
const MERGE_REQUESTS_PER_REQUEST: usize = 10;

static ACCESS_TOKENS: AccessTokens = AccessTokens::new();

/// The OAuth client of the application on GitLab.com.
pub fn gitlab_com() -> OAuthClient {
    OAuthClient {
        instance: "https://gitlab.com".into(),
        id: env!("NOTCH_GITLAB_CLIENT_ID").into(),
    }
}

/// The instances of GitLab themselves, through their API.
pub struct GitLab;

impl DataSource for GitLab {
    fn name(&self) -> &'static str {
        NAME
    }

    fn watch(&self, provided: Box<dyn Fn(Event)>) {
        PROVIDED.set(Some(provided));
    }

    fn check(&self, sign_in: &SignIn, check: Check) {
        let sign_in = sign_in.clone();
        thread::spawn(move || match merge_requests(&http_client(), &sign_in) {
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

impl GitLabSource for GitLab {
    fn ask_for_sign_in_code(&self, client: OAuthClient, addition: Addition) {
        thread::spawn(move || {
            let http = http_client();
            let provider = DeviceProvider::gitlab(&client.instance, &client.id, SCOPES);
            let code = match provider.sign_in_code(&http) {
                Ok(code) => code,
                Err(error) => {
                    let failure = match error {
                        CodeError::ClientRefused => Failure::ApplicationIdRefused,
                        CodeError::Failed => Failure::NoAnswer,
                    };
                    provide(Event::AdditionFailed { addition, failure });
                    return;
                }
            };
            let text = code.user_code().secret().clone();
            provide(Event::CodeProvided(SignInCode {
                text: text.clone(),
                page: code.verification_uri().to_string(),
                validity: code.expires_in(),
            }));
            match provider.wait_for_answer(&http, &code) {
                Some(Answer::Accepted(tokens)) => {
                    let api = Api {
                        http: &http,
                        instance: &client.instance,
                        access_token: &tokens.access_token,
                    };
                    if let Ok(address) = api.user_address() {
                        let sign_in = sign_in(address, client, &tokens);
                        ACCESS_TOKENS.add(tokens);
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

    fn give_token(&self, instance: String, token: String, addition: Addition) {
        thread::spawn(
            move || match token_address(&http_client(), &instance, &token) {
                Ok(address) => provide(Event::TokenAccepted(SignIn {
                    address,
                    access: Access::GitLabToken { instance, token },
                })),
                Err(failure) => provide(Event::AdditionFailed { addition, failure }),
            },
        );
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

fn sign_in(address: String, client: OAuthClient, tokens: &Tokens) -> SignIn {
    SignIn {
        address,
        access: Access::GitLabClient {
            instance: client.instance,
            client_id: client.id,
            refresh_token: tokens.refresh_token.clone(),
        },
    }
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

/// The address of the account of this personal access token, or why the instance
/// does not accept it.
fn token_address(http: &Client, instance: &str, token: &str) -> Result<String, Failure> {
    let answer = http
        .get(format!("{instance}/api/v4/personal_access_tokens/self"))
        .bearer_auth(token)
        .send()
        .map_err(|_| Failure::NoAnswer)?;
    if answer.status() == StatusCode::UNAUTHORIZED {
        return Err(Failure::TokenRefused);
    }
    let answer: Value = answer
        .error_for_status()
        .and_then(|answer| answer.json())
        .map_err(|_| Failure::NoAnswer)?;
    let scopes = answer["scopes"].as_array().ok_or(Failure::NoAnswer)?;
    if !scopes
        .iter()
        .any(|scope| scope == "read_api" || scope == "api")
    {
        return Err(Failure::ScopeMissing);
    }
    let api = Api {
        http,
        instance,
        access_token: token,
    };
    api.user_address().map_err(|error| match error {
        RequestError::Unauthorized => Failure::TokenRefused,
        RequestError::TooComplex | RequestError::Failed => Failure::NoAnswer,
    })
}

/// Why an instance does not answer a request.
#[derive(Debug)]
enum RequestError {
    /// It refuses the access token.
    Unauthorized,
    /// The request asks for more than the instance accepts, which varies from one
    /// instance to another.
    TooComplex,
    Failed,
}

/// The merge requests of the account of this kept sign-in.
fn merge_requests(http: &Client, kept: &SignIn) -> Result<Vec<PullRequest>, RenewalError> {
    let ask = |instance: &str, access_token: &str| {
        let api = Api {
            http,
            instance,
            access_token,
        };
        api.merge_requests(&kept.address)
    };
    match &kept.access {
        Access::GitLabToken { instance, token } => {
            ask(instance, token).map_err(|error| match error {
                RequestError::Unauthorized => RenewalError::Refused,
                RequestError::TooComplex | RequestError::Failed => RenewalError::Failed,
            })
        }
        Access::GitLabClient {
            instance,
            client_id,
            refresh_token,
        } => {
            let access_token = |refused: Option<&str>| {
                ACCESS_TOKENS.get(refresh_token, refused, || {
                    let provider = DeviceProvider::gitlab(instance, client_id, SCOPES);
                    let tokens = provider.renew(http, refresh_token)?;
                    let client = OAuthClient {
                        instance: instance.clone(),
                        id: client_id.clone(),
                    };
                    let renewed = sign_in(kept.address.clone(), client, &tokens);
                    if keep(kept.clone(), renewed) {
                        Ok(tokens)
                    } else {
                        Err(RenewalError::Failed)
                    }
                })
            };
            let known = access_token(None)?;
            match ask(instance, &known) {
                Ok(merge_requests) => Ok(merge_requests),
                Err(RequestError::Unauthorized) => {
                    ask(instance, &access_token(Some(&known))?).map_err(|_| RenewalError::Failed)
                }
                Err(RequestError::TooComplex | RequestError::Failed) => Err(RenewalError::Failed),
            }
        }
        Access::RefreshToken(_) | Access::WindowsAccount { .. } => {
            unreachable!("a sign-in to GitLab has an instance")
        }
    }
}

/// The GraphQL API of this instance, for the account of the access token.
struct Api<'a> {
    http: &'a Client,
    instance: &'a str,
    access_token: &'a str,
}

impl Api<'_> {
    /// The data of the answer to this query.
    fn ask(&self, query: &str) -> Result<Value, RequestError> {
        let answer = self
            .http
            .post(format!("{}/api/graphql", self.instance))
            .bearer_auth(self.access_token)
            .json(&json!({"query": query}))
            .send()
            .map_err(|_| RequestError::Failed)?;
        let status = answer.status();
        if status == StatusCode::UNAUTHORIZED {
            return Err(RequestError::Unauthorized);
        }
        let mut answer: Value = answer.json().map_err(|_| RequestError::Failed)?;
        // GitLab can give a part of the data, with the errors of the other ones.
        if let Some(errors) = answer["errors"].as_array() {
            let too_complex = errors.iter().any(|error| {
                let message = error["message"].as_str();
                message.is_some_and(|message| message.contains("exceeds max complexity"))
            });
            return Err(if too_complex {
                RequestError::TooComplex
            } else {
                RequestError::Failed
            });
        }
        if !status.is_success() {
            return Err(RequestError::Failed);
        }
        Ok(answer["data"].take())
    }

    /// The address of the account of the access token.
    fn user_address(&self) -> Result<String, RequestError> {
        let answer = self.ask("{ currentUser { username } }")?;
        let username = answer["currentUser"]["username"].as_str();
        Ok(self.address(username.ok_or(RequestError::Failed)?))
    }

    /// The address of the user of this username.
    fn address(&self, username: &str) -> String {
        let instance = self.instance.trim_start_matches("https://");
        format!("{username}@{instance}")
    }

    /// The open merge requests that the user of this address has written, and the
    /// ones that have them among their reviewers.
    fn merge_requests(&self, user: &str) -> Result<Vec<PullRequest>, RequestError> {
        // By identifier: the user can be a reviewer of their own merge request.
        let mut merge_requests = BTreeMap::new();
        for name in ["authoredMergeRequests", "reviewRequestedMergeRequests"] {
            let mut size = MERGE_REQUESTS_PER_REQUEST;
            let mut after = Value::Null;
            loop {
                let query = format!(
                    "{{ currentUser {{ {name}(state: opened, first: {size}, after: {after}) {{ \
                     pageInfo {{ hasNextPage endCursor }} nodes {{ {} }} }} }} }}",
                    merge_request_fields()
                );
                let mut answer = match self.ask(&query) {
                    Err(RequestError::TooComplex) if size > 1 => {
                        size /= 2;
                        continue;
                    }
                    answer => answer?,
                };
                let page = answer["currentUser"][name].take();
                for node in elements(&page)? {
                    let id = node["id"].as_str().ok_or(RequestError::Failed)?;
                    merge_requests.insert(id.to_string(), self.merge_request(node, user)?);
                }
                if page["pageInfo"]["hasNextPage"] != true {
                    break;
                }
                after = page["pageInfo"]["endCursor"].clone();
            }
        }
        Ok(merge_requests.into_values().collect())
    }

    /// All the elements of this list of the merge request of this node, which has
    /// its first page.
    fn all(&self, list: &List, node: &Value) -> Result<Vec<Value>, RequestError> {
        let mut page = node[list.name].clone();
        let mut all = Vec::new();
        loop {
            all.extend_from_slice(elements(&page)?);
            if page["pageInfo"]["hasNextPage"] != true {
                return Ok(all);
            }
            let query = format!(
                "{{ mergeRequest(id: {}) {{ {} }} }}",
                node["id"],
                list.page(&page["pageInfo"]["endCursor"])
            );
            page = self.ask(&query)?["mergeRequest"][list.name].take();
        }
    }

    /// The merge request of this node, for the user of this address.
    fn merge_request(&self, node: &Value, user: &str) -> Result<PullRequest, RequestError> {
        let comments = self
            .all(&NOTES, node)?
            .iter()
            .filter(|note| note["system"] != true)
            .map(|note| {
                Some(Comment {
                    author: self.author(note),
                    time: time(&note["createdAt"])?,
                    thread: match (&note["resolvable"], &note["discussion"]["resolved"]) {
                        (Value::Bool(true), Value::Bool(true)) => Some(Thread::Resolved),
                        (Value::Bool(true), _) => Some(Thread::Unresolved),
                        _ => None,
                    },
                })
            })
            .collect::<Option<_>>()
            .ok_or(RequestError::Failed)?;
        let approvers = self
            .all(&APPROVERS, node)?
            .iter()
            .map(|approver| Some(self.address(approver["username"].as_str()?)))
            .collect::<Option<_>>()
            .ok_or(RequestError::Failed)?;
        let reviewers = self.all(&REVIEWERS, node)?;
        self.read_merge_request(node, user, approvers, &reviewers, comments)
            .ok_or(RequestError::Failed)
    }

    fn read_merge_request(
        &self,
        node: &Value,
        user: &str,
        approvers: Vec<String>,
        reviewers: &[Value],
        comments: Vec<Comment>,
    ) -> Option<PullRequest> {
        let state = |reviewer: &Value| reviewer["mergeRequestInteraction"]["reviewState"].clone();
        // `approved` is also true when no approval is required and there is none.
        let approved = node["approved"].as_bool()?
            && !approvers.is_empty()
            && !reviewers
                .iter()
                .any(|reviewer| state(reviewer) == "REQUESTED_CHANGES");
        let direct_request = reviewers.iter().any(|reviewer| {
            let username = reviewer["username"].as_str();
            username.is_some_and(|username| self.address(username) == user)
                && ["UNREVIEWED", "REVIEW_STARTED"]
                    .iter()
                    .any(|awaited| state(reviewer) == *awaited)
        });
        Some(PullRequest {
            title: node["title"].as_str()?.into(),
            number: node["iid"].as_str()?.parse().ok()?,
            repository: node["project"]["fullPath"].as_str()?.into(),
            link: node["webUrl"].as_str()?.into(),
            author: self.author(node),
            created: time(&node["createdAt"])?,
            draft: node["draft"].as_bool()?,
            last_push: time(&node["mergeRequestDiffs"]["nodes"][0]["createdAt"])?,
            approvers,
            direct_request,
            approved,
            comments,
        })
    }

    /// The address of the author. GitLab gives what a deleted account wrote to its
    /// user `ghost`.
    fn author(&self, node: &Value) -> String {
        self.address(node["author"]["username"].as_str().unwrap_or("ghost"))
    }
}

/// A list of a merge request, that GitLab gives page by page.
struct List {
    name: &'static str,
    arguments: &'static str,
    /// The fields of each element.
    fields: &'static str,
}

const NOTES: List = List {
    name: "notes",
    arguments: ", filter: ONLY_COMMENTS",
    fields: "system resolvable createdAt author { username } discussion { resolved }",
};

const APPROVERS: List = List {
    name: "approvedBy",
    arguments: "",
    fields: "username",
};

const REVIEWERS: List = List {
    name: "reviewers",
    arguments: "",
    fields: "username mergeRequestInteraction { reviewState }",
};

impl List {
    /// The page after this cursor, or the first one after `Null`.
    fn page(&self, after: &Value) -> String {
        format!(
            "{}(first: 100, after: {after}{}) {{ pageInfo {{ hasNextPage endCursor }} \
             nodes {{ {} }} }}",
            self.name, self.arguments, self.fields
        )
    }
}

/// The fields of a merge request, with the first page of its lists.
fn merge_request_fields() -> String {
    // GitLab gives the diff versions from the most recent to the oldest.
    format!(
        "id iid title webUrl createdAt draft approved author {{ username }} \
         project {{ fullPath }} mergeRequestDiffs(first: 1) {{ nodes {{ createdAt }} }} {}",
        [NOTES, APPROVERS, REVIEWERS]
            .map(|list| list.page(&Value::Null))
            .join(" ")
    )
}

/// The elements of this page of a list.
fn elements(page: &Value) -> Result<&[Value], RequestError> {
    page["nodes"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or(RequestError::Failed)
}

fn time(value: &Value) -> Option<SystemTime> {
    Some(DateTime::parse_from_rfc3339(value.as_str()?).ok()?.into())
}
