//! The GitHub accounts, shared by GitHub (spec GHB) and GitHub issues (spec
//! GHI, design D1 and D2): every account's kept sign-in, access token and
//! expiry, once per process. GitHub rotates its tokens: a refresh refuses the
//! previous refresh token at once, so refreshes run one at a time, under the
//! lock, and the new refresh token is kept before the lock is released.
//! GitHub's worker adds, removes and forgets accounts; the watchers (GitHub
//! issues' worker) hear of every change.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::CLIENT_ID;
use super::auth::{self, RefreshError};
use super::store::{self, Kept};
use super::worker::Problem;
use crate::http::Client;

/// An access token this close to its expiry is refreshed first (GHB design
/// "Worker thread").
const EXPIRY_MARGIN: Duration = Duration::from_secs(300);

/// Called at every change of the accounts; returns false once its worker is
/// gone, and is then dropped.
pub type Watcher = Box<dyn Fn() -> bool + Send>;

struct Account {
    kept: Kept,
    access: Option<(String, Instant)>,
    /// GitHub refused the kept sign-in: no request until it signs in again.
    refused: Option<String>,
}

struct State {
    /// `None` until the kept sign-ins are first read.
    accounts: Option<Vec<Account>>,
    watchers: Vec<(u64, Watcher)>,
    next_watcher: u64,
}

impl State {
    fn accounts(&mut self) -> &mut Vec<Account> {
        self.accounts.get_or_insert_with(|| store::load_all().into_iter().map(|kept| Account { kept, access: None, refused: None }).collect())
    }

    /// Puts an account in its place, sorted; an account added again replaces
    /// itself (GHB AC3).
    fn insert(&mut self, account: Account) {
        let accounts = self.accounts();
        accounts.retain(|other| !other.kept.login.eq_ignore_ascii_case(&account.kept.login));
        let at = accounts.partition_point(|other| other.kept.login < account.kept.login);
        accounts.insert(at, account);
        self.changed();
    }

    fn remove(&mut self, login: &str) {
        self.accounts().retain(|account| account.kept.login != login);
        self.changed();
    }

    fn list(&mut self) -> Vec<(String, i64)> {
        self.accounts().iter().map(|account| (account.kept.login.clone(), account.kept.baseline)).collect()
    }

    fn changed(&mut self) {
        self.watchers.retain(|(_, watcher)| watcher());
    }

    fn find(&mut self, login: &str) -> Option<&mut Account> {
        self.accounts().iter_mut().find(|account| account.kept.login == login)
    }
}

static STATE: Mutex<State> = Mutex::new(State { accounts: None, watchers: Vec::new(), next_watcher: 0 });

fn state() -> MutexGuard<'static, State> {
    // A panic under the lock leaves plain data: it stays usable.
    STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The signed-in accounts, sorted by login: login and baseline (Unix seconds).
pub fn list() -> Vec<(String, i64)> {
    state().list()
}

/// A new sign-in, kept, with its first access token (GHB design D7).
pub fn add(kept: Kept, access: String, expires_in: Duration) {
    // A failure to keep it only costs a sign-in at the next launch.
    let _ = store::save(&kept);
    state().insert(Account { kept, access: Some((access, Instant::now() + expires_in)), refused: None });
}

/// Signs out an account: its kept sign-in is deleted (GHB AC4).
/// Deleted under the lock: a refresh running meanwhile cannot keep it again.
pub fn remove(login: &str) {
    let mut state = state();
    store::delete(login);
    state.remove(login);
}

/// GitHub is disabled: every kept sign-in is deleted (GHB AC27), under the
/// lock, as in `remove`.
pub fn forget() {
    let mut state = state();
    store::delete_all();
    state.accounts = Some(Vec::new());
    state.changed();
}

/// Registers a watcher of the accounts (GHI design D2); returns its id for
/// `unwatch`.
pub fn watch(watcher: Watcher) -> u64 {
    let mut state = state();
    state.next_watcher += 1;
    let id = state.next_watcher;
    state.watchers.push((id, watcher));
    id
}

/// Removes a watcher whose worker stops.
pub fn unwatch(id: u64) {
    state().watchers.retain(|(watcher, _)| *watcher != id);
}

/// A valid access token, refreshed when needed, and why there is none.
pub fn token(client: &Client, login: &str) -> Result<String, (Problem, String)> {
    let mut state = state();
    let Some(account) = state.find(login) else {
        return Err((Problem::NeedsSignIn, "signed out".into()));
    };
    if let Some(cause) = &account.refused {
        return Err((Problem::NeedsSignIn, cause.clone()));
    }
    if let Some((token, expiry)) = &account.access
        && *expiry > Instant::now() + EXPIRY_MARGIN
    {
        return Ok(token.clone());
    }
    match auth::refresh(client, CLIENT_ID, &account.kept.refresh) {
        Ok(tokens) => {
            if let Some(refresh) = tokens.refresh {
                account.kept.refresh = refresh;
                let _ = store::save(&account.kept);
            }
            account.access = Some((tokens.access.clone(), Instant::now() + tokens.expires_in));
            Ok(tokens.access)
        }
        Err(RefreshError::Refused(cause)) => {
            let cause = format!("sign-in refused: {cause}");
            account.refused = Some(cause.clone());
            Err((Problem::NeedsSignIn, cause))
        }
        Err(RefreshError::Unavailable(cause)) => Err((Problem::Unavailable, cause)),
    }
}

/// GitHub answered HTTP 401: the access token is refreshed at the next
/// `token`.
pub fn expire(login: &str) {
    if let Some(account) = state().find(login) {
        account.access = None;
    }
}

/// GitHub answered HTTP 401 after a refresh: no request until a new sign-in.
pub fn refuse(login: &str, cause: &str) {
    if let Some(account) = state().find(login) {
        account.refused = Some(cause.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn account(login: &str, refresh: &str) -> Account {
        Account { kept: Kept { login: login.into(), refresh: refresh.into(), baseline: 0 }, access: None, refused: None }
    }

    fn empty() -> State {
        State { accounts: Some(Vec::new()), watchers: Vec::new(), next_watcher: 0 }
    }

    #[test]
    fn listed_sorted_without_their_secret() {
        let mut state = empty();
        state.insert(account("zed", "secret"));
        state.insert(account("amy", "secret"));
        assert_eq!(state.list(), [("amy".to_string(), 0), ("zed".to_string(), 0)]);
    }

    #[test]
    fn account_added_again_is_listed_once() {
        // GHB AC3.
        let mut state = empty();
        state.insert(account("octo", "1"));
        state.insert(account("Octo", "2"));
        assert_eq!(state.list().len(), 1);
        assert_eq!(state.accounts()[0].kept.refresh, "2");
    }

    #[test]
    fn watchers_hear_every_change_until_gone() {
        // GHI design D2, AC3: an account added or removed reaches GitHub
        // issues' worker; a watcher whose worker is gone is dropped.
        let mut state = empty();
        let heard = Arc::new(AtomicUsize::new(0));
        let counter = heard.clone();
        state.watchers.push((1, Box::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
            true
        })));
        state.watchers.push((2, Box::new(|| false)));
        state.insert(account("octo", "1"));
        state.remove("octo");
        assert_eq!(heard.load(Ordering::Relaxed), 2);
        assert_eq!(state.watchers.len(), 1);
    }
}
