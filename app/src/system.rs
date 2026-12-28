use std::{panic::PanicHookInfo, path::PathBuf, time::SystemTime};

use slint::PlatformError;
use windows::Win32::Foundation::SYSTEMTIME;

use crate::{IslandWindow, KeptSignIn, NotificationWindow};

/// What the application does with each panic, at this local time.
pub type Panicked = Box<dyn Fn(SYSTEMTIME, &PanicHookInfo) + Send + Sync>;

/// A screen of Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Main,
    Other,
}

/// What the application receives from Windows, and what it asks of Windows.
pub trait System {
    /// Makes this instance the only one of its version of the application;
    /// `false` when another instance of the same version runs.
    fn take_single_instance(&self) -> bool;
    /// The local time, in the time zone of Windows.
    fn local_time(&self) -> SYSTEMTIME;
    /// The short time format of Windows, such as `HH:mm`.
    fn short_time_format(&self) -> String;
    /// The short date format of Windows, such as `dd/MM/yyyy`.
    fn short_date_format(&self) -> String;
    /// The current date and time.
    fn now(&self) -> SystemTime;
    /// The date and the time `time`, in the time zone of Windows.
    fn to_local_time(&self, time: SystemTime) -> SYSTEMTIME;
    /// The path of the settings file, whether it exists or not.
    fn settings_file(&self) -> PathBuf;
    /// The path of the log file, whether it exists or not.
    fn log_file(&self) -> PathBuf;
    /// Calls `panicked` each time the code panics, in the thread that panics.
    fn watch_panics(&self, panicked: Panicked);
    /// Writes the startup entry, with which Windows starts the application
    /// when the user opens their session.
    fn write_startup_entry(&self);
    /// Deletes the startup entry, whether it exists or not.
    fn delete_startup_entry(&self);
    /// The sign-ins kept for the data source of this name, in any order.
    fn kept_sign_ins(&self, source: &str) -> Vec<KeptSignIn>;
    /// Keeps the sign-in to this data source, in place of the one of the same
    /// address.
    fn keep_sign_in(&self, source: &str, kept: &KeptSignIn);
    /// Deletes the sign-in of this address kept for this data source.
    fn delete_sign_in(&self, source: &str, address: &str);
    /// Opens the URL in the default browser.
    fn open_in_browser(&self, url: &str);
    /// Puts the text in the clipboard of Windows.
    fn copy_to_clipboard(&self, text: &str);
    /// Places the island at the top of the main screen, and keeps it there when
    /// the screens change, out of the taskbar and of Alt+Tab. Gives it the
    /// height of the main screen.
    fn place(&self, island: &IslandWindow);
    /// Reduces the window to the island while the panel is not displayed:
    /// outside the island, the pointer reaches the windows behind.
    fn set_region(&self, island: &IslandWindow, panel_displayed: bool);
    /// Puts the island in front of the other windows.
    fn bring_to_front(&self, island: &IslandWindow);
    /// Creates the window of the notification, not displayed, which stays in
    /// front of the island, out of the taskbar and of Alt+Tab, and which does
    /// not take the focus when it is displayed.
    fn create_notification(
        &self,
        island: &IslandWindow,
    ) -> Result<NotificationWindow, PlatformError>;
    /// Places the notification below the island.
    fn place_notification(&self, island: &IslandWindow, notification: &NotificationWindow);
    /// Puts the notification in front of the other windows.
    fn bring_notification_to_front(&self, notification: &NotificationWindow);
    /// Calls `came` each time a window of another application comes to the
    /// foreground.
    fn watch_foreground(&self, came: Box<dyn Fn()>);
    /// The screen that the window of the application in the foreground covers
    /// in full screen, if it covers one.
    fn full_screen_application(&self) -> Option<Screen>;
    /// Calls `changed` each time the full-screen application may have changed.
    fn watch_full_screen(&self, changed: Box<dyn Fn()>);
    /// Calls `resumed` each time the computer resumes from sleep.
    fn watch_resume(&self, resumed: Box<dyn Fn()>);
    /// Calls `returned` each time the computer gets access to the Internet
    /// back.
    fn watch_network(&self, returned: Box<dyn Fn()>);
    /// Calls `ended` when Windows ends the session of the user. Windows can stop
    /// the application as soon as `ended` returns.
    fn watch_session_end(&self, island: &IslandWindow, ended: Box<dyn Fn()>);
    /// Stops the application.
    fn stop(&self);
}
