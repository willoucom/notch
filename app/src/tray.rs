//! Notification area icon and the Settings / Quit menu (spec CMP).

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

use crate::render::Renderer;

/// Callback message sent by the shell to the island window.
pub const WM_TRAY: u32 = WM_APP + 1;
/// `NIN_SELECT | NINF_KEY`, not exported by the `windows` crate.
pub const NIN_KEYSELECT: u32 = NIN_SELECT | 0x1;

const ICON_ID: u32 = 1;

pub enum MenuCommand {
    Settings,
    /// "Open log" (spec LOG, AC1).
    OpenLog,
    Quit,
    /// Debug builds: "Simulate new mail" (spec SKL, AC15).
    #[cfg(debug_assertions)]
    SimulateMail,
}

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
}

impl Tray {
    pub fn new(hwnd: HWND, dpi: u32) -> Result<Self> {
        let tray = Self { hwnd, icon: draw_icon(dpi)? };
        tray.add();
        Ok(tray)
    }

    /// Registers the icon with the shell. Also called on `TaskbarCreated`.
    pub fn add(&self) {
        unsafe {
            let mut data = self.data();
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    /// Redraws the icon for a new DPI.
    pub fn set_dpi(&mut self, dpi: u32) {
        let Ok(icon) = draw_icon(dpi) else { return };
        unsafe {
            let _ = DestroyIcon(self.icon);
            self.icon = icon;
            let _ = Shell_NotifyIconW(NIM_MODIFY, &self.data());
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        for (dst, src) in data.szTip.iter_mut().zip("Notch".encode_utf16()) {
            *dst = src;
        }
        data
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            let _ = DestroyIcon(self.icon);
        }
    }
}

/// Message broadcast by Explorer when the taskbar is (re)created.
pub fn taskbar_created_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

/// Shows the menu at the cursor and returns the chosen command.
/// Runs a modal loop: call it without holding the island state borrowed.
pub fn show_menu(hwnd: HWND) -> Option<MenuCommand> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Settings…"));
        let _ = AppendMenuW(menu, MF_STRING, 4, w!("Open log"));
        let _ = AppendMenuW(menu, MF_STRING, 2, w!("Quit"));
        #[cfg(debug_assertions)]
        let _ = AppendMenuW(menu, MF_STRING, 3, w!("Simulate new mail"));
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        // Without the foreground, the menu would not close when clicking elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let command = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, cursor.x, cursor.y, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match command.0 {
            1 => Some(MenuCommand::Settings),
            2 => Some(MenuCommand::Quit),
            4 => Some(MenuCommand::OpenLog),
            #[cfg(debug_assertions)]
            3 => Some(MenuCommand::SimulateMail),
            _ => None,
        }
    }
}

/// Draws a white pill on a transparent background at the small icon size.
fn draw_icon(dpi: u32) -> Result<HICON> {
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16);
    let mut renderer = Renderer::new()?;
    renderer.resize(SIZE { cx: size, cy: size })?;
    let s = size as f32;
    let white = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    let brush = unsafe { renderer.target().CreateSolidColorBrush(&white, None)? };
    renderer.draw(|target| unsafe {
        let height = s * 0.42;
        let shape = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: s * 0.06,
                top: (s - height) / 2.0,
                right: s * 0.94,
                bottom: (s + height) / 2.0,
            },
            radiusX: height / 2.0,
            radiusY: height / 2.0,
        };
        target.FillRoundedRectangle(&shape, &brush);
    })?;

    // Icons take straight (non-premultiplied) alpha.
    let mut pixels = renderer.pixels().to_vec();
    for px in pixels.as_chunks_mut::<4>().0 {
        let alpha = px[3] as u32;
        for channel in &mut px[..3] {
            if let Some(straight) = (*channel as u32 * 255 + alpha / 2).checked_div(alpha) {
                *channel = straight.min(255) as u8;
            }
        }
    }

    unsafe {
        let color = CreateBitmap(size, size, 1, 32, Some(pixels.as_ptr().cast()));
        // All-zero AND mask: the color bitmap's alpha does the job. Rows are word-aligned.
        let mask_bits = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
        let mask = CreateBitmap(size, size, 1, 1, Some(mask_bits.as_ptr().cast()));
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info);
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}
