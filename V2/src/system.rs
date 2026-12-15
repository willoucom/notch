//! The data that the application receives from Windows. The test bench replaces
//! them with fixed data.

use std::time::Duration;

use design_system::{Accent, Theme};
use gpui_kit::{App, Bounds, Pixels, Task};
use windows::Win32::System::SystemInformation::GetLocalTime;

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
}

pub struct Windows;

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
}
