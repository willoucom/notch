//! Full-screen application detection (spec SKL, AC25 to AC28).
//!
//! The window registers as an application desktop toolbar without reserving
//! any screen space, only to receive `ABN_FULLSCREENAPP` from the shell: no
//! hook and no timer.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Callback message sent by the shell to the registered window.
pub const WM_APPBAR: u32 = WM_APP + 3;

pub struct AppBar {
    hwnd: HWND,
}

impl AppBar {
    pub fn new(hwnd: HWND) -> Self {
        let appbar = Self { hwnd };
        appbar.register();
        appbar
    }

    /// Registers with the shell. Also called on `TaskbarCreated`.
    pub fn register(&self) {
        let mut data = self.data();
        data.uCallbackMessage = WM_APPBAR;
        unsafe { SHAppBarMessage(ABM_NEW, &mut data) };
    }

    fn data(&self) -> APPBARDATA {
        APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() }
    }
}

impl Drop for AppBar {
    fn drop(&mut self) {
        let mut data = self.data();
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
    }
}

/// Decodes a `WM_APPBAR` message: `Some(true)` when a full-screen
/// application opens, `Some(false)` when it closes, `None` otherwise.
pub fn decode(wparam: WPARAM, lparam: LPARAM) -> Option<bool> {
    (wparam.0 as u32 == ABN_FULLSCREENAPP).then_some(lparam.0 != 0)
}

/// Whether the foreground window is on the primary monitor, where the island is.
pub fn foreground_on_primary() -> bool {
    unsafe {
        let foreground = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONULL);
        let primary = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        !foreground.is_invalid() && foreground == primary
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_full_screen_notifications() {
        // SKL AC25, AC26: an application opens, then leaves, full screen.
        let full_screen = WPARAM(ABN_FULLSCREENAPP as usize);
        assert_eq!(decode(full_screen, LPARAM(1)), Some(true));
        assert_eq!(decode(full_screen, LPARAM(0)), Some(false));
        assert_eq!(decode(WPARAM(ABN_POSCHANGED as usize), LPARAM(1)), None);
    }
}
