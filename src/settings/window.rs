//! Settings panel (spec CMP): one checkbox per component, with one indented
//! checkbox per option below it, enabled only while the component is checked
//! (spec OTK). A component that signs in to several accounts lists them below,
//! each with a "Remove" button, then an "Add account" button, while it is
//! checked (CMP AC17 to AC19). Below them, after an empty row, the "Start at
//! sign-in" checkbox (spec SKL), then, in a copy installed by the installer,
//! the "Check for updates" checkbox (spec UPD). Created on demand, destroyed
//! on close; nothing of it remains once closed.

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
/// Below `CHECKBOX_ID_BASE`, so the component and option ranges never match them.
const AUTOSTART_ID: usize = 900;
/// "Add account" and "Remove" buttons: the button itself tells which one.
const ADD_ID: usize = 901;
const REMOVE_ID: usize = 902;
const UPDATES_ID: usize = 903;
const CHECKBOX_ID_BASE: usize = 1000;
/// Option checkbox ids: `OPTION_ID_BASE + component * OPTION_STRIDE + option`.
const OPTION_ID_BASE: usize = 2000;
const OPTION_STRIDE: usize = 16;
/// Static control styles, in `Win32_System_SystemServices`, a feature Notch
/// does not otherwise need.
const SS_CENTERIMAGE: u32 = 0x200;
const SS_NOPREFIX: u32 = 0x80;
const SS_ENDELLIPSIS: u32 = 0x4000;

/// Layout in DIPs.
const MARGIN: i32 = 16;
const ROW: i32 = 28;
const WIDTH: i32 = 280;
const INDENT: i32 = 20;
const GAP: i32 = 8;
const REMOVE_WIDTH: i32 = 72;
const ADD_WIDTH: i32 = 110;

struct AccountRow {
    address: String,
    label: HWND,
    remove: HWND,
}

/// The account controls of one component.
#[derive(Default)]
struct Accounts {
    rows: Vec<AccountRow>,
    add: Option<HWND>,
}

impl Accounts {
    fn windows(&self) -> impl Iterator<Item = HWND> + '_ {
        self.rows.iter().flat_map(|row| [row.label, row.remove]).chain(self.add)
    }
}

/// One line of the panel, top to bottom.
enum Line {
    /// A checkbox, indented for an option.
    Box(HWND, bool),
    /// An account's address and its "Remove" button.
    Account(HWND, HWND),
    Add(HWND),
    Empty,
}

struct Panel {
    hwnd: HWND,
    font: HFONT,
    /// Component checkboxes.
    checkboxes: Vec<HWND>,
    /// Option checkboxes of each component.
    option_boxes: Vec<Vec<HWND>>,
    /// Account controls of each component.
    accounts: Vec<Accounts>,
    /// "Start at sign-in" (spec SKL), one empty row below the last line.
    autostart: HWND,
    /// "Check for updates" (spec UPD), only in an installed copy (CMP AC21).
    updates: Option<HWND>,
}

impl Panel {
    fn lines(&self) -> Vec<Line> {
        let mut lines = Vec::new();
        for (index, checkbox) in self.checkboxes.iter().enumerate() {
            lines.push(Line::Box(*checkbox, false));
            lines.extend(self.option_boxes[index].iter().map(|option| Line::Box(*option, true)));
            let accounts = &self.accounts[index];
            lines.extend(accounts.rows.iter().map(|row| Line::Account(row.label, row.remove)));
            lines.extend(accounts.add.map(Line::Add));
        }
        lines.push(Line::Empty);
        lines.push(Line::Box(self.autostart, false));
        lines.extend(self.updates.map(|updates| Line::Box(updates, false)));
        lines
    }
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

fn panel_hwnd() -> Option<HWND> {
    PANEL.with(|panel| panel.borrow().as_ref().map(|p| p.hwnd))
}

/// Opens the panel, or brings the existing one to the front.
/// `states` holds the enabled state of each `REGISTRY` entry, `options` the
/// option states of each entry, `accounts` the accounts of each entry,
/// `updates` the state of "Check for updates" (`None`: not shown).
pub fn open(states: &[bool], options: &[Vec<bool>], accounts: &[Vec<String>], updates: Option<bool>) {
    if let Some(hwnd) = panel_hwnd() {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }
    let _ = create(states, options, accounts, updates);
}

/// The account lists changed: shows those of the checked components that
/// differ. Nothing to do when the panel is closed.
pub fn set_accounts(accounts: &[Vec<String>]) {
    let Some(hwnd) = panel_hwnd() else { return };
    let changed: Vec<usize> = PANEL.with(|panel| {
        let panel = panel.borrow();
        let Some(panel) = panel.as_ref() else { return Vec::new() };
        (0..REGISTRY.len())
            .filter(|index| REGISTRY[*index].accounts && is_checked(panel.checkboxes[*index]))
            .filter(|index| {
                let shown = panel.accounts[*index].rows.iter().map(|row| &row.address);
                !shown.eq(accounts.get(*index).into_iter().flatten())
            })
            .collect()
    });
    for index in &changed {
        replace_accounts(hwnd, *index, Some(accounts.get(*index).map(Vec::as_slice).unwrap_or_default()));
    }
    if !changed.is_empty() {
        layout(hwnd, unsafe { GetDpiForWindow(hwnd) });
    }
}

/// Keyboard navigation (Tab, Space, Esc) for the panel. Returns true when
/// the message was handled and must not be dispatched.
pub fn handle_dialog_message(msg: &MSG) -> bool {
    match panel_hwnd() {
        Some(hwnd) => unsafe { IsDialogMessageW(hwnd, msg).as_bool() },
        None => false,
    }
}

fn create(states: &[bool], options: &[Vec<bool>], accounts: &[Vec<String>], updates: Option<bool>) -> Result<()> {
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
        if let Err(error) = add_controls(hwnd, states, options, accounts, updates) {
            let _ = DestroyWindow(hwnd);
            return Err(error);
        }
        layout(hwnd, GetDpiForWindow(hwnd));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn add_controls(
    hwnd: HWND,
    states: &[bool],
    options: &[Vec<bool>],
    accounts: &[Vec<String>],
    updates: Option<bool>,
) -> Result<()> {
    let mut checkboxes = Vec::with_capacity(REGISTRY.len());
    let mut option_boxes = Vec::with_capacity(REGISTRY.len());
    let mut account_controls = Vec::with_capacity(REGISTRY.len());
    for (index, descriptor) in REGISTRY.iter().enumerate() {
        let enabled = states.get(index).copied().unwrap_or(false);
        checkboxes.push(add_checkbox(hwnd, descriptor.name, CHECKBOX_ID_BASE + index, enabled)?);
        let mut own = Vec::with_capacity(descriptor.options.len());
        for (option_index, option) in descriptor.options.iter().enumerate() {
            let checked = options.get(index).and_then(|o| o.get(option_index)).copied().unwrap_or(option.default);
            let option_box = add_checkbox(hwnd, option.name, OPTION_ID_BASE + index * OPTION_STRIDE + option_index, checked)?;
            unsafe {
                let _ = EnableWindow(option_box, enabled);
            }
            own.push(option_box);
        }
        option_boxes.push(own);
        account_controls.push(if descriptor.accounts && enabled {
            add_accounts(hwnd, accounts.get(index).map(Vec::as_slice).unwrap_or_default())?
        } else {
            Accounts::default()
        });
    }
    // Read on every opening: the installer or Windows Settings may have changed it (CMP AC14, AC15).
    let autostart = add_checkbox(hwnd, "Start at sign-in", AUTOSTART_ID, crate::autostart::is_enabled())?;
    let updates = updates.map(|checked| add_checkbox(hwnd, "Check for updates", UPDATES_ID, checked)).transpose()?;
    PANEL.with(|panel| {
        *panel.borrow_mut() = Some(Panel {
            hwnd,
            font: HFONT::default(),
            checkboxes,
            option_boxes,
            accounts: account_controls,
            autostart,
            updates,
        })
    });
    Ok(())
}

/// One row per address, then "Add account".
fn add_accounts(parent: HWND, addresses: &[String]) -> Result<Accounts> {
    let mut accounts = Accounts::default();
    for address in addresses {
        let label = add_control(
            parent,
            w!("STATIC"),
            address,
            0,
            WINDOW_STYLE(SS_CENTERIMAGE | SS_NOPREFIX | SS_ENDELLIPSIS),
        )?;
        let remove = add_control(parent, w!("BUTTON"), "Remove", REMOVE_ID, WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32))?;
        accounts.rows.push(AccountRow { address: address.clone(), label, remove });
    }
    accounts.add =
        Some(add_control(parent, w!("BUTTON"), "Add account", ADD_ID, WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32))?);
    Ok(accounts)
}

/// Replaces the account controls of component `index`: `None` removes them
/// (the component is unchecked). The caller lays the panel out again.
fn replace_accounts(hwnd: HWND, index: usize, addresses: Option<&[String]>) {
    let new = match addresses {
        Some(addresses) => add_accounts(hwnd, addresses).unwrap_or_default(),
        None => Accounts::default(),
    };
    let old = PANEL.with(|panel| {
        panel.borrow_mut().as_mut().and_then(|p| p.accounts.get_mut(index).map(|slot| std::mem::replace(slot, new)))
    });
    // Destroyed outside the borrow: DestroyWindow sends messages.
    for window in old.iter().flat_map(Accounts::windows) {
        unsafe {
            let _ = DestroyWindow(window);
        }
    }
}

fn add_checkbox(parent: HWND, label: &str, id: usize, checked: bool) -> Result<HWND> {
    let checkbox = add_control(parent, w!("BUTTON"), label, id, WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
    set_check(checkbox, checked);
    Ok(checkbox)
}

fn add_control(parent: HWND, class: PCWSTR, text: &str, id: usize, style: WINDOW_STYLE) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let control = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            &HSTRING::from(text),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            Some(parent),
            Some(HMENU(id as *mut _)),
            Some(instance.into()),
            None,
        )?;
        // Its font comes with the next `layout`.
        Ok(control)
    }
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

/// Sizes the window and its controls for `dpi`, with the system message font.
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

        // Swap the font, then work on a copy of the lines: the calls below send messages.
        let Some((old_font, lines)) = PANEL
            .with(|panel| panel.borrow_mut().as_mut().map(|p| (std::mem::replace(&mut p.font, font), p.lines())))
        else {
            return;
        };

        let place = |control: HWND, top: i32, left: i32, width: i32| {
            let _ = SetWindowPos(control, None, px(left), top, px(width), px(ROW - 4), SWP_NOZORDER | SWP_NOACTIVATE);
            SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        };
        for (index, line) in lines.iter().enumerate() {
            let top = px(MARGIN + index as i32 * ROW);
            match *line {
                Line::Box(checkbox, indented) => {
                    let indent = if indented { INDENT } else { 0 };
                    place(checkbox, top, MARGIN + indent, WIDTH - 2 * MARGIN - indent);
                }
                Line::Account(label, remove) => {
                    place(label, top, MARGIN + INDENT, WIDTH - 2 * MARGIN - INDENT - GAP - REMOVE_WIDTH);
                    place(remove, top, WIDTH - MARGIN - REMOVE_WIDTH, REMOVE_WIDTH);
                }
                Line::Add(button) => place(button, top, MARGIN + INDENT, ADD_WIDTH),
                Line::Empty => {}
            }
        }
        if !old_font.is_invalid() {
            let _ = DeleteObject(old_font.into());
        }

        let height = 2 * MARGIN + lines.len() as i32 * ROW - 4;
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

/// The component of an "Add account" button, or the component and address of
/// a "Remove" button.
fn account_button(button: HWND) -> Option<(usize, Option<String>)> {
    PANEL.with(|panel| {
        let panel = panel.borrow();
        panel.as_ref()?.accounts.iter().enumerate().find_map(|(index, accounts)| {
            if accounts.add == Some(button) {
                return Some((index, None));
            }
            let row = accounts.rows.iter().find(|row| row.remove == button)?;
            Some((index, Some(row.address.clone())))
        })
    })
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
            } else if code == BN_CLICKED && id == UPDATES_ID {
                crate::island::set_check_updates(is_checked(HWND(lparam.0 as *mut _)));
            } else if code == BN_CLICKED && (id == ADD_ID || id == REMOVE_ID) {
                match account_button(HWND(lparam.0 as *mut _)) {
                    Some((index, None)) => crate::island::add_account(index),
                    Some((index, Some(address))) => crate::island::remove_account(index, &address),
                    None => {}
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
                // Its accounts come from the component once it has read them (`set_accounts`).
                if REGISTRY.get(index).is_some_and(|descriptor| descriptor.accounts) {
                    replace_accounts(hwnd, index, actual.then_some(&[]));
                    layout(hwnd, unsafe { GetDpiForWindow(hwnd) });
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
            if let Some(panel) = PANEL.with(|panel| panel.borrow_mut().take())
                && !panel.font.is_invalid()
            {
                unsafe {
                    let _ = DeleteObject(panel.font.into());
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
