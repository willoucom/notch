//! Settings panel (spec CMP): one checkbox per component, with one indented
//! checkbox per option below it, enabled only while the component is checked
//! (spec OTK). Below them, after an empty row, the "Start at sign-in" checkbox
//! (spec AST). Created on demand, destroyed on close; nothing of it remains once closed.

use std::cell::RefCell;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::components::REGISTRY;

const CLASS_NAME: PCWSTR = w!("NotchSettings");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0);
/// Below `CHECKBOX_ID_BASE`, so the component and option ranges never match it.
const AUTOSTART_ID: usize = 900;
const CHECKBOX_ID_BASE: usize = 1000;
/// Option checkbox ids: `OPTION_ID_BASE + component * OPTION_STRIDE + option`.
const OPTION_ID_BASE: usize = 2000;
const OPTION_STRIDE: usize = 16;

/// Layout in DIPs.
const MARGIN: i32 = 16;
const ROW: i32 = 28;
const WIDTH: i32 = 280;
const INDENT: i32 = 20;

struct Panel {
    hwnd: HWND,
    font: HFONT,
    /// Every checkbox in display order, with its indentation.
    boxes: Vec<(HWND, bool)>,
    /// Option checkboxes of each component.
    option_boxes: Vec<Vec<HWND>>,
    /// "Start at sign-in" (spec AST), one empty row below the last box.
    autostart: HWND,
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

fn panel_hwnd() -> Option<HWND> {
    PANEL.with(|panel| panel.borrow().as_ref().map(|p| p.hwnd))
}

/// Opens the panel, or brings the existing one to the front.
/// `states` holds the enabled state of each `REGISTRY` entry, `options` the
/// option states of each entry.
pub fn open(states: &[bool], options: &[Vec<bool>]) {
    if let Some(hwnd) = panel_hwnd() {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }
    let _ = create(states, options);
}

/// Keyboard navigation (Tab, Space, Esc) for the panel. Returns true when
/// the message was handled and must not be dispatched.
pub fn handle_dialog_message(msg: &MSG) -> bool {
    match panel_hwnd() {
        Some(hwnd) => unsafe { IsDialogMessageW(hwnd, msg).as_bool() },
        None => false,
    }
}

fn create(states: &[bool], options: &[Vec<bool>]) -> Result<()> {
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

        let mut boxes = Vec::new();
        let mut option_boxes = Vec::with_capacity(REGISTRY.len());
        for (index, descriptor) in REGISTRY.iter().enumerate() {
            let enabled = states.get(index).copied().unwrap_or(false);
            let checkbox = match add_checkbox(hwnd, instance.into(), descriptor.name, CHECKBOX_ID_BASE + index, enabled) {
                Ok(checkbox) => checkbox,
                Err(error) => {
                    let _ = DestroyWindow(hwnd);
                    return Err(error);
                }
            };
            boxes.push((checkbox, false));
            let mut own = Vec::with_capacity(descriptor.options.len());
            for (option_index, option) in descriptor.options.iter().enumerate() {
                let checked = options.get(index).and_then(|o| o.get(option_index)).copied().unwrap_or(option.default);
                let id = OPTION_ID_BASE + index * OPTION_STRIDE + option_index;
                let option_box = match add_checkbox(hwnd, instance.into(), option.name, id, checked) {
                    Ok(option_box) => option_box,
                    Err(error) => {
                        let _ = DestroyWindow(hwnd);
                        return Err(error);
                    }
                };
                let _ = EnableWindow(option_box, enabled);
                boxes.push((option_box, true));
                own.push(option_box);
            }
            option_boxes.push(own);
        }

        // Read on every opening: the installer or Windows Settings may have changed it (AST AC5, AC6).
        let autostart =
            match add_checkbox(hwnd, instance.into(), "Start at sign-in", AUTOSTART_ID, crate::autostart::is_enabled()) {
                Ok(autostart) => autostart,
                Err(error) => {
                    let _ = DestroyWindow(hwnd);
                    return Err(error);
                }
            };

        PANEL.with(|panel| {
            *panel.borrow_mut() = Some(Panel { hwnd, font: HFONT::default(), boxes, option_boxes, autostart })
        });
        layout(hwnd, GetDpiForWindow(hwnd));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn add_checkbox(parent: HWND, instance: HINSTANCE, label: &str, id: usize, checked: bool) -> Result<HWND> {
    let checkbox = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            &HSTRING::from(label),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            0,
            0,
            0,
            0,
            Some(parent),
            Some(HMENU(id as *mut _)),
            Some(instance),
            None,
        )?
    };
    set_check(checkbox, checked);
    Ok(checkbox)
}

fn is_checked(checkbox: HWND) -> bool {
    unsafe { SendMessageW(checkbox, BM_GETCHECK, None, None) }.0 == BST_CHECKED.0 as isize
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
            panel.borrow_mut().as_mut().map(|p| {
                let mut boxes = p.boxes.clone();
                // The empty row, then "Start at sign-in".
                boxes.push((HWND::default(), false));
                boxes.push((p.autostart, false));
                (std::mem::replace(&mut p.font, font), boxes)
            })
        }) else {
            return;
        };

        for (index, (checkbox, indented)) in boxes.iter().enumerate() {
            if checkbox.is_invalid() {
                continue;
            }
            let indent = if *indented { INDENT } else { 0 };
            let _ = SetWindowPos(
                *checkbox,
                None,
                px(MARGIN + indent),
                px(MARGIN + index as i32 * ROW),
                px(WIDTH - 2 * MARGIN - indent),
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
            } else if code == BN_CLICKED && id == AUTOSTART_ID {
                let checkbox = HWND(lparam.0 as *mut _);
                let checked = is_checked(checkbox);
                // On failure, show the real state again.
                if crate::autostart::set_enabled(checked).is_err() {
                    set_check(checkbox, crate::autostart::is_enabled());
                }
            } else if code == BN_CLICKED && id >= OPTION_ID_BASE {
                let checkbox = HWND(lparam.0 as *mut _);
                let checked = is_checked(checkbox);
                let (index, option) = ((id - OPTION_ID_BASE) / OPTION_STRIDE, (id - OPTION_ID_BASE) % OPTION_STRIDE);
                let actual = crate::island::set_option(index, option, checked);
                if actual != checked {
                    set_check(checkbox, actual);
                }
            } else if code == BN_CLICKED && id >= CHECKBOX_ID_BASE {
                let checkbox = HWND(lparam.0 as *mut _);
                let checked = is_checked(checkbox);
                let index = id - CHECKBOX_ID_BASE;
                let actual = crate::island::set_component(index, checked);
                if actual != checked {
                    set_check(checkbox, actual);
                }
                let options = PANEL.with(|panel| {
                    panel.borrow().as_ref().and_then(|p| p.option_boxes.get(index).cloned()).unwrap_or_default()
                });
                for option_box in options {
                    unsafe {
                        let _ = EnableWindow(option_box, actual);
                    }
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
