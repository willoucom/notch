//! Worker thread shared by the Outlook 365 components (specs OTK, OTC, D6):
//! token, HTTP and JSON off the UI thread, with one WinHTTP session and one
//! network handler. Each component registers a job with its own scope,
//! token, period and updates. The thread starts with the first job and stops
//! with the last one; it sleeps in `recv_timeout` between checks. The sign-in
//! dialog opens on a short-lived thread, so that it blocks no other job.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use super::auth::{Auth, TokenError};
use super::graph::{Client, GraphError};

/// What a component checks.
pub struct Job<T> {
    /// The component's name in the log (spec LOG, design D1).
    pub name: &'static str,
    /// Graph permission, e.g. `https://graph.microsoft.com/Mail.Read`.
    pub scope: &'static str,
    /// Delay between two checks.
    pub period: Duration,
    /// One request (blocking) and its parsing.
    pub fetch: fn(&Client, &str) -> Result<T, GraphError>,
}

pub enum Command {
    /// Check now (resumed).
    CheckNow,
    /// Check now, opening the Windows sign-in dialog if needed.
    SignIn,
}

pub enum Update<T> {
    /// `signed_in`: the check followed an explicit sign-in.
    Data { data: T, signed_in: bool },
    Problem(Problem),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    NeedsSignIn,
    AdminApproval,
    /// Network unavailable or service error.
    Unavailable,
}

/// Messages to the thread.
enum Message {
    Add(u32, Entry),
    Remove(u32),
    /// `None`: every job (network back).
    CheckNow(Option<u32>),
    SignIn(u32),
    /// The sign-in dialog of a job closed: its `Auth` back, with the token or the error.
    SignedIn(u32, Auth, Result<String, TokenError>),
    Stop,
}

/// Why a check posted no data.
enum Failure {
    /// The problem, the delay before the next check, and the cause for the log
    /// (spec LOG, design D5).
    Problem(Problem, Duration, String),
    /// The sign-in dialog is needed.
    Dialog,
}

/// The UI thread's handle on the running thread, shared by the jobs.
struct Thread {
    sender: Sender<Message>,
    next_id: Cell<u32>,
    handle: JoinHandle<()>,
}

impl Drop for Thread {
    fn drop(&mut self) {
        // The network handler holds a sender too: stop explicitly.
        let _ = self.sender.send(Message::Stop);
    }
}

thread_local! {
    static THREAD: RefCell<Weak<Thread>> = const { RefCell::new(Weak::new()) };
}

fn thread() -> std::io::Result<Rc<Thread>> {
    THREAD.with(|cell| {
        // A thread that ended on its own (WinRT unavailable) is not reused: a new one tries again.
        if let Some(thread) = cell.borrow().upgrade().filter(|thread| !thread.handle.is_finished()) {
            return Ok(thread);
        }
        let (sender, receiver) = mpsc::channel();
        let network = sender.clone();
        let handle = std::thread::Builder::new().name("microsoft365".into()).spawn(move || run(receiver, network))?;
        let thread = Rc::new(Thread { sender, next_id: Cell::new(0), handle });
        *cell.borrow_mut() = Rc::downgrade(&thread);
        Ok(thread)
    })
}

/// A component's job on the shared thread. Dropping it removes the job,
/// without waiting for a request in progress; the thread stops with the last job.
pub struct Worker {
    thread: Rc<Thread>,
    id: u32,
}

impl Worker {
    /// `post` hands an update to the component and returns false once it is
    /// gone. `sign_in`: the first check may open the Windows sign-in dialog,
    /// owned by `owner`. The first check runs at once.
    pub fn start<T: 'static>(
        post: impl Fn(Update<T>) -> bool + Clone + Send + 'static,
        owner: HWND,
        sign_in: bool,
        job: Job<T>,
    ) -> std::io::Result<Self> {
        let thread = thread()?;
        let id = thread.next_id.get();
        thread.next_id.set(id.wrapping_add(1));
        let post_problem = post.clone();
        let fetch = job.fetch;
        let entry = Entry {
            name: job.name,
            scope: job.scope,
            period: job.period,
            owner: owner.0 as isize,
            run: Box::new(move |client, token, signed_in| {
                let data = fetch(client, token)?;
                Ok(post(Update::Data { data, signed_in }))
            }),
            problem: Box::new(move |problem| post_problem(Update::Problem(problem))),
            auth: None,
            token: None,
            due: Instant::now(),
            sign_in,
            signing_in: false,
            signed_in: false,
        };
        let _ = thread.sender.send(Message::Add(id, entry));
        Ok(Self { thread, id })
    }

    pub fn send(&self, command: Command) {
        let message = match command {
            Command::CheckNow => Message::CheckNow(Some(self.id)),
            Command::SignIn => Message::SignIn(self.id),
        };
        let _ = self.thread.sender.send(message);
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.thread.sender.send(Message::Remove(self.id));
    }
}

/// Fetches and posts a job's data; returns false once the component is gone.
type RunJob = Box<dyn Fn(&Client, &str, bool) -> Result<bool, GraphError> + Send>;

/// A job on the thread.
struct Entry {
    name: &'static str,
    scope: &'static str,
    period: Duration,
    owner: isize,
    /// Fetches and posts the data; returns false once the component is gone.
    run: RunJob,
    /// Posts a problem; returns false once the component is gone.
    problem: Box<dyn Fn(Problem) -> bool + Send>,
    auth: Option<Auth>,
    /// Kept until Graph rejects it; WAM refreshes it on the next silent request.
    token: Option<String>,
    /// Next check.
    due: Instant,
    /// The next check may open the sign-in dialog.
    sign_in: bool,
    /// The sign-in dialog is open: no check until it closes.
    signing_in: bool,
    /// The next check follows a sign-in through the dialog.
    signed_in: bool,
}

fn run(receiver: Receiver<Message>, network: Sender<Message>) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return;
    }
    let sender = network.clone();
    let cookie = watch_network(network);
    let mut client: Option<Client> = None;
    let mut entries: Vec<(u32, Entry)> = Vec::new();
    'run: loop {
        let now = Instant::now();
        let mut checked = false;
        for (id, entry) in entries.iter_mut() {
            if !entry.signing_in && entry.due <= now {
                let delay = check(*id, entry, &mut client, &sender);
                entry.due = Instant::now() + delay;
                checked = true;
            }
        }
        // What the checks freed goes back to Windows (spec SKL, design D15).
        if checked {
            crate::memory::give_back();
        }
        // Without a job to check, the thread waits for a message or for `Stop`.
        let timeout = entries
            .iter()
            .filter(|(_, entry)| !entry.signing_in)
            .map(|(_, entry)| entry.due.saturating_duration_since(Instant::now()))
            .min()
            .unwrap_or(Duration::from_secs(3600));
        let first = match receiver.recv_timeout(timeout) {
            Ok(message) => message,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        // Messages queued meanwhile are applied together: one check follows them all.
        for message in std::iter::once(first).chain(std::iter::from_fn(|| receiver.try_recv().ok())) {
            let now = Instant::now();
            match message {
                Message::Add(id, entry) => entries.push((id, entry)),
                Message::Remove(id) => {
                    // LOG design D3: a removed job leaves no failure in progress.
                    for (_, entry) in entries.iter().filter(|(other, _)| *other == id) {
                        crate::log::forget(entry.name, None);
                    }
                    entries.retain(|(other, _)| *other != id);
                }
                Message::CheckNow(None) => entries.iter_mut().for_each(|(_, entry)| entry.due = now),
                Message::CheckNow(Some(id)) | Message::SignIn(id) => {
                    if let Some((_, entry)) = entries.iter_mut().find(|(other, _)| *other == id) {
                        entry.due = now;
                        // The dialog is already open.
                        entry.sign_in |= matches!(message, Message::SignIn(_)) && !entry.signing_in;
                    }
                }
                Message::SignedIn(id, auth, result) => {
                    if let Some((_, entry)) = entries.iter_mut().find(|(other, _)| *other == id) {
                        entry.auth = Some(auth);
                        entry.signing_in = false;
                        entry.due = now;
                        match result {
                            Ok(token) => {
                                entry.token = Some(token);
                                entry.signed_in = true;
                            }
                            Err(error) => {
                                // LOG design D6: a sign-in that fails; one the user closes is not a failure.
                                if !matches!(error, TokenError::Cancelled) {
                                    log_event(entry, &format!("sign-in failed: {error}"));
                                }
                                (entry.problem)(problem(&error));
                                entry.due = now + entry.period;
                            }
                        }
                    }
                }
                Message::Stop => break 'run,
            }
        }
    }
    if let Some(cookie) = cookie {
        let _ = NetworkInformation::RemoveNetworkStatusChanged(cookie);
    }
    drop(entries);
    drop(client);
    unsafe { RoUninitialize() };
}

/// Sends `CheckNow` for every job whenever the internet connection becomes available.
fn watch_network(sender: Sender<Message>) -> Option<i64> {
    let handler = NetworkStatusChangedEventHandler::new(move |_| {
        if internet_available() {
            let _ = sender.send(Message::CheckNow(None));
        }
        Ok(())
    });
    NetworkInformation::NetworkStatusChanged(&handler).ok()
}

fn internet_available() -> bool {
    NetworkInformation::GetInternetConnectionProfile()
        .and_then(|profile| profile.GetNetworkConnectivityLevel())
        .is_ok_and(|level| level == NetworkConnectivityLevel::InternetAccess)
}

/// One check of a job, posting its result. Returns the delay before the next one.
fn check(id: u32, entry: &mut Entry, client: &mut Option<Client>, sender: &Sender<Message>) -> Duration {
    let sign_in = std::mem::take(&mut entry.sign_in);
    let signed_in = std::mem::take(&mut entry.signed_in);
    match fetch(entry, client, sign_in, signed_in) {
        Ok(()) => {
            // LOG AC5: a check that succeeds ends a failure in progress.
            crate::log::check(entry.name, "", Ok(()));
            entry.period
        }
        Err(Failure::Problem(problem, delay, cause)) => {
            // LOG AC5 to AC7.
            crate::log::check(entry.name, "", Err(cause));
            (entry.problem)(problem);
            delay
        }
        Err(Failure::Dialog) => {
            let opened =
                entry.auth.take().is_some_and(|auth| open_dialog(id, auth, entry.owner, sender.clone()).is_ok());
            if opened {
                entry.signing_in = true;
            } else {
                crate::log::check(entry.name, "", Err("the Windows sign-in dialog could not open".into()));
                (entry.problem)(Problem::Unavailable);
            }
            entry.period
        }
    }
}

fn fetch(entry: &mut Entry, client: &mut Option<Client>, sign_in: bool, signed_in: bool) -> Result<(), Failure> {
    let period = entry.period;
    let unavailable = |cause: String| Failure::Problem(Problem::Unavailable, period, cause);
    if sign_in {
        entry.token = None;
    }
    if client.is_none() {
        *client = Some(Client::new().map_err(|error| unavailable(error.to_string()))?);
    }
    let client = client.as_ref().ok_or_else(|| unavailable("WinHTTP could not start".into()))?;
    for attempt in 0..2 {
        // Only the first attempt may open the dialog.
        let token = token(entry, sign_in && attempt == 0)?;
        match (entry.run)(client, &token, sign_in || signed_in) {
            Ok(_) => return Ok(()),
            // Expired or revoked: one more try with a fresh token.
            Err(GraphError::Unauthorized) if attempt == 0 => entry.token = None,
            Err(error @ GraphError::Unauthorized) => {
                entry.token = None;
                return Err(Failure::Problem(Problem::NeedsSignIn, period, format!("sign-in refused ({error})")));
            }
            Err(error @ GraphError::Throttled(after)) => {
                let delay = Duration::from_secs(after.unwrap_or(0).into()).max(period);
                return Err(Failure::Problem(Problem::Unavailable, delay, error.to_string()));
            }
            Err(error) => return Err(unavailable(error.to_string())),
        }
    }
    Err(unavailable("sign-in refused (HTTP 401)".into()))
}

fn token(entry: &mut Entry, sign_in: bool) -> Result<String, Failure> {
    let period = entry.period;
    if let Some(token) = &entry.token {
        return Ok(token.clone());
    }
    // Spec SKL, fixed-data mode: a fixed token, without WAM (design D7).
    if let Some(token) = crate::fixed_data::microsoft_token() {
        return Ok(token.into());
    }
    if entry.auth.is_none() {
        entry.auth = Some(Auth::new(entry.scope).map_err(|error| Failure::Problem(problem(&error), period, error.to_string()))?);
    }
    let auth = entry.auth.as_mut().ok_or_else(|| Failure::Problem(Problem::Unavailable, period, "no account broker".into()))?;
    match auth.silent() {
        Ok(token) => {
            entry.token = Some(token.clone());
            Ok(token)
        }
        Err(error @ TokenError::Failed(_)) if !sign_in => Err(Failure::Problem(Problem::Unavailable, period, error.to_string())),
        Err(error) if !sign_in => Err(Failure::Problem(problem(&error), period, format!("sign-in refused: {error}"))),
        // Any failure when the user asked to sign in: show the dialog.
        Err(_) => Err(Failure::Dialog),
    }
}

/// Opens the sign-in dialog, owned by `owner`, on a short-lived thread: it
/// blocks until the user closes it, and the other jobs keep their checks
/// meanwhile (design D6). The result comes back as `Message::SignedIn`.
fn open_dialog(id: u32, mut auth: Auth, owner: isize, sender: Sender<Message>) -> std::io::Result<()> {
    std::thread::Builder::new().name("microsoft365-sign-in".into()).spawn(move || {
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let result = match &initialized {
            Ok(()) => auth.interactive(HWND(owner as *mut _)),
            Err(error) => Err(error.clone().into()),
        };
        // `auth` is sent, or dropped if the worker stopped, before leaving WinRT.
        let _ = sender.send(Message::SignedIn(id, auth, result));
        if initialized.is_ok() {
            unsafe { RoUninitialize() };
        }
    })?;
    Ok(())
}

/// A line of a job that is not the result of a check (spec LOG, design D6).
/// Without an account: it is the work account Windows gives (design D1).
fn log_event(entry: &Entry, text: &str) {
    crate::log::event(&format!("{}: {text}", entry.name));
}

fn problem(error: &TokenError) -> Problem {
    match error {
        TokenError::NeedsSignIn | TokenError::Cancelled => Problem::NeedsSignIn,
        TokenError::AdminApprovalRequired => Problem::AdminApproval,
        TokenError::Failed(_) => Problem::Unavailable,
    }
}
