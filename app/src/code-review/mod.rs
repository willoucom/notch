//! The code review domain described in `specs/domain/code-review.md`.

mod github;
mod gitlab;

use std::{
    cell::{Cell, RefCell},
    cmp::Reverse,
    rc::Rc,
    sync::mpsc::Sender,
    time::{Duration, SystemTime},
};

use reqwest::Url;
use slint::{ComponentHandle, Global, ModelRc, Timer, TimerMode, VecModel, Weak};

use crate::{
    Access, CodeReviewAccount, CodeReviewDisplay, IslandWindow, KanbanTickets, KeptSignIn, SignIn,
    System, Ticket, display::differs,
};

pub use github::{GitHub, NAME as GITHUB};
pub use gitlab::{GitLab, NAME as GITLAB};

/// The time between two checks.
const CHECK_INTERVAL: Duration = Duration::from_secs(60);

/// An open pull request that a data source provides for an account. Each user is
/// given by their address.
#[derive(Clone, Debug)]
pub struct PullRequest {
    pub title: String,
    pub number: u64,
    /// The owner and the name, separated by `/`, or the full path of the project of
    /// GitLab.
    pub repository: String,
    pub link: String,
    pub author: String,
    pub created: SystemTime,
    pub draft: bool,
    pub last_push: SystemTime,
    pub approvers: Vec<String>,
    /// A review is requested from the user of the account, not through a team.
    pub direct_request: bool,
    pub approved: bool,
    pub comments: Vec<Comment>,
}

#[derive(Clone, Debug)]
pub struct Comment {
    pub author: String,
    pub time: SystemTime,
    /// `None` for a comment of the conversation, for the text of a review and for a
    /// comment that cannot be resolved.
    pub thread: Option<Thread>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thread {
    Resolved,
    Unresolved,
}

/// A column of the kanbans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    FeedbackToAddress,
    ApprovedReadyToMerge,
    Waiting,
    UpdatedSinceYourFeedback,
    ToReview,
    WaitingForAuthor,
}

/// The columns of the kanban of the own pull requests.
const MINE: [Column; 3] = [
    Column::FeedbackToAddress,
    Column::ApprovedReadyToMerge,
    Column::Waiting,
];

/// The columns of the kanban of the pull requests of someone else.
const OTHERS: [Column; 3] = [
    Column::UpdatedSinceYourFeedback,
    Column::ToReview,
    Column::WaitingForAuthor,
];

impl PullRequest {
    /// The column of the pull request for this user, or `None` when the known
    /// pull requests exclude it.
    fn column(&self, user: &str) -> Option<Column> {
        if self.author == user {
            return Some(if self.last_feedback().is_some() {
                Column::FeedbackToAddress
            } else if self.approved && !self.draft {
                Column::ApprovedReadyToMerge
            } else {
                Column::Waiting
            });
        }
        let approved_by_user = self.approvers.iter().any(|approver| approver == user);
        if self.draft || (approved_by_user && !self.direct_request) {
            return None;
        }
        Some(match self.last_comment(user) {
            None => Column::ToReview,
            Some(comment) if self.last_push > comment => Column::UpdatedSinceYourFeedback,
            Some(_) if self.direct_request => Column::ToReview,
            Some(_) => Column::WaitingForAuthor,
        })
    }

    /// The time of the last comment of this user.
    fn last_comment(&self, user: &str) -> Option<SystemTime> {
        self.comments
            .iter()
            .filter(|comment| comment.author == user)
            .map(|comment| comment.time)
            .max()
    }

    /// The time of the last feedback of this own pull request.
    fn last_feedback(&self) -> Option<SystemTime> {
        let last_action = self
            .last_comment(&self.author)
            .map_or(self.last_push, |comment| comment.max(self.last_push));
        self.comments
            .iter()
            .filter(|comment| comment.author != self.author && comment.time > last_action)
            .filter(|comment| match comment.thread {
                Some(thread) => thread == Thread::Unresolved,
                None => !self.approvers.contains(&comment.author),
            })
            .map(|comment| comment.time)
            .max()
    }

    /// The ticket of the pull request, which this data source provides.
    fn ticket(&self, source: &str) -> Ticket {
        let sign = if source == GITLAB { '!' } else { '#' };
        Ticket {
            title: (&self.title).into(),
            number: format!("{sign}{}", self.number).into(),
            board: (&self.repository).into(),
            url: (&self.link).into(),
        }
    }
}

/// A check of the accounts, by its place among the checks: their results can
/// arrive in another order.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Check(u64);

/// The text that the user enters on the sign-in page, for one sign-in.
#[derive(Clone, Debug)]
pub struct SignInCode {
    pub text: String,
    /// The URL of the sign-in page.
    pub page: String,
    /// From the reception of the sign-in code.
    pub validity: Duration,
}

/// The identifier of an OAuth client of an instance of GitLab, and the address of
/// this instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OAuthClient {
    pub instance: String,
    pub id: String,
}

/// An addition to GitLab, by its place among the additions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Addition(u64);

/// Why an addition to GitLab fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The address of the entered instance is not a URL that starts with
    /// `https://`.
    AddressRefused,
    SecretEmpty,
    ApplicationIdRefused,
    TokenRefused,
    ScopeMissing,
    NoAnswer,
}

impl Failure {
    fn text(self) -> &'static str {
        match self {
            Self::AddressRefused => "Enter an address that starts with https://",
            Self::SecretEmpty => "Enter a token or an application ID",
            Self::ApplicationIdRefused => "GitLab refuses this application ID",
            Self::TokenRefused => "GitLab refuses this token",
            Self::ScopeMissing => "This token does not have the scope read_api",
            Self::NoAnswer => "No GitLab answers at this address",
        }
    }
}

/// What a data source provides.
pub enum Event {
    CodeProvided(SignInCode),
    /// The user accepts on the sign-in page, with the sign-in code of this text.
    Accepted {
        code: String,
        sign_in: SignIn,
    },
    /// GitLab accepts the personal access token of this sign-in.
    TokenAccepted(SignIn),
    /// GitLab gives no sign-in code for this addition, or does not accept its
    /// personal access token.
    AdditionFailed {
        addition: Addition,
        failure: Failure,
    },
    /// The user declines on the sign-in page, with the sign-in code of this text.
    Declined {
        code: String,
    },
    /// The data source has replaced this kept sign-in, which it no longer
    /// accepts. `kept` receives a message once the new one is kept, and is
    /// dropped when no account has the previous one any more.
    Renewed {
        previous: SignIn,
        sign_in: SignIn,
        kept: Sender<()>,
    },
    /// This check of the account of this sign-in succeeds.
    Checked {
        sign_in: SignIn,
        check: Check,
        pull_requests: Vec<PullRequest>,
    },
    /// During this check, this sign-in has expired or is revoked.
    Refused {
        sign_in: SignIn,
        check: Check,
    },
}

pub trait DataSource {
    /// The name of the data source, in the options and in the names of the
    /// credentials.
    fn name(&self) -> &'static str;
    /// Calls `provided` with each event, in the thread of the event loop.
    fn watch(&self, provided: Box<dyn Fn(Event)>);
    /// Asks for the pull requests of the account of this sign-in, for this check.
    /// A check that fails without a refusal provides no event.
    fn check(&self, sign_in: &SignIn, check: Check);
}

pub trait GitHubSource: DataSource {
    /// Asks for a new sign-in code, then for the answer of the user with it. A
    /// request that fails provides no event.
    fn ask_for_sign_in_code(&self);
}

pub trait GitLabSource: DataSource {
    /// Asks the instance of this OAuth client for a new sign-in code, then for the
    /// answer of the user with it.
    fn ask_for_sign_in_code(&self, client: OAuthClient, addition: Addition);
    /// Gives this instance this personal access token.
    fn give_token(&self, instance: String, token: String, addition: Addition);
}

struct Account {
    source: Rc<dyn DataSource>,
    kept: KeptSignIn,
    /// Connected, or Disconnected.
    connected: bool,
    /// What the last successful check provided, since the account became
    /// Connected.
    pull_requests: Vec<PullRequest>,
    /// The last successful check since the last accepted sign-in, or the first
    /// check after this sign-in: the result of an older one changes nothing.
    oldest_check: Check,
}

impl Account {
    /// The account of this kept sign-in, Connected, whose next check is `next`.
    fn new(source: Rc<dyn DataSource>, kept: KeptSignIn, next: Check) -> Self {
        Self {
            source,
            kept,
            connected: true,
            pull_requests: Vec::new(),
            oldest_check: next,
        }
    }

    fn is(&self, source: &str, address: &str) -> bool {
        self.source.name() == source && self.kept.sign_in.address == address
    }
}

pub struct CodeReviewDomain {
    island: Weak<IslandWindow>,
    system: Rc<dyn System>,
    github: Rc<dyn GitHubSource>,
    gitlab: Rc<dyn GitLabSource>,
    /// In the order of their addition.
    accounts: RefCell<Vec<Account>>,
    /// The name of the data source of the Pending sign-in code, and its text.
    pending_code: RefCell<Option<(&'static str, String)>>,
    /// The end of the validity of the Pending sign-in code.
    code_end: Timer,
    next_check: Timer,
    /// The number of the checks that the code review domain has run.
    checks: Cell<u64>,
    /// The number of the additions to GitLab since the start of the application.
    additions: Cell<u64>,
    /// Why the last addition to GitLab has failed, if it has.
    failure: Cell<Option<Failure>>,
}

/// Displays the accounts of the kept sign-ins, then runs the first check.
pub fn start(
    island: &IslandWindow,
    system: Rc<dyn System>,
    github: Rc<dyn GitHubSource>,
    gitlab: Rc<dyn GitLabSource>,
) -> Rc<CodeReviewDomain> {
    let sources: [Rc<dyn DataSource>; 2] = [github.clone(), gitlab.clone()];
    let mut accounts: Vec<_> = sources
        .iter()
        .flat_map(|source| {
            let kept = system.kept_sign_ins(source.name()).into_iter();
            kept.map(|kept| Account::new(source.clone(), kept, Check(0)))
        })
        .collect();
    accounts.sort_by_key(|account| account.kept.added);
    let domain = Rc::new(CodeReviewDomain {
        island: island.as_weak(),
        system,
        github,
        gitlab,
        accounts: RefCell::new(accounts),
        pending_code: RefCell::default(),
        code_end: Timer::default(),
        next_check: Timer::default(),
        checks: Cell::default(),
        additions: Cell::default(),
        failure: Cell::default(),
    });
    domain.watch(island);
    domain.display();
    domain.check();
    domain
}

impl CodeReviewDomain {
    /// Answers the user and the data sources.
    fn watch(self: &Rc<Self>, island: &IslandWindow) {
        let display = CodeReviewDisplay::get(island);
        let domain = self.clone();
        display.on_add_github_account(move || domain.github.ask_for_sign_in_code());
        let domain = self.clone();
        display.on_add_gitlab_com_account(move || domain.ask_gitlab(gitlab::gitlab_com()));
        let domain = self.clone();
        display.on_add_with_token(move || domain.add_with_token());
        let domain = self.clone();
        display.on_add_with_application_id(move || domain.add_with_application_id());
        let domain = self.clone();
        display.on_sign_in_again(move |source, address| domain.sign_in_again(&source, &address));
        let domain = self.clone();
        display.on_remove_account(move |source, address| domain.remove(&source, &address));
        let domain = self.clone();
        display.on_copy_code(move |code| domain.system.copy_to_clipboard(&code));
        let domain = self.clone();
        display.on_open_pull_request(move |link| domain.system.open_in_browser(&link));

        // The island keeps the domain, and not the callbacks below, which
        // nothing drops before the application stops.
        let sources: [&dyn DataSource; 2] = [&*self.github, &*self.gitlab];
        for source in sources {
            let (weak, name) = (Rc::downgrade(self), source.name());
            source.watch(Box::new(move |event| {
                if let Some(domain) = weak.upgrade() {
                    domain.receive(name, event);
                }
            }));
        }
    }

    /// The data source of this name.
    fn source(&self, name: &str) -> Rc<dyn DataSource> {
        if name == GITLAB {
            self.gitlab.clone()
        } else {
            self.github.clone()
        }
    }

    /// Starts an addition to GitLab, which has not failed.
    fn start_addition(&self) -> Addition {
        self.additions.set(self.additions.get() + 1);
        self.failure.set(None);
        self.display();
        Addition(self.additions.get())
    }

    /// Displays why this addition has failed, unless another one has started.
    fn fail(&self, addition: Addition, failure: Failure) {
        if addition.0 == self.additions.get() {
            self.failure.set(Some(failure));
            self.display();
        }
    }

    /// Asks the instance of this OAuth client for a sign-in code.
    fn ask_gitlab(&self, client: OAuthClient) {
        let addition = self.start_addition();
        self.gitlab.ask_for_sign_in_code(client, addition);
    }

    fn add_with_token(&self) {
        let addition = self.start_addition();
        match self.entry() {
            Ok((instance, token)) => self.gitlab.give_token(instance, token, addition),
            Err(failure) => self.fail(addition, failure),
        }
    }

    fn add_with_application_id(&self) {
        let addition = self.start_addition();
        match self.entry() {
            Ok((instance, id)) => {
                let client = OAuthClient { instance, id };
                self.gitlab.ask_for_sign_in_code(client, addition);
            }
            Err(failure) => self.fail(addition, failure),
        }
    }

    /// The address of the entered instance and the entered secret, or why the
    /// entry is not complete.
    fn entry(&self) -> Result<(String, String), Failure> {
        let (address, secret) = self
            .island
            .upgrade()
            .map(|island| {
                let display = CodeReviewDisplay::get(&island);
                (display.get_entered_address(), display.get_entered_secret())
            })
            .unwrap_or_default();
        let address = address.trim();
        let address = address.strip_suffix('/').unwrap_or(address);
        let instance = if address.contains("://") {
            address.into()
        } else {
            format!("https://{address}")
        };
        if !instance.starts_with("https://") || Url::parse(&instance).is_err() {
            return Err(Failure::AddressRefused);
        }
        match secret.trim() {
            "" => Err(Failure::SecretEmpty),
            secret => Ok((instance, secret.into())),
        }
    }

    /// Asks for a new sign-in to this account, or opens the page of GitLab that
    /// gives a personal access token.
    fn sign_in_again(&self, source: &str, address: &str) {
        let accounts = self.accounts.borrow();
        let Some(account) = accounts.iter().find(|account| account.is(source, address)) else {
            return;
        };
        let access = account.kept.sign_in.access.clone();
        // A data source can answer at once, which changes the accounts.
        drop(accounts);
        match access {
            Access::GitLabClient {
                instance,
                client_id: id,
                ..
            } => self.ask_gitlab(OAuthClient { instance, id }),
            Access::GitLabToken { instance, .. } => {
                self.system.open_in_browser(&format!(
                    "{instance}/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api"
                ));
                if let Some(island) = self.island.upgrade() {
                    CodeReviewDisplay::get(&island).set_entered_address(instance.into());
                }
            }
            Access::RefreshToken(_) | Access::WindowsAccount { .. } => {
                self.github.ask_for_sign_in_code();
            }
        }
    }

    /// The next check.
    fn next_check(&self) -> Check {
        Check(self.checks.get())
    }

    /// Asks the data source of every Connected account for the pull requests of
    /// this account, then again after the interval.
    pub fn check(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.next_check
            .start(TimerMode::SingleShot, CHECK_INTERVAL, move || {
                if let Some(domain) = weak.upgrade() {
                    domain.check();
                }
            });
        let check = self.next_check();
        self.checks.set(check.0 + 1);
        // Collected first: a data source can answer at once, which changes the
        // accounts.
        let connected: Vec<_> = self
            .accounts
            .borrow()
            .iter()
            .filter(|account| account.connected)
            .map(|account| (account.source.clone(), account.kept.sign_in.clone()))
            .collect();
        for (source, sign_in) in &connected {
            source.check(sign_in, check);
        }
    }

    /// Takes what the data source of this name provides.
    fn receive(self: &Rc<Self>, source: &'static str, event: Event) {
        match event {
            Event::CodeProvided(code) => self.take_code(source, code),
            Event::Accepted { code, sign_in } => {
                if self.end_code(source, &code) {
                    self.accept(source, sign_in);
                }
            }
            Event::TokenAccepted(sign_in) => self.accept(source, sign_in),
            Event::AdditionFailed { addition, failure } => self.fail(addition, failure),
            Event::Declined { code } => {
                self.end_code(source, &code);
            }
            Event::Renewed {
                previous,
                sign_in,
                kept,
            } => {
                let mut accounts = self.accounts.borrow_mut();
                if let Some(account) = accounts.iter_mut().find(|account| {
                    account.source.name() == source && account.kept.sign_in == previous
                }) {
                    account.kept.sign_in = sign_in;
                    self.system.keep_sign_in(source, &account.kept);
                    // The data source waits for it, unless the application stops.
                    let _ = kept.send(());
                }
            }
            Event::Checked {
                sign_in,
                check,
                pull_requests,
            } => self.change(source, &sign_in, check, |account| {
                if account.connected {
                    account.oldest_check = check;
                    account.pull_requests = pull_requests;
                }
            }),
            Event::Refused { sign_in, check } => {
                self.change(source, &sign_in, check, |account| account.connected = false);
            }
        }
    }

    /// Makes this sign-in code of this data source the Pending one, until the end of
    /// its validity.
    fn take_code(self: &Rc<Self>, source: &'static str, code: SignInCode) {
        let weak = Rc::downgrade(self);
        let text = code.text.clone();
        self.code_end
            .start(TimerMode::SingleShot, code.validity, move || {
                if let Some(domain) = weak.upgrade() {
                    domain.end_code(source, &text);
                }
            });
        self.system.copy_to_clipboard(&code.text);
        self.pending_code.replace(Some((source, code.text)));
        self.display();
        self.system.open_in_browser(&code.page);
    }

    /// Ends the sign-in code of this text, which this data source provided, and
    /// returns whether it was the Pending one.
    fn end_code(&self, source: &str, text: &str) -> bool {
        let was_pending = self
            .pending_code
            .borrow_mut()
            .take_if(|(from, pending)| *from == source && pending == text)
            .is_some();
        if was_pending {
            self.code_end.stop();
            self.display();
        }
        was_pending
    }

    fn accept(self: &Rc<Self>, source: &str, sign_in: SignIn) {
        if source == GITLAB
            && let Some(island) = self.island.upgrade()
        {
            let display = CodeReviewDisplay::get(&island);
            display.set_entered_address("".into());
            display.set_entered_secret("".into());
        }
        let mut accounts = self.accounts.borrow_mut();
        let known = accounts
            .iter_mut()
            .find(|account| account.is(source, &sign_in.address));
        let becomes_connected = match known {
            Some(account) => {
                account.kept.sign_in = sign_in;
                self.system.keep_sign_in(source, &account.kept);
                account.oldest_check = self.next_check();
                let becomes_connected = !account.connected;
                if becomes_connected {
                    account.connected = true;
                    account.pull_requests.clear();
                }
                becomes_connected
            }
            None => {
                let kept = KeptSignIn {
                    sign_in,
                    added: self.system.now(),
                };
                self.system.keep_sign_in(source, &kept);
                let source = self.source(source);
                accounts.push(Account::new(source, kept, self.next_check()));
                // The clock of Windows can have been set back.
                accounts.sort_by_key(|account| account.kept.added);
                true
            }
        };
        drop(accounts);
        self.display();
        if becomes_connected {
            self.check();
        }
    }

    fn remove(&self, source: &str, address: &str) {
        self.accounts
            .borrow_mut()
            .retain(|account| !account.is(source, address));
        self.system.delete_sign_in(source, address);
        self.display();
    }

    /// Changes the account with the result of this check. The result no longer
    /// concerns an account removed, or signed in again, since the start of the
    /// check.
    fn change(
        &self,
        source: &str,
        sign_in: &SignIn,
        check: Check,
        change: impl FnOnce(&mut Account),
    ) {
        if let Some(account) =
            self.accounts.borrow_mut().iter_mut().find(|account| {
                account.is(source, &sign_in.address) && check >= account.oldest_check
            })
        {
            change(account);
        }
        self.display();
    }

    /// Displays the accounts, the Pending sign-in code, the failure text and the
    /// known pull requests.
    fn display(&self) {
        let Some(island) = self.island.upgrade() else {
            return;
        };
        let accounts = self.accounts.borrow();
        let display = CodeReviewDisplay::get(&island);
        let all = |source| listed_accounts(&accounts, source, |_| true);
        let disconnected =
            |source| listed_accounts(&accounts, source, |account| !account.connected);

        display.set_github_accounts(updated(display.get_github_accounts(), all(GITHUB)));
        display.set_gitlab_accounts(updated(display.get_gitlab_accounts(), all(GITLAB)));
        display.set_disconnected_github_accounts(updated(
            display.get_disconnected_github_accounts(),
            disconnected(GITHUB),
        ));
        display.set_disconnected_gitlab_accounts(updated(
            display.get_disconnected_gitlab_accounts(),
            disconnected(GITLAB),
        ));

        let code = |source| {
            let pending_code = self.pending_code.borrow();
            pending_code
                .as_ref()
                .filter(|(from, _)| *from == source)
                .map(|(_, text)| text.into())
                .unwrap_or_default()
        };
        display.set_github_sign_in_code(code(GITHUB));
        display.set_gitlab_sign_in_code(code(GITLAB));
        display.set_failure(self.failure.get().map_or("", Failure::text).into());

        display.set_my_github_tickets(kanban(
            &accounts,
            GITHUB,
            MINE,
            display.get_my_github_tickets(),
        ));
        display.set_others_github_tickets(kanban(
            &accounts,
            GITHUB,
            OTHERS,
            display.get_others_github_tickets(),
        ));
        display.set_my_gitlab_tickets(kanban(
            &accounts,
            GITLAB,
            MINE,
            display.get_my_gitlab_tickets(),
        ));
        display.set_others_gitlab_tickets(kanban(
            &accounts,
            GITLAB,
            OTHERS,
            display.get_others_gitlab_tickets(),
        ));
    }
}

/// The model with these rows, which is the given one when it already has them.
fn updated<T: Clone + PartialEq + 'static>(model: ModelRc<T>, rows: Vec<T>) -> ModelRc<T> {
    if differs(&model, &rows) {
        ModelRc::new(VecModel::from(rows))
    } else {
        model
    }
}

/// The accounts of this data source that have this property, in their order.
fn listed_accounts(
    accounts: &[Account],
    source: &str,
    property: impl Fn(&Account) -> bool,
) -> Vec<CodeReviewAccount> {
    accounts
        .iter()
        .filter(|account| account.source.name() == source && property(account))
        .map(|account| CodeReviewAccount {
            data_source: source.into(),
            address: (&account.kept.sign_in.address).into(),
            connected: account.connected,
        })
        .collect()
}

/// The tickets of this kanban of a data source, which has these columns and now
/// displays the tickets `displayed`.
fn kanban(
    accounts: &[Account],
    source: &str,
    columns: [Column; 3],
    displayed: KanbanTickets,
) -> KanbanTickets {
    let [first, second, third] = columns.map(|column| tickets(accounts, source, column));
    KanbanTickets {
        first: updated(displayed.first, first),
        second: updated(displayed.second, second),
        third: updated(displayed.third, third),
    }
}

/// The tickets of the known pull requests of this column, for the accounts of this
/// data source, in their order.
fn tickets(accounts: &[Account], source: &str, column: Column) -> Vec<Ticket> {
    let mut pull_requests: Vec<_> = accounts
        .iter()
        .filter(|account| account.connected && account.source.name() == source)
        .flat_map(|account| {
            let user = &account.kept.sign_in.address;
            let pull_requests = account.pull_requests.iter();
            pull_requests.filter(move |pull_request| pull_request.column(user) == Some(column))
        })
        .collect();
    if column == Column::FeedbackToAddress {
        pull_requests.sort_by_key(|pull_request| Reverse(pull_request.last_feedback()));
    } else {
        pull_requests.sort_by_key(|pull_request| pull_request.created);
    }
    // The pull requests of the same repository keep their order.
    pull_requests.sort_by_key(|pull_request| pull_request.repository.to_lowercase());
    pull_requests
        .into_iter()
        .map(|pull_request| pull_request.ticket(source))
        .collect()
}
