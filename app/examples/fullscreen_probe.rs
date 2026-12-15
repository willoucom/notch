//! Checks full-screen detection by hand (spec SKL, design risk of task T18).
//! Prints every `ABN_FULLSCREENAPP` with the foreground window and whether it
//! is on the primary monitor. Shows a red topmost, non-activating window at
//! the top center of the primary monitor, to see whether a topmost window
//! stays visible over a full-screen application. Close the console to quit.
//!
//!     cargo run --example fullscreen_probe

#[path = "../src/fullscreen.rs"]
mod fullscreen;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

fn main() -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class_name = w!("NotchFullscreenProbe");
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hbrBackground: CreateSolidBrush(COLORREF(0x0000FF)),
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(E_FAIL.into());
        }
        let width = 200;
        let x = (GetSystemMetrics(SM_CXSCREEN) - width) / 2;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("Notch full-screen probe"),
            WS_POPUP,
            x,
            0,
            width,
            32,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let _appbar = fullscreen::AppBar::new(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        println!("Waiting for ABN_FULLSCREENAPP…");

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == fullscreen::WM_APPBAR
        && let Some(opening) = fullscreen::decode(wparam, lparam)
    {
        let mut title = [0u16; 256];
        let len = unsafe { GetWindowTextW(GetForegroundWindow(), &mut title) } as usize;
        println!(
            "ABN_FULLSCREENAPP {} | foreground: \"{}\" | on primary monitor: {}",
            if opening { "OPENING" } else { "CLOSING" },
            String::from_utf16_lossy(&title[..len]),
            fullscreen::foreground_on_primary(),
        );
        return LRESULT(0);
    }
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
