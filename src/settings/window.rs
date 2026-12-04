//! Settings panel (spec 002): one checkbox per component. Created on demand,
//! destroyed on close; nothing of it remains once closed.

use std::cell::RefCell;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::components::REGISTRY;

const CLASS_NAME: PCWSTR = w!("NotchSettings");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0);
const CHECKBOX_ID_BASE: usize = 1000;

/// Layout in DIPs.
const MARGIN: i32 = 16;
const ROW: i32 = 28;
const WIDTH: i32 = 280;

struct Panel {
    hwnd: HWND,
    font: HFONT,
    boxes: Vec<HWND>,
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

fn panel_hwnd() -> Option<HWND> {
    PANEL.with(|panel| panel.borrow().as_ref().map(|p| p.hwnd))
}

/// Opens the panel, or brings the existing one to the front.
/// `states` holds the enabled state of each `REGISTRY` entry.
pub fn open(states: &[bool]) {
    if let Some(hwnd) = panel_hwnd() {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }
    let _ = create(states);
}

/// Keyboard navigation (Tab, Space, Esc) for the panel. Returns true when
/// the message was handled and must not be dispatched.
pub fn handle_dialog_message(msg: &MSG) -> bool {
    match panel_hwnd() {
        Some(hwnd) => unsafe { IsDialogMessageW(hwnd, msg).as_bool() },
        None => false,
    }
}

fn create(states: &[bool]) -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        // Fails harmlessly when the class is already registered by a previous opening.
        RegisterClassExW(&class);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            w!("Notch settings"),
            STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let mut boxes = Vec::with_capacity(REGISTRY.len());
        for (index, descriptor) in REGISTRY.iter().enumerate() {
            let checkbox = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("BUTTON"),
                &HSTRING::from(descriptor.name),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                0,
                0,
                0,
                0,
                Some(hwnd),
                Some(HMENU((CHECKBOX_ID_BASE + index) as *mut _)),
                Some(instance.into()),
                None,
            );
            match checkbox {
                Ok(checkbox) => {
                    set_check(checkbox, states.get(index).copied().unwrap_or(false));
                    boxes.push(checkbox);
                }
                Err(error) => {
                    let _ = DestroyWindow(hwnd);
                    return Err(error);
                }
            }
        }

        PANEL.with(|panel| *panel.borrow_mut() = Some(Panel { hwnd, font: HFONT::default(), boxes }));
        layout(hwnd, GetDpiForWindow(hwnd));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn set_check(checkbox: HWND, checked: bool) {
    let state = if checked { BST_CHECKED } else { BST_UNCHECKED };
    unsafe {
        SendMessageW(checkbox, BM_SETCHECK, Some(WPARAM(state.0 as usize)), None);
    }
}

/// Sizes the window and its checkboxes for `dpi`, with the system message font.
fn layout(hwnd: HWND, dpi: u32) {
    let px = |dip: i32| dip * dpi as i32 / 96;
    unsafe {
        let mut metrics = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        let font = match SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS.0,
            metrics.cbSize,
            Some((&mut metrics as *mut NONCLIENTMETRICSW).cast()),
            0,
            dpi,
        ) {
            Ok(()) => CreateFontIndirectW(&metrics.lfMessageFont),
            Err(_) => HFONT::default(),
        };

        // Swap the font, then work on copies: the calls below send messages.
        let Some((old_font, boxes)) = PANEL.with(|panel| {
            panel.borrow_mut().as_mut().map(|p| (std::mem::replace(&mut p.font, font), p.boxes.clone()))
        }) else {
            return;
        };

        for (index, checkbox) in boxes.iter().enumerate() {
            let _ = SetWindowPos(
                *checkbox,
                None,
                px(MARGIN),
                px(MARGIN + index as i32 * ROW),
                px(WIDTH - 2 * MARGIN),
                px(ROW - 4),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            SendMessageW(*checkbox, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        }
        if !old_font.is_invalid() {
            let _ = DeleteObject(old_font.into());
        }

        let height = 2 * MARGIN + boxes.len() as i32 * ROW - 4;
        let mut rect = RECT { left: 0, top: 0, right: px(WIDTH), bottom: px(height) };
        let _ = AdjustWindowRectExForDpi(&mut rect, STYLE, false, WINDOW_EX_STYLE::default(), dpi);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if id == IDCANCEL.0 as usize {
                // Esc, through IsDialogMessageW.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            } else if code == BN_CLICKED && id >= CHECKBOX_ID_BASE {
                let checkbox = HWND(lparam.0 as *mut _);
                let checked = unsafe { SendMessageW(checkbox, BM_GETCHECK, None, None) }.0 == BST_CHECKED.0 as isize;
                let actual = crate::island::set_component(id - CHECKBOX_ID_BASE, checked);
                if actual != checked {
                    set_check(checkbox, actual);
                }
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let suggested = unsafe { &*(lparam.0 as *const RECT) };
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    suggested.left,
                    suggested.top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            layout(hwnd, ((wparam.0 >> 16) & 0xFFFF) as u32);
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            if let Some(panel) = PANEL.with(|panel| panel.borrow_mut().take()) {
                if !panel.font.is_invalid() {
                    unsafe {
                        let _ = DeleteObject(panel.font.into());
                    }
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
