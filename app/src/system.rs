use std::path::PathBuf;

use windows::Win32::Foundation::SYSTEMTIME;

use crate::IslandWindow;

/// What the application receives from Windows, and what it asks of Windows.
pub trait System {
    /// Makes this instance the only one of its version of the application;
    /// `false` when another instance of the same version runs.
    fn take_single_instance(&self) -> bool;
    /// The local time, in the time zone of Windows.
    fn local_time(&self) -> SYSTEMTIME;
    /// The short time format of Windows, such as `HH:mm`.
    fn short_time_format(&self) -> String;
    /// The path of the settings file, whether it exists or not.
    fn settings_file(&self) -> PathBuf;
    /// Writes the startup entry, with which Windows starts the application
    /// when the user opens their session.
    fn write_startup_entry(&self);
    /// Deletes the startup entry, whether it exists or not.
    fn delete_startup_entry(&self);
    /// Places the island at the top of the main screen, out of the taskbar
    /// and of Alt+Tab.
    fn place(&self, island: &IslandWindow);
    /// Reduces the window to the island while the panel is not displayed:
    /// outside the island, the pointer reaches the windows behind.
    fn set_region(&self, island: &IslandWindow, panel_displayed: bool);
    /// Puts the island in front of the other windows.
    fn bring_to_front(&self, island: &IslandWindow);
    /// Calls `came` each time a window of another application comes to the
    /// foreground.
    fn watch_foreground(&self, came: Box<dyn Fn()>);
    /// Stops the application.
    fn stop(&self);
}
