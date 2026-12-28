//! The log file described in `specs/structural/app.md`.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    panic::PanicHookInfo,
    path::Path,
};

use slint::PlatformError;
use windows::Win32::Foundation::SYSTEMTIME;

use crate::System;

/// Adds this entry to the log file, at the current local time.
pub fn add(system: &dyn System, text: &str) {
    add_at(&system.log_file(), &system.local_time(), text);
}

/// Adds the error with which the event loop stops to the log file.
pub fn add_error(system: &dyn System, error: &PlatformError) {
    add(system, &format!("Error: {error}"));
}

/// Adds each panic of the code to the log file.
pub fn watch_panics(system: &dyn System) {
    let file = system.log_file();
    system.watch_panics(Box::new(move |time, panic| {
        add_at(&file, &time, &panic_text(panic));
    }));
}

fn panic_text(panic: &PanicHookInfo) -> String {
    let location = panic.location().expect("Rust gives the place of a panic");
    let message = panic.payload_as_str().unwrap_or_default();
    format!(
        "Panic at {}:{}: {message}",
        location.file(),
        location.line()
    )
}

fn add_at(file: &Path, time: &SYSTEMTIME, text: &str) {
    let entry = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {text}\n",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    );
    // A log file that cannot be written changes nothing for the user.
    let _ = append(file, &entry);
}

fn append(file: &Path, entry: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    // In one write: a panic of another thread can add an entry at the same
    // time.
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?
        .write_all(entry.as_bytes())
}
