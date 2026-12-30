//! The code review domain described in `specs/domain/code-review.md`.

mod github;

use std::{
    cell::{Cell, RefCell},
    cmp::Reverse,
    rc::Rc,
    sync::mpsc::Sender,
    time::{Duration, SystemTime},
};

use slint::{ComponentHandle, Global, ModelRc, Timer, TimerMode, VecModel, Weak};

use crate::{
    CodeReviewAccount, CodeReviewDisplay, IslandWindow, KeptSignIn, SignIn, System, Ticket,
    display::differs,
};

pub use github::{GitHub, NAME as GITHUB};

/// The time between two checks.
const CHECK_INTERVAL: Duration = Duration::from_secs(60);

/// An open pull request that a data source provides for an account. Each user is
/// given by their address.
#[derive(Clone, Debug)]
pub struct PullRequest {
    pub title: String,
    pub number: u64,
    /// The owner and the name, separated by `/`.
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
    /// `None` for a comment of the conversation and for the text of a review.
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

    fn ticket(&self) -> Ticket {
        Ticket {
            title: (&self.title).into(),
            number: format!("#{}", self.number).into(),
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

/// What a data source provides.
pub enum Event {
    CodeProvided(SignInCode),
    /// The user accepts on the sign-in page, with the sign-in code of this text.
    Accepted {
        code: String,
        sign_in: SignIn,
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
    /// Asks for a new sign-in code, then for the answer of the user with it. A
    /// request that fails provides no event.
    fn ask_for_sign_in_code(&self);
    /// Asks for the pull requests of the account of this sign-in, for this check.
    /// A check that fails without a refusal provides no event.
    fn check(&self, sign_in: &SignIn, check: Check);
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
    sources: Vec<Rc<dyn DataSource>>,
    /// In the order of their addition.
    accounts: RefCell<Vec<Account>>,
    /// The text of the Pending sign-in code.
    pending_code: RefCell<Option<String>>,
    /// The end of the validity of the Pending sign-in code.
    code_end: Timer,
    next_check: Timer,
    /// The number of the checks that the code review domain has run.
    checks: Cell<u64>,
}

/// Displays the accounts of the kept sign-ins, then runs the first check.
pub fn start(
    island: &IslandWindow,
    system: Rc<dyn System>,
    sources: Vec<Rc<dyn DataSource>>,
) -> Rc<CodeReviewDomain> {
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
        sources,
        accounts: RefCell::new(accounts),
        pending_code: RefCell::default(),
        code_end: Timer::default(),
        next_check: Timer::default(),
        checks: Cell::default(),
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
        display.on_sign_in(move |source| domain.source(&source).ask_for_sign_in_code());
        let domain = self.clone();
        display.on_remove_account(move |source, address| domain.remove(&source, &address));
        let domain = self.clone();
        display.on_copy_code(move |code| domain.system.copy_to_clipboard(&code));
        let domain = self.clone();
        display.on_open_pull_request(move |link| domain.system.open_in_browser(&link));

        // The island keeps the domain, and not the callbacks below, which
        // nothing drops before the application stops.
        for source in &self.sources {
            let (weak, name) = (Rc::downgrade(self), source.name());
            source.watch(Box::new(move |event| {
                if let Some(domain) = weak.upgrade() {
                    domain.receive(name, event);
                }
            }));
        }
    }

    /// The data source of this name.
    fn source(&self, name: &str) -> &Rc<dyn DataSource> {
        let mut sources = self.sources.iter();
        sources
            .find(|source| source.name() == name)
            .expect("the domain has the data source")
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
            Event::CodeProvided(code) => self.take_code(code),
            Event::Accepted { code, sign_in } => {
                if self.end_code(&code) {
                    self.accept(source, sign_in);
                }
            }
            Event::Declined { code } => {
                self.end_code(&code);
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

    /// Makes this sign-in code the Pending one, until the end of its validity.
    fn take_code(self: &Rc<Self>, code: SignInCode) {
        let weak = Rc::downgrade(self);
        let text = code.text.clone();
        self.code_end
            .start(TimerMode::SingleShot, code.validity, move || {
                if let Some(domain) = weak.upgrade() {
                    domain.end_code(&text);
                }
            });
        self.system.copy_to_clipboard(&code.text);
        self.pending_code.replace(Some(code.text));
        self.display();
        self.system.open_in_browser(&code.page);
    }

    /// Ends the sign-in code of this text, and returns whether it was the Pending
    /// one.
    fn end_code(&self, text: &str) -> bool {
        let was_pending = self
            .pending_code
            .borrow_mut()
            .take_if(|pending| pending == text)
            .is_some();
        if was_pending {
            self.code_end.stop();
            self.display();
        }
        was_pending
    }

    fn accept(self: &Rc<Self>, source: &str, sign_in: SignIn) {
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
                let source = self.source(source).clone();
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

    /// Displays the accounts, the Pending sign-in code and the known pull
    /// requests.
    fn display(&self) {
        let Some(island) = self.island.upgrade() else {
            return;
        };
        let accounts = self.accounts.borrow();
        let display = CodeReviewDisplay::get(&island);

        let listed: Vec<_> = accounts
            .iter()
            .map(|account| CodeReviewAccount {
                data_source: account.source.name().into(),
                address: (&account.kept.sign_in.address).into(),
                connected: account.connected,
            })
            .collect();
        let disconnected: Vec<_> = listed
            .iter()
            .filter(|account| !account.connected)
            .cloned()
            .collect();
        if differs(&display.get_accounts(), &listed) {
            display.set_accounts(ModelRc::new(VecModel::from(listed)));
        }
        if differs(&display.get_disconnected_accounts(), &disconnected) {
            display.set_disconnected_accounts(ModelRc::new(VecModel::from(disconnected)));
        }

        let pending_code = self.pending_code.borrow();
        display.set_sign_in_code(pending_code.as_deref().unwrap_or_default().into());

        let feedback = tickets(&accounts, Column::FeedbackToAddress);
        if differs(&display.get_feedback_to_address(), &feedback) {
            display.set_feedback_to_address(ModelRc::new(VecModel::from(feedback)));
        }
        let approved = tickets(&accounts, Column::ApprovedReadyToMerge);
        if differs(&display.get_approved_ready_to_merge(), &approved) {
            display.set_approved_ready_to_merge(ModelRc::new(VecModel::from(approved)));
        }
        let waiting = tickets(&accounts, Column::Waiting);
        if differs(&display.get_waiting(), &waiting) {
            display.set_waiting(ModelRc::new(VecModel::from(waiting)));
        }
        let updated = tickets(&accounts, Column::UpdatedSinceYourFeedback);
        if differs(&display.get_updated_since_your_feedback(), &updated) {
            display.set_updated_since_your_feedback(ModelRc::new(VecModel::from(updated)));
        }
        let to_review = tickets(&accounts, Column::ToReview);
        if differs(&display.get_to_review(), &to_review) {
            display.set_to_review(ModelRc::new(VecModel::from(to_review)));
        }
        let waiting_for_author = tickets(&accounts, Column::WaitingForAuthor);
        if differs(&display.get_waiting_for_author(), &waiting_for_author) {
            display.set_waiting_for_author(ModelRc::new(VecModel::from(waiting_for_author)));
        }
    }
}

/// The tickets of the known pull requests of this column, in their order.
fn tickets(accounts: &[Account], column: Column) -> Vec<Ticket> {
    let mut pull_requests: Vec<_> = accounts
        .iter()
        .filter(|account| account.connected)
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
    pull_requests.into_iter().map(PullRequest::ticket).collect()
}
