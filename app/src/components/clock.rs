//! Clock component (spec CLK): local time as `HH:MM`, 24-hour format.

use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetCoalescableTimer};
use windows::core::{Result, w};

use windows::Win32::Foundation::HWND;

use super::{Component, Descriptor, Extras, Frame, Host, Response, SystemEvent};

pub const DESCRIPTOR: Descriptor =
    Descriptor { id: "clock", name: "Clock", enabled_by_default: true, options: &[], accounts: false, extras: Extras::NONE, create: Clock::create };

/// Font size in DIPs.
const FONT_SIZE: f32 = 14.0;
/// Delay after the minute boundary, so the timer never fires on the old minute.
const AFTER_BOUNDARY_MS: u32 = 20;
/// Lets Windows group the wake-up with other timers.
const TOLERANCE_MS: u32 = 100;

struct Clock {
    hwnd: HWND,
    timer_id: usize,
    /// Shared with the other enabled components (spec OTC, D5).
    factory: Rc<IDWriteFactory>,
    format: IDWriteTextFormat,
    brush: Option<ID2D1SolidColorBrush>,
}

impl Clock {
    fn create(host: Host) -> Result<Box<dyn Component>> {
        let factory = super::fonts::factory()?;
        let format = text_format(&factory, host.scale)?;
        let clock = Clock { hwnd: host.hwnd(), timer_id: host.timer_id, factory, format, brush: None };
        clock.schedule();
        Ok(Box::new(clock))
    }

    /// Arms the timer for just after the next minute boundary. Always computed
    /// from the current time, so an early or late tick corrects itself.
    fn schedule(&self) {
        let now = unsafe { GetLocalTime() };
        let to_next_minute = (59 - now.wSecond.min(59) as u32) * 1000 + (1000 - now.wMilliseconds.min(999) as u32);
        unsafe {
            SetCoalescableTimer(
                Some(self.hwnd),
                self.timer_id,
                to_next_minute + AFTER_BOUNDARY_MS,
                None,
                TOLERANCE_MS,
            );
        }
    }
}

fn text_format(factory: &IDWriteFactory, scale: f32) -> Result<IDWriteTextFormat> {
    unsafe {
        // The render target works in physical pixels: scale the size by hand.
        // A missing family falls back to the system UI font.
        let format = factory.CreateTextFormat(
            w!("Segoe UI Variable Text"),
            None,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            FONT_SIZE * scale,
            w!("en-us"),
        )?;
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        Ok(format)
    }
}

/// `HH:MM` in UTF-16, without allocation.
fn format_time(hour: u16, minute: u16) -> [u16; 5] {
    let digit = |n: u16| u16::from(b'0') + n % 10;
    [digit(hour / 10), digit(hour), u16::from(b':'), digit(minute / 10), digit(minute)]
}

impl Component for Clock {
    fn release_device_resources(&mut self) {
        self.brush = None;
    }

    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        if self.brush.is_none() {
            let white = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
            self.brush = unsafe { target.CreateSolidColorBrush(&white, None) }.ok();
        }
        let Some(brush) = &self.brush else { return };

        let now = unsafe { GetLocalTime() };
        let text = format_time(now.wHour, now.wMinute);
        // Centered in the island's top row: the whole collapsed island (CLK AC5).
        unsafe {
            target.DrawText(
                &text,
                &self.format,
                &frame.row,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn on_timer(&mut self) -> Response {
        self.schedule();
        Response::REDRAW
    }

    fn on_event(&mut self, event: SystemEvent) -> Response {
        match event {
            SystemEvent::TimeChanged | SystemEvent::Resumed => {
                self.schedule();
                Response::REDRAW
            }
            SystemEvent::ScaleChanged(scale) => {
                if let Ok(format) = text_format(&self.factory, scale) {
                    self.format = format;
                }
                Response::REDRAW
            }
        }
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), self.timer_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::format_time;

    fn text(hour: u16, minute: u16) -> String {
        String::from_utf16(&format_time(hour, minute)).unwrap()
    }

    #[test]
    fn formats_24_hour_with_leading_zeros() {
        // CLK AC1.
        assert_eq!(text(0, 0), "00:00");
        assert_eq!(text(9, 5), "09:05");
        assert_eq!(text(23, 41), "23:41");
    }
}
