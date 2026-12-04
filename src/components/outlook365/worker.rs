//! Worker thread of the Outlook 365 component (spec 004): token, HTTP and
//! JSON off the UI thread. Sleeps in `recv_timeout` between checks; results
//! are posted to the component as `Update`s.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use super::auth::{Auth, TokenError};
use super::graph::{Client, GraphError, Inbox};
use crate::components::Poster;

/// Spec 004: the Inbox is checked every 60 seconds.
const PERIOD: Duration = Duration::from_secs(60);

pub enum Command {
    /// Check now (enabled, resumed, network back).
    CheckNow,
    /// Check now, opening the Windows sign-in dialog if needed.
    SignIn,
    Stop,
}

pub enum Update {
    /// `signed_in`: the check followed an explicit sign-in.
    Inbox { inbox: Inbox, signed_in: bool },
    Problem(Problem),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    NeedsSignIn,
    AdminApproval,
    /// Network unavailable or service error.
    Unavailable,
}

/// Handle on the thread. Dropping it stops the thread after the request in
/// progress, without waiting for it.
pub struct Worker {
    sender: Sender<Command>,
}

impl Worker {
    /// `sign_in`: the first check may open the Windows sign-in dialog.
    pub fn start(poster: Poster, owner: HWND, sign_in: bool) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let network = sender.clone();
        let owner = owner.0 as isize;
        std::thread::Builder::new()
            .name("outlook365".into())
            .spawn(move || run(receiver, network, poster, owner, sign_in))?;
        Ok(Self { sender })
    }

    pub fn send(&self, command: Command) {
        let _ = self.sender.send(command);
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // The network handler holds a sender too: stop explicitly.
        let _ = self.sender.send(Command::Stop);
    }
}

fn run(receiver: Receiver<Command>, network: Sender<Command>, poster: Poster, owner: isize, mut sign_in: bool) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        poster.post(Box::new(Update::Problem(Problem::Unavailable)));
        return;
    }
    let cookie = watch_network(network);
    let mut session = Session { owner, auth: None, client: None, token: None };
    loop {
        let (update, delay) = session.check(sign_in);
        if !poster.post(Box::new(update)) {
            break;
        }
        sign_in = false;
        match wait(&receiver, delay) {
            Command::CheckNow => {}
            Command::SignIn => sign_in = true,
            Command::Stop => break,
        }
    }
    if let Some(cookie) = cookie {
        let _ = NetworkInformation::RemoveNetworkStatusChanged(cookie);
    }
    drop(session);
    unsafe { RoUninitialize() };
}

/// Sends `CheckNow` whenever the internet connection becomes available.
fn watch_network(sender: Sender<Command>) -> Option<i64> {
    let handler = NetworkStatusChangedEventHandler::new(move |_| {
        if internet_available() {
            let _ = sender.send(Command::CheckNow);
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

/// Next command, or `CheckNow` after `delay`. Commands queued meanwhile are
/// merged: one check follows them all.
fn wait(receiver: &Receiver<Command>, delay: Duration) -> Command {
    let mut next = match receiver.recv_timeout(delay) {
        Ok(command) => command,
        Err(RecvTimeoutError::Timeout) => return Command::CheckNow,
        Err(RecvTimeoutError::Disconnected) => return Command::Stop,
    };
    while let Ok(command) = receiver.try_recv() {
        next = match (next, command) {
            (Command::Stop, _) | (_, Command::Stop) => Command::Stop,
            (Command::SignIn, _) | (_, Command::SignIn) => Command::SignIn,
            _ => Command::CheckNow,
        };
    }
    next
}

struct Session {
    owner: isize,
    auth: Option<Auth>,
    client: Option<Client>,
    /// Kept until Graph rejects it; WAM refreshes it on the next silent request.
    token: Option<String>,
}

impl Session {
    /// One check: the update to post and the delay before the next one.
    fn check(&mut self, sign_in: bool) -> (Update, Duration) {
        match self.inbox(sign_in) {
            Ok(inbox) => (Update::Inbox { inbox, signed_in: sign_in }, PERIOD),
            Err((problem, delay)) => (Update::Problem(problem), delay),
        }
    }

    fn inbox(&mut self, sign_in: bool) -> Result<Inbox, (Problem, Duration)> {
        let unavailable = (Problem::Unavailable, PERIOD);
        if sign_in {
            self.token = None;
        }
        if self.client.is_none() {
            self.client = Some(Client::new().map_err(|_| unavailable)?);
        }
        for attempt in 0..2 {
            let token = self.token(sign_in)?;
            let client = self.client.as_ref().ok_or(unavailable)?;
            match client.inbox(&token) {
                Ok(inbox) => return Ok(inbox),
                // Expired or revoked: one more try with a fresh token.
                Err(GraphError::Unauthorized) if attempt == 0 => self.token = None,
                Err(GraphError::Unauthorized) => {
                    self.token = None;
                    return Err((Problem::NeedsSignIn, PERIOD));
                }
                Err(GraphError::Throttled(after)) => {
                    let delay = Duration::from_secs(after.unwrap_or(0).into()).max(PERIOD);
                    return Err((Problem::Unavailable, delay));
                }
                Err(_) => return Err(unavailable),
            }
        }
        Err(unavailable)
    }

    fn token(&mut self, sign_in: bool) -> Result<String, (Problem, Duration)> {
        if let Some(token) = &self.token {
            return Ok(token.clone());
        }
        if self.auth.is_none() {
            self.auth = Some(Auth::new().map_err(|error| (problem(error), PERIOD))?);
        }
        let auth = self.auth.as_mut().ok_or((Problem::Unavailable, PERIOD))?;
        let token = match auth.silent() {
            Ok(token) => token,
            Err(TokenError::Failed(_)) if !sign_in => return Err((Problem::Unavailable, PERIOD)),
            Err(error) if !sign_in => return Err((problem(error), PERIOD)),
            // Any failure when the user asked to sign in: show the dialog.
            Err(_) => auth.interactive(HWND(self.owner as *mut _)).map_err(|error| (problem(error), PERIOD))?,
        };
        self.token = Some(token.clone());
        Ok(token)
    }
}

fn problem(error: TokenError) -> Problem {
    match error {
        TokenError::NeedsSignIn | TokenError::Cancelled => Problem::NeedsSignIn,
        TokenError::AdminApprovalRequired => Problem::AdminApproval,
        TokenError::Failed(_) => Problem::Unavailable,
    }
}
