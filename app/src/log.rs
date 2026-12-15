//! The log of what went wrong (spec LOG): a text file next to the settings,
//! one line per event, opened from the menu.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::System::SystemInformation::GetLocalTime;

/// Size above which the log becomes the previous log (spec AC11).
const MAX_BYTES: u64 = 1024 * 1024;
/// Time between two lines of a failure that goes on (spec AC5, design D3).
const REMINDER_SECS: u64 = 60 * 60;

/// A point in time: seconds to compare, local text to write.
#[derive(Clone, Debug, PartialEq)]
struct Now {
    secs: u64,
    text: String,
}

impl Now {
    fn current() -> Self {
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let t = unsafe { GetLocalTime() };
        let text = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        Self { secs, text }
    }
}

/// A check failing since `since`, `count` times (design D3).
struct Failure {
    cause: String,
    since: Now,
    count: u32,
    last_line: u64,
}

/// The failures in progress, by `<source>, <account>`; empty when every
/// check succeeds (spec "Impact on principles").
static FAILURES: Mutex<Option<HashMap<String, Failure>>> = Mutex::new(None);

fn lock() -> MutexGuard<'static, Option<HashMap<String, Failure>>> {
    FAILURES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `%APPDATA%\<Notch|NotchDev>\notch.log` (spec AC12, design D2).
pub fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join(crate::storage::ROOT).join("notch.log"))
}

/// Writes one line at once (design D1).
pub fn event(text: &str) {
    let _guard = lock();
    write(&Now::current(), text);
}

/// A line of debug builds only (design D8): the release build writes nothing
/// (spec AC18).
pub fn debug(text: &str) {
    if cfg!(debug_assertions) {
        event(text);
    }
}

/// The result of one check of one account (design D1, D3). `account` may be
/// empty when the component does not know it yet.
pub fn check(source: &str, account: &str, result: Result<(), String>) {
    let key = if account.is_empty() { source.to_string() } else { format!("{source}, {account}") };
    let now = Now::current();
    let mut guard = lock();
    let failures = guard.get_or_insert_with(HashMap::new);
    if let Some(text) = checked(failures, key, result, &now) {
        write(&now, &text);
    }
}

/// Drops the failures in progress of an account removed, or with `None` of
/// every account of a component disabled: no line, and no entry left behind
/// (design D3).
pub fn forget(source: &str, account: Option<&str>) {
    if let Some(failures) = lock().as_mut() {
        forgotten(failures, source, account);
    }
}

fn forgotten(failures: &mut HashMap<String, Failure>, source: &str, account: Option<&str>) {
    let account_key = account.map(|account| format!("{source}, {account}"));
    let prefix = format!("{source}, ");
    failures.retain(|key, _| match &account_key {
        Some(account_key) => key != account_key,
        None => key != source && !key.starts_with(&prefix),
    });
}

/// "Notch quit", once: the end of the session and the end of the message loop
/// may both come (design D6).
pub fn quit() {
    static WRITTEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !WRITTEN.swap(true, std::sync::atomic::Ordering::SeqCst) {
        event("Notch quit");
    }
}

/// The panic hook's line (design D4). It does not take the lock: the panic
/// may have happened while it was held.
pub fn stopped(reason: &str) {
    write(&Now::current(), &format!("Notch stopped unexpectedly: {reason}"));
}

/// The reason of a panic: its message and where it happened (design D4).
pub fn panic_reason(info: &std::panic::PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into());
    reason(&message, info.location().map(|l| format!("{}:{}", l.file(), l.line())))
}

fn reason(message: &str, location: Option<String>) -> String {
    match location {
        Some(location) => format!("{message} at {location}"),
        None => message.to_string(),
    }
}

/// Opens the log in the editor Windows associates with `.log` files, or in
/// Notepad when there is none (design D7).
pub fn open() {
    use windows::Win32::UI::Shell::{SE_ERR_NOASSOC, ShellExecuteW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};

    let Some(path) = path() else { return };
    let file = HSTRING::from(path.as_os_str());
    let result = unsafe { ShellExecuteW(None, w!("open"), &file, None, None, SW_SHOWNORMAL) };
    if result.0 as usize == SE_ERR_NOASSOC as usize {
        unsafe { ShellExecuteW(None, w!("open"), w!("notepad.exe"), &file, None, SW_SHOWNORMAL) };
    }
}

fn write(now: &Now, text: &str) {
    let line = format!("{} {text}\r\n", now.text);
    #[cfg(debug_assertions)]
    eprint!("[log] {line}");
    if let Some(path) = path() {
        append(&path, &line);
    }
}

/// Appends a line, the log becoming the previous log first when the line
/// would take it above `MAX_BYTES` (design D2). Errors are dropped.
fn append(path: &Path, line: &str) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if size > 0 && size + line.len() as u64 > MAX_BYTES {
        let _ = fs::rename(path, path.with_file_name("notch.old.log"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

/// The line a check result writes, if any, and the failures in progress
/// updated (design D3).
fn checked(failures: &mut HashMap<String, Failure>, key: String, result: Result<(), String>, now: &Now) -> Option<String> {
    match result {
        Ok(()) => {
            let failure = failures.remove(&key)?;
            Some(format!("{key}: works again after {} failures since {}", failure.count, failure.since.text))
        }
        Err(cause) => match failures.get_mut(&key) {
            Some(failure) if failure.cause == cause => {
                failure.count += 1;
                if now.secs.saturating_sub(failure.last_line) < REMINDER_SECS {
                    return None;
                }
                failure.last_line = now.secs;
                Some(format!("{key}: still failing ({} times since {}): {cause}", failure.count, failure.since.text))
            }
            _ => {
                let text = format!("{key}: {cause}");
                failures.insert(key, Failure { cause, since: now.clone(), count: 1, last_line: now.secs });
                Some(text)
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: u64) -> Now {
        Now { secs: 1_000_000 + minute * 60, text: format!("t+{minute}") }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("notch-log-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    // The measurement build has its own name (SKL AC56).
    #[cfg(not(feature = "fixed-data"))]
    #[test]
    fn debug_log_is_kept_apart() {
        // LOG AC12: the debug build's log is under NotchDev, as its settings.
        let path = path().unwrap();
        assert!(path.ends_with(r"NotchDev\notch.log"), "{}", path.display());
    }

    #[test]
    fn lines_are_appended_in_order() {
        // LOG AC3: the start then the quit, each on its own line.
        let path = folder("order").join("notch.log");
        append(&path, "2026-12-09 10:00:00 Notch 1.2.3 started\r\n");
        append(&path, "2026-12-09 10:05:00 Notch quit\r\n");
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text, "2026-12-09 10:00:00 Notch 1.2.3 started\r\n2026-12-09 10:05:00 Notch quit\r\n");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn log_turns_over_at_one_megabyte() {
        // LOG AC11: a new log beyond 1 MiB, one previous log, 2 MiB at most.
        let dir = folder("rotation");
        let path = dir.join("notch.log");
        let line = format!("{}\r\n", "x".repeat(998));
        for _ in 0..3000 {
            append(&path, &line);
        }
        let current = fs::metadata(&path).unwrap().len();
        let previous = fs::metadata(dir.join("notch.old.log")).unwrap().len();
        assert!(current <= MAX_BYTES && previous <= MAX_BYTES);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn checks_that_succeed_log_nothing() {
        // LOG AC13.
        let mut failures = HashMap::new();
        for minute in 0..1440 {
            assert_eq!(checked(&mut failures, "GitLab, ada".into(), Ok(()), &at(minute)), None);
        }
        assert!(failures.is_empty());
    }

    #[test]
    fn failure_in_a_loop_is_logged_every_hour() {
        // LOG AC5: 2 h 30 of failures at one check per minute, then a success.
        let mut failures = HashMap::new();
        let cause = || Err("HTTP 500".to_string());
        let lines: Vec<String> =
            (0..150).filter_map(|minute| checked(&mut failures, "GitLab, ada".into(), cause(), &at(minute))).collect();
        assert_eq!(
            lines,
            [
                "GitLab, ada: HTTP 500",
                "GitLab, ada: still failing (61 times since t+0): HTTP 500",
                "GitLab, ada: still failing (121 times since t+0): HTTP 500",
            ]
        );
        let back = checked(&mut failures, "GitLab, ada".into(), Ok(()), &at(150));
        assert_eq!(back.as_deref(), Some("GitLab, ada: works again after 150 failures since t+0"));
        assert!(failures.is_empty());
    }

    #[test]
    fn another_cause_is_logged_in_full() {
        // LOG AC16: a new cause, in full, counted from one.
        let mut failures = HashMap::new();
        checked(&mut failures, "Gmail, ada".into(), Err("HTTP 500".into()), &at(0));
        checked(&mut failures, "Gmail, ada".into(), Err("HTTP 500".into()), &at(1));
        let line = checked(&mut failures, "Gmail, ada".into(), Err("HTTP 503".into()), &at(2));
        assert_eq!(line.as_deref(), Some("Gmail, ada: HTTP 503"));
        let back = checked(&mut failures, "Gmail, ada".into(), Ok(()), &at(3));
        assert_eq!(back.as_deref(), Some("Gmail, ada: works again after 1 failures since t+2"));
    }

    #[test]
    fn accounts_fail_apart() {
        // LOG AC5: each account has its own failure.
        let mut failures = HashMap::new();
        assert!(checked(&mut failures, "GitLab, ada".into(), Err("HTTP 500".into()), &at(0)).is_some());
        assert!(checked(&mut failures, "GitLab, bob".into(), Err("HTTP 500".into()), &at(0)).is_some());
        assert!(checked(&mut failures, "GitLab, bob".into(), Ok(()), &at(1)).is_some());
        assert_eq!(failures.len(), 1);
    }

    #[test]
    fn removed_accounts_leave_no_failure() {
        // LOG design D3: an account removed or a component disabled while failing.
        let mut failures = HashMap::new();
        for key in ["GitLab, ada", "GitLab, bob", "Gmail, ada", "Outlook 365", "Outlook 365 calendar"] {
            checked(&mut failures, key.into(), Err("HTTP 500".into()), &at(0));
        }
        forgotten(&mut failures, "GitLab", Some("ada"));
        assert!(!failures.contains_key("GitLab, ada") && failures.contains_key("GitLab, bob"));
        forgotten(&mut failures, "GitLab", None);
        forgotten(&mut failures, "Outlook 365", None);
        let mut left: Vec<&String> = failures.keys().collect();
        left.sort();
        assert_eq!(left, ["Gmail, ada", "Outlook 365 calendar"]);
    }

    #[test]
    fn panic_reason_names_the_place() {
        // LOG AC9.
        assert_eq!(reason("index out of bounds", Some("src/island.rs:12".into())), "index out of bounds at src/island.rs:12");
        assert_eq!(reason("boom", None), "boom");
    }
}
