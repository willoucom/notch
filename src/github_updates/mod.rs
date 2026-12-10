//! Updates from GitHub releases (spec UPD). The `github_updates` worker
//! thread checks the latest release at start then every 24 hours, and again
//! as soon as the internet connection comes back after a failed check; it
//! sleeps in `recv_timeout` in between. Clicking the notification asks it to
//! install the new version.

mod http;
mod install;
pub mod release;

use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::w;

use http::Client;
use release::Version;

/// Posted by the worker to the island window: `lparam` = boxed `Update`.
pub const WM_GITHUB_UPDATES: u32 = WM_APP + 4;

/// Between two checks (spec UPD, "Checking").
const PERIOD: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, PartialEq)]
pub enum Update {
    /// The latest release, after a successful check.
    Latest(Version),
    /// Installing this version failed (UPD AC6).
    InstallFailed(Version),
}

enum Message {
    Install(Version),
    /// The internet connection came back.
    NetworkBack,
    Stop,
}

/// True when this copy is the one the installer put in place (design D1):
/// its folder is the `InstallLocation` of Notch's uninstall entry.
pub fn is_installed() -> bool {
    // Spec SKL, fixed-data mode: the update check runs (design "Requests").
    if crate::fixed_data::active().is_some() {
        return true;
    }
    let (Some(installed), Ok(exe)) = (install_location(), std::env::current_exe()) else { return false };
    exe.parent().is_some_and(|folder| same_folder(folder, &installed))
}

fn same_folder(a: &Path, b: &str) -> bool {
    let a = a.to_string_lossy();
    a.trim_end_matches('\\').eq_ignore_ascii_case(b.trim_end_matches('\\'))
}

/// Written by Inno Setup under the `AppId` of `installer/notch.iss`.
fn install_location() -> Option<String> {
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{078E982D-0EB8-4E3D-8203-856ECBB69E6C}_is1");
    let mut buffer = vec![0u16; 1024];
    let mut size = (buffer.len() * size_of::<u16>()) as u32;
    let error = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            w!("InstallLocation"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if error.is_err() {
        return None;
    }
    // `size` counts the terminating null.
    let len = (size as usize / size_of::<u16>()).saturating_sub(1);
    Some(String::from_utf16_lossy(&buffer[..len]))
}

/// The island's handle on the thread. Dropping it stops the thread without
/// waiting for a request in progress.
pub struct Worker {
    sender: Sender<Message>,
}

impl Worker {
    pub fn start(hwnd: HWND) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let network = sender.clone();
        let hwnd = hwnd.0 as isize;
        let post = move |update: Update| post_update(hwnd, update);
        std::thread::Builder::new().name("github_updates".into()).spawn(move || run(receiver, network, post))?;
        Ok(Self { sender })
    }

    /// What clicking the notification of `version` does (UPD AC3).
    pub fn install_action(&self, version: Version) -> Box<dyn Fn()> {
        let sender = self.sender.clone();
        Box::new(move || {
            let _ = sender.send(Message::Install(version));
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // The network handler and the click actions hold senders too: stop explicitly.
        let _ = self.sender.send(Message::Stop);
    }
}

/// Returns false once the island window is gone.
fn post_update(hwnd: isize, update: Update) -> bool {
    let raw = Box::into_raw(Box::new(update));
    let posted = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_GITHUB_UPDATES, WPARAM(0), LPARAM(raw as isize)) };
    if posted.is_err() {
        // SAFETY: not posted, so still owned here.
        drop(unsafe { Box::from_raw(raw) });
        return false;
    }
    true
}

/// Takes back the update of a `WM_GITHUB_UPDATES` message.
///
/// # Safety
/// `lparam` must come from a `WM_GITHUB_UPDATES` message, and be taken once.
pub unsafe fn take_update(lparam: LPARAM) -> Update {
    unsafe { *Box::from_raw(lparam.0 as *mut Update) }
}

fn run(receiver: Receiver<Message>, network: Sender<Message>, post: impl Fn(Update) -> bool) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return;
    }
    let cookie = watch_network(network);
    // What the check freed goes back to Windows (spec SKL, design D15); here
    // rather than in `serve`, so that its tests stay off the process heap.
    let check = || {
        let result = latest();
        crate::memory::give_back();
        result
    };
    serve(&receiver, check, install::install, post, crate::log::event);
    if let Some(cookie) = cookie {
        let _ = NetworkInformation::RemoveNetworkStatusChanged(cookie);
    }
    unsafe { RoUninitialize() };
}

/// The worker's loop, apart from the network: `check` gives the latest
/// version or why the check failed, `install` starts the installer of a
/// version or says why it could not; `log` writes a failure to the log
/// (spec LOG, AC8).
fn serve(
    receiver: &Receiver<Message>,
    check: impl Fn() -> Result<Version, String>,
    install: impl Fn(Version) -> Result<(), String>,
    post: impl Fn(Update) -> bool,
    log: impl Fn(&str),
) {
    let mut due = Instant::now();
    let mut failed = false;
    loop {
        if due <= Instant::now() {
            match check() {
                Ok(version) => {
                    failed = false;
                    if !post(Update::Latest(version)) {
                        break;
                    }
                }
                Err(cause) => {
                    failed = true;
                    log(&format!("Update check failed: {cause}"));
                }
            }
            due = Instant::now() + PERIOD;
        }
        match receiver.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(Message::NetworkBack) if failed => due = Instant::now(),
            Ok(Message::NetworkBack) | Err(RecvTimeoutError::Timeout) => {}
            Ok(Message::Install(version)) => {
                if let Err(cause) = install(version) {
                    log(&format!("Update to {version} could not be installed: {cause}"));
                    if !post(Update::InstallFailed(version)) {
                        break;
                    }
                }
            }
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// The version of the latest release, or why the check failed (UPD AC10,
/// LOG AC8).
fn latest() -> Result<Version, String> {
    let network = |error: windows::core::Error| format!("{:#010x} {}", error.code().0, error.message());
    let location = Client::new()
        .map_err(network)?
        .redirect("/willoucom/notch/releases/latest")
        .map_err(network)?
        .ok_or("GitHub did not redirect to the latest release")?;
    release::from_location(&location).ok_or_else(|| "no version in the latest release's address".into())
}

/// Sends `NetworkBack` whenever the internet connection becomes available (UPD AC12).
fn watch_network(sender: Sender<Message>) -> Option<i64> {
    let handler = NetworkStatusChangedEventHandler::new(move |_| {
        if internet_available() {
            let _ = sender.send(Message::NetworkBack);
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

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    /// Runs the loop over `messages`, then `Stop`. `results` gives each
    /// check's result in turn; returns the number of checks and what was posted.
    fn serve_messages(messages: Vec<Message>, results: &[Option<Version>], install: bool) -> (usize, Vec<Update>) {
        serve_logged(messages, results, install).0
    }

    /// Same, with the lines written to the log.
    fn serve_logged(
        messages: Vec<Message>,
        results: &[Option<Version>],
        install: bool,
    ) -> ((usize, Vec<Update>), Vec<String>) {
        let (sender, receiver) = mpsc::channel();
        for message in messages.into_iter().chain([Message::Stop]) {
            sender.send(message).unwrap();
        }
        let checks = Cell::new(0);
        let posted = RefCell::new(Vec::new());
        let check = || {
            checks.set(checks.get() + 1);
            results.get(checks.get() - 1).copied().flatten().ok_or_else(|| "HTTP 503".to_string())
        };
        let logged = RefCell::new(Vec::new());
        serve(
            &receiver,
            check,
            |_| if install { Ok(()) } else { Err("the installer does not match its checksum".into()) },
            |update| {
                posted.borrow_mut().push(update);
                true
            },
            |line| logged.borrow_mut().push(line.to_string()),
        );
        ((checks.get(), posted.into_inner()), logged.into_inner())
    }

    #[test]
    fn checks_at_start() {
        // UPD AC1: the latest version is checked as soon as the worker starts.
        let (checks, posted) = serve_messages(vec![], &[Some(version("0.2.0"))], true);
        assert_eq!(checks, 1);
        assert_eq!(posted, [Update::Latest(version("0.2.0"))]);
    }

    #[test]
    fn failed_check_shows_nothing() {
        // UPD AC10: a check that fails posts nothing, and the worker keeps going.
        let (checks, posted) = serve_messages(vec![], &[None], true);
        assert_eq!(checks, 1);
        assert!(posted.is_empty());
    }

    #[test]
    fn failed_check_is_made_again_when_the_network_comes_back() {
        // UPD AC12: no waiting 24 hours after a check that failed at start.
        let (checks, posted) = serve_messages(vec![Message::NetworkBack], &[None, Some(version("0.2.0"))], true);
        assert_eq!(checks, 2);
        assert_eq!(posted, [Update::Latest(version("0.2.0"))]);
    }

    #[test]
    fn network_back_after_a_successful_check_changes_nothing() {
        // UPD "Checking": after a successful check, the next one waits 24 hours.
        let (checks, _) = serve_messages(vec![Message::NetworkBack], &[Some(version("0.2.0"))], true);
        assert_eq!(checks, 1);
    }

    #[test]
    fn failed_install_is_posted() {
        // UPD AC6: an installer that could not be started is reported.
        let (_, posted) = serve_messages(vec![Message::Install(version("0.2.0"))], &[None], false);
        assert_eq!(posted, [Update::InstallFailed(version("0.2.0"))]);
    }

    #[test]
    fn failed_check_and_install_are_logged() {
        // LOG AC8: a failed check and a failed install, each with its cause.
        let (_, logged) = serve_logged(vec![Message::Install(version("0.2.0"))], &[None], false);
        assert_eq!(
            logged,
            ["Update check failed: HTTP 503", "Update to 0.2.0 could not be installed: the installer does not match its checksum"]
        );
    }

    #[test]
    fn installed_folder_matches_its_uninstall_entry() {
        // UPD AC7: the copy in the folder the installer wrote is installed, another is not.
        let installed = r"C:\Users\someone\AppData\Local\Programs\Notch\";
        assert!(same_folder(Path::new(r"C:\Users\someone\AppData\Local\Programs\Notch"), installed));
        assert!(same_folder(Path::new(r"c:\users\someone\appdata\local\programs\notch"), installed));
        assert!(!same_folder(Path::new(r"E:\Develop\notch\target\release"), installed));
    }
}
