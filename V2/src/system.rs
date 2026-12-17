//! The data that the application receives from Windows. The test bench replaces
//! them with fixed data.

use std::time::Duration;

use design_system::{Accent, Theme};
use gpui_kit::{App, Bounds, Pixels, Task};
use windows::{
    Win32::{
        Foundation::{HWND, POINT},
        System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime},
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIM_ADD, NIM_DELETE, NIM_SETVERSION, NOTIFYICON_VERSION_4,
                NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                DestroyIcon, GetCursorPos, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW,
                SM_CXSMICON, WM_APP,
            },
        },
    },
    core::PCWSTR,
};

/// What the notification icon sends to the window it was added with, in the
/// format of `NOTIFYICON_VERSION_4`.
pub const NOTIFICATION_ICON_MESSAGE: u32 = WM_APP + 1;

/// The identifier of the icon in `notch.rc`.
const ICON_RESOURCE: PCWSTR = PCWSTR(1 as _);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub hour: u16,
    pub minute: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub bounds: Bounds<Pixels>,
    pub is_main: bool,
}

pub trait System {
    fn screens(&self, cx: &App) -> Vec<Screen>;
    fn local_time(&self) -> LocalTime;
    /// Completes when the minute of the local time ends.
    fn minute_end(&self, cx: &App) -> Task<()>;
    fn theme(&self, cx: &App) -> Theme;
    fn accent(&self) -> Accent;
    /// In physical pixels. `None` while Windows shows another desktop, such as
    /// the lock screen.
    fn mouse_pointer(&self) -> Option<POINT>;
    /// The icon sends `NOTIFICATION_ICON_MESSAGE` to `window`.
    fn add_notification_icon(&self, window: HWND);
    fn remove_notification_icon(&self, window: HWND);
}

pub struct Windows;

fn notification_icon(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        ..Default::default()
    }
}

impl System for Windows {
    fn screens(&self, cx: &App) -> Vec<Screen> {
        let main = cx.primary_display().map(|display| display.id());
        cx.displays()
            .into_iter()
            .map(|display| Screen {
                bounds: display.bounds(),
                is_main: Some(display.id()) == main,
            })
            .collect()
    }

    fn local_time(&self) -> LocalTime {
        let now = unsafe { GetLocalTime() };
        LocalTime {
            hour: now.wHour,
            minute: now.wMinute,
        }
    }

    fn minute_end(&self, cx: &App) -> Task<()> {
        let now = unsafe { GetLocalTime() };
        let elapsed = u64::from(now.wSecond) * 1000 + u64::from(now.wMilliseconds);
        let remaining = Duration::from_millis(60_000_u64.saturating_sub(elapsed));
        cx.background_executor().timer(remaining)
    }

    fn theme(&self, cx: &App) -> Theme {
        Theme::from_windows(cx)
    }

    fn accent(&self) -> Accent {
        Accent::from_windows().expect("Windows gives its accent color")
    }

    fn mouse_pointer(&self) -> Option<POINT> {
        let mut pointer = POINT::default();
        unsafe { GetCursorPos(&mut pointer) }.ok()?;
        Some(pointer)
    }

    fn add_notification_icon(&self, window: HWND) {
        unsafe {
            let size = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(window));
            let module = GetModuleHandleW(None).expect("the executable is loaded");
            let icon = LoadImageW(
                Some(module.into()),
                ICON_RESOURCE,
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            )
            .expect("the executable contains its icon");
            let icon = HICON(icon.0);

            let mut data = notification_icon(window);
            data.uFlags = NIF_MESSAGE | NIF_ICON;
            data.uCallbackMessage = NOTIFICATION_ICON_MESSAGE;
            data.hIcon = icon;
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            // Fails without a taskbar, which announces itself when it starts.
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            let _ = DestroyIcon(icon);
        }
    }

    fn remove_notification_icon(&self, window: HWND) {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &notification_icon(window)) };
    }
}
