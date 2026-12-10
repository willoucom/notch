//! Settings panel (spec CMP): one checkbox per component, with one indented
//! checkbox per option below it, enabled only while the component is checked
//! (spec OTK). A component that signs in to several accounts lists them below,
//! each with a "Remove" button, then an "Add account" button, while it is
//! checked (CMP AC17 to AC19); a component may open an "Add account" prompt in
//! place of that button (spec GLB). Then, while it is checked, its text options
//! and its item list (spec GLB "Settings"). Below them, after an empty row, the
//! "Start at sign-in" checkbox (spec SKL), then, in a copy installed by the
//! installer, the "Check for updates" checkbox (spec UPD). Created on demand,
//! destroyed on close; nothing of it remains once closed.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, Result, w};

use crate::components::{AccountRequest, REGISTRY};
use crate::gitlab;

const CLASS_NAME: PCWSTR = w!("NotchSettings");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0);
/// Below `CHECKBOX_ID_BASE`, so the component and option ranges never match them.
const AUTOSTART_ID: usize = 900;
/// "Add account" and "Remove" buttons: the button itself tells which one.
const ADD_ID: usize = 901;
const REMOVE_ID: usize = 902;
const UPDATES_ID: usize = 903;
/// The controls of the "Add account" prompt (spec GLB).
const NEXT_ID: usize = 904;
const WAY_ID: usize = 905;
const SIGN_IN_ID: usize = 906;
const TOKEN_PAGE_ID: usize = 907;
const TOKEN_ADD_ID: usize = 908;
/// GitHub's device sign-in and editable lists (spec GHB "Accounts", "Settings").
const COPY_ID: usize = 909;
const ENTRY_ADD_ID: usize = 910;
const ENTRY_REMOVE_ID: usize = 911;
const CHECKBOX_ID_BASE: usize = 1000;
/// Option checkbox ids: `OPTION_ID_BASE + component * OPTION_STRIDE + option`.
const OPTION_ID_BASE: usize = 2000;
const OPTION_STRIDE: usize = 16;
/// Text option edit ids: `TEXT_ID_BASE + component * OPTION_STRIDE + text`.
const TEXT_ID_BASE: usize = 3000;
/// Item list ids: `LIST_ID_BASE + component`.
const LIST_ID_BASE: usize = 4000;
/// Static control styles, in `Win32_System_SystemServices`, a feature Notch
/// does not otherwise need.
const SS_CENTERIMAGE: u32 = 0x200;
const SS_NOPREFIX: u32 = 0x80;
const SS_ENDELLIPSIS: u32 = 0x4000;
/// Edit control styles, typed as plain numbers for the same reason.
const ES_MULTILINE: u32 = 0x4;
const ES_PASSWORD: u32 = 0x20;
const ES_AUTOHSCROLL: u32 = 0x80;
const ES_READONLY: u32 = 0x800;
const EN_KILLFOCUS: u32 = 0x200;

/// Layout in DIPs.
const MARGIN: i32 = 16;
const ROW: i32 = 28;
const WIDTH: i32 = 300;
const INDENT: i32 = 20;
const GAP: i32 = 8;
const BUTTON_WIDTH: i32 = 72;
const ADD_WIDTH: i32 = 110;
/// Rows of the application's description and of the item list.
const DESCRIPTION_ROWS: i32 = 4;
const LIST_ROWS: i32 = 8;

/// What the panel shows when it opens, one entry per `REGISTRY` entry.
pub struct Opening {
    pub states: Vec<bool>,
    pub options: Vec<Vec<bool>>,
    pub accounts: Vec<Vec<String>>,
    pub texts: Vec<Vec<String>>,
    /// The items of each item list, checked when shown.
    pub items: Vec<Vec<(String, bool)>>,
    /// The code of a device sign-in waiting (spec GHB).
    pub codes: Vec<Option<String>>,
    /// The entries of each editable list: kept value and label.
    pub entries: Vec<Vec<(String, String)>>,
    /// The state of "Check for updates" (`None`: not shown).
    pub updates: Option<bool>,
}

struct AccountRow {
    address: String,
    label: HWND,
    remove: HWND,
}

struct ItemList {
    label: HWND,
    list: HWND,
    items: Vec<(String, bool)>,
}

/// A device sign-in waiting: the code to type on the service's page, and "Copy".
struct Device {
    label: HWND,
    copy: HWND,
    code: String,
}

/// A line of text that is laid out only when it is not empty.
struct Note {
    label: HWND,
    text: String,
}

struct EntryRow {
    value: String,
    label: HWND,
    remove: HWND,
}

/// An editable list (spec GHB "Watched repositories"): a field and "Add",
/// then one row per entry with "Remove".
struct EntryList {
    label: HWND,
    edit: HWND,
    add: HWND,
    rows: Vec<EntryRow>,
    status: Note,
}

/// The controls of one component shown only while it is checked.
#[derive(Default)]
struct Group {
    rows: Vec<AccountRow>,
    add: Option<HWND>,
    device: Option<Device>,
    /// Why the last "Add account" without a prompt failed, or what to do next.
    note: Option<Note>,
    /// Each text option: its label and its edit control.
    texts: Vec<(HWND, HWND)>,
    items: Option<ItemList>,
    entries: Option<EntryList>,
}

impl Group {
    fn account_windows(&self) -> impl Iterator<Item = HWND> + '_ {
        self.rows.iter().flat_map(|row| [row.label, row.remove]).chain(self.add)
    }

    fn extra_windows(&self) -> impl Iterator<Item = HWND> + '_ {
        let device = self.device.iter().flat_map(|device| [device.label, device.copy]);
        let note = self.note.iter().map(|note| note.label);
        let entries = self.entries.iter().flat_map(|list| {
            [list.label, list.edit, list.add, list.status.label].into_iter().chain(list.rows.iter().flat_map(|row| [row.label, row.remove]))
        });
        self.texts
            .iter()
            .flat_map(|(label, edit)| [*label, *edit])
            .chain(self.items.iter().flat_map(|i| [i.label, i.list]))
            .chain(device)
            .chain(note)
            .chain(entries)
    }
}

/// GitLab's "Add account" prompt (spec GLB "Accounts and access", design "Settings").
struct Prompt {
    index: usize,
    address: HWND,
    next: HWND,
    application: HWND,
    token: HWND,
    description: HWND,
    id: HWND,
    sign_in: HWND,
    token_page: HWND,
    hint: HWND,
    secret: HWND,
    add: HWND,
    status: HWND,
    /// The self-managed instance confirmed with "Next".
    base: Option<String>,
    /// "Personal access token" chosen rather than "Application ID".
    with_token: bool,
    status_text: String,
}

impl Prompt {
    fn windows(&self) -> [HWND; 12] {
        [
            self.address,
            self.next,
            self.application,
            self.token,
            self.description,
            self.id,
            self.sign_in,
            self.token_page,
            self.hint,
            self.secret,
            self.add,
            self.status,
        ]
    }

    fn lines(&self) -> Vec<Line> {
        let mut lines = vec![Line::Pair(self.address, self.next)];
        if self.base.is_some() {
            lines.extend([Line::Wide(self.application, 1), Line::Wide(self.token, 1)]);
            if self.with_token {
                lines.extend([Line::Add(self.token_page), Line::Wide(self.hint, 1), Line::Pair(self.secret, self.add)]);
            } else {
                lines.extend([Line::Wide(self.description, DESCRIPTION_ROWS), Line::Pair(self.id, self.sign_in)]);
            }
        }
        if !self.status_text.is_empty() {
            lines.push(Line::Wide(self.status, 2));
        }
        lines
    }
}

/// One line of the panel, top to bottom.
#[derive(Clone, Copy)]
enum Line {
    /// A checkbox, indented for an option.
    Box(HWND, bool),
    /// An indented control, then a button on the right.
    Pair(HWND, HWND),
    /// An indented button.
    Add(HWND),
    /// An indented control across the panel, this many rows high.
    Wide(HWND, i32),
    Empty,
}

struct Panel {
    hwnd: HWND,
    font: HFONT,
    /// Component checkboxes.
    checkboxes: Vec<HWND>,
    /// Option checkboxes of each component.
    option_boxes: Vec<Vec<HWND>>,
    groups: Vec<Group>,
    /// The last known value of each text option.
    texts: Vec<Vec<String>>,
    prompt: Option<Prompt>,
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
            let group = &self.groups[index];
            lines.extend(group.rows.iter().map(|row| Line::Pair(row.label, row.remove)));
            match &self.prompt {
                Some(prompt) if prompt.index == index => lines.extend(prompt.lines()),
                _ => lines.extend(group.add.map(Line::Add)),
            }
            lines.extend(group.device.iter().map(|device| Line::Pair(device.label, device.copy)));
            lines.extend(group.note.iter().filter(|note| !note.text.is_empty()).map(|note| Line::Wide(note.label, 2)));
            for (label, edit) in &group.texts {
                lines.extend([Line::Wide(*label, 1), Line::Wide(*edit, 1)]);
            }
            if let Some(items) = &group.items {
                lines.extend([Line::Wide(items.label, 1), Line::Wide(items.list, LIST_ROWS)]);
            }
            if let Some(list) = &group.entries {
                lines.extend([Line::Wide(list.label, 1), Line::Pair(list.edit, list.add)]);
                if !list.status.text.is_empty() {
                    lines.push(Line::Wide(list.status.label, 2));
                }
                lines.extend(list.rows.iter().map(|row| Line::Pair(row.label, row.remove)));
            }
        }
        lines.push(Line::Empty);
        lines.push(Line::Box(self.autostart, false));
        lines.extend(self.updates.map(|updates| Line::Box(updates, false)));
        lines
    }

    /// The windows that exist but are not laid out: hidden.
    fn hidden(&self, lines: &[Line]) -> Vec<HWND> {
        let shown = |hwnd: &HWND| {
            lines.iter().any(|line| match *line {
                Line::Box(a, _) | Line::Add(a) | Line::Wide(a, _) => a == *hwnd,
                Line::Pair(a, b) => a == *hwnd || b == *hwnd,
                Line::Empty => false,
            })
        };
        let mut hidden: Vec<HWND> = Vec::new();
        // Empty notes exist but are not laid out.
        for group in &self.groups {
            let notes = group.note.iter().chain(group.entries.iter().map(|list| &list.status));
            hidden.extend(notes.filter(|note| note.text.is_empty()).map(|note| note.label));
        }
        if let Some(prompt) = &self.prompt {
            hidden.extend(prompt.windows().into_iter().filter(|hwnd| !hwnd.is_invalid() && !shown(hwnd)));
            hidden.extend(self.groups.get(prompt.index).and_then(|group| group.add));
        }
        hidden
    }
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
    /// The item lists are being filled: their checkbox changes are not the user's.
    static FILLING: Cell<bool> = const { Cell::new(false) };
}

fn panel_hwnd() -> Option<HWND> {
    PANEL.with(|panel| panel.borrow().as_ref().map(|p| p.hwnd))
}

fn relayout(hwnd: HWND) {
    layout(hwnd, unsafe { GetDpiForWindow(hwnd) });
}

/// Opens the panel, or brings the existing one to the front.
pub fn open(opening: &Opening) {
    if let Some(hwnd) = panel_hwnd() {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }
    let _ = create(opening);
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
                let shown = panel.groups[*index].rows.iter().map(|row| &row.address);
                !shown.eq(accounts.get(*index).into_iter().flatten())
            })
            .collect()
    });
    for index in &changed {
        replace_accounts(hwnd, *index, Some(accounts.get(*index).map(Vec::as_slice).unwrap_or_default()));
    }
    if !changed.is_empty() {
        relayout(hwnd);
    }
}

/// The item lists changed: refills those shown that differ (spec GLB "Settings").
pub fn set_items(items: &[Vec<(String, bool)>]) {
    let changed: Vec<(HWND, Vec<(String, bool)>)> = PANEL.with(|panel| {
        let mut panel = panel.borrow_mut();
        let Some(panel) = panel.as_mut() else { return Vec::new() };
        let mut changed = Vec::new();
        for (group, new) in panel.groups.iter_mut().zip(items) {
            if let Some(list) = group.items.as_mut()
                && list.items != *new
            {
                list.items = new.clone();
                changed.push((list.list, new.clone()));
            }
        }
        changed
    });
    for (list, items) in changed {
        fill(list, &items);
    }
}

/// The result of "Add account" in a prompt: a success closes it (CMP AC18), a
/// failure says why (spec GLB AC3 to AC5, AC34).
pub fn set_add_result(index: usize, result: std::result::Result<(), String>) {
    let Some(hwnd) = panel_hwnd() else { return };
    let (closed, status) = PANEL.with(|panel| {
        let mut panel = panel.borrow_mut();
        let Some(panel) = panel.as_mut() else { return (None, None) };
        if panel.prompt.as_ref().is_none_or(|prompt| prompt.index != index) {
            // A sign-in without a prompt (spec GHB): its note says why it failed.
            let Some(note) = panel.groups.get_mut(index).and_then(|group| group.note.as_mut()) else { return (None, None) };
            note.text = result.err().unwrap_or_default();
            return (None, Some((note.label, note.text.clone())));
        }
        let slot = &mut panel.prompt;
        match result {
            Ok(()) => (slot.take(), None),
            Err(text) => {
                let prompt = slot.as_mut().expect("checked above");
                prompt.status_text = text.clone();
                (None, Some((prompt.status, text)))
            }
        }
    });
    if let Some(prompt) = closed {
        destroy(prompt.windows().into_iter());
    }
    if let Some((control, text)) = status {
        set_text(control, &text);
    }
    relayout(hwnd);
}

/// Opens the "Add account" prompt of component `index`, filled with `address`;
/// `token`: "Personal access token" chosen (a token that expired, spec GLB AC35).
pub fn open_add_account(index: usize, address: &str, token: bool) {
    let Some(hwnd) = panel_hwnd() else { return };
    let checked = PANEL.with(|panel| panel.borrow().as_ref().and_then(|p| p.checkboxes.get(index).copied()).is_some_and(is_checked));
    if !checked {
        return;
    }
    let old = PANEL.with(|panel| panel.borrow_mut().as_mut().and_then(|p| p.prompt.take()));
    if let Some(old) = old {
        destroy(old.windows().into_iter());
    }
    let Ok(mut prompt) = add_prompt(hwnd, index, address) else { return };
    if token && let Some(base) = gitlab::normalize_address(address) {
        prompt.base = Some(base);
        prompt.with_token = true;
        set_way(&prompt, true);
    }
    let focus = if prompt.with_token { prompt.secret } else { prompt.address };
    PANEL.with(|panel| {
        if let Some(panel) = panel.borrow_mut().as_mut() {
            panel.prompt = Some(prompt);
        }
    });
    relayout(hwnd);
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(focus));
    }
}

/// Keyboard navigation (Tab, Space, Enter, Esc) for the panel. Returns true
/// when the message was handled and must not be dispatched.
pub fn handle_dialog_message(msg: &MSG) -> bool {
    match panel_hwnd() {
        Some(hwnd) => unsafe { IsDialogMessageW(hwnd, msg).as_bool() },
        None => false,
    }
}

fn create(opening: &Opening) -> Result<()> {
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
        if let Err(error) = add_controls(hwnd, opening) {
            let _ = DestroyWindow(hwnd);
            return Err(error);
        }
        relayout(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn add_controls(hwnd: HWND, opening: &Opening) -> Result<()> {
    let mut checkboxes = Vec::with_capacity(REGISTRY.len());
    let mut option_boxes = Vec::with_capacity(REGISTRY.len());
    let mut groups = Vec::with_capacity(REGISTRY.len());
    let mut lists = Vec::new();
    for (index, descriptor) in REGISTRY.iter().enumerate() {
        let enabled = opening.states.get(index).copied().unwrap_or(false);
        checkboxes.push(add_checkbox(hwnd, descriptor.name, CHECKBOX_ID_BASE + index, enabled)?);
        let mut own = Vec::with_capacity(descriptor.options.len());
        for (option_index, option) in descriptor.options.iter().enumerate() {
            let checked = opening.options.get(index).and_then(|o| o.get(option_index)).copied().unwrap_or(option.default);
            let option_box = add_checkbox(hwnd, option.name, OPTION_ID_BASE + index * OPTION_STRIDE + option_index, checked)?;
            unsafe {
                let _ = EnableWindow(option_box, enabled);
            }
            own.push(option_box);
        }
        option_boxes.push(own);
        let mut group = Group::default();
        if enabled {
            if descriptor.accounts {
                add_accounts(hwnd, &mut group, opening.accounts.get(index).map(Vec::as_slice).unwrap_or_default())?;
            }
            let texts = opening.texts.get(index).map(Vec::as_slice).unwrap_or_default();
            add_extras(hwnd, index, &mut group, texts)?;
            if let Some(list) = group.items.as_mut() {
                list.items = opening.items.get(index).cloned().unwrap_or_default();
                lists.push((list.list, list.items.clone()));
            }
            if let Some(list) = group.entries.as_mut() {
                list.rows = entry_rows(hwnd, opening.entries.get(index).map(Vec::as_slice).unwrap_or_default())?;
            }
            if let Some(Some(code)) = opening.codes.get(index) {
                group.device = Some(add_device(hwnd, code)?);
            }
        }
        groups.push(group);
    }
    // Read on every opening: the installer or Windows Settings may have changed it (CMP AC14, AC15).
    let autostart = add_checkbox(hwnd, "Start at sign-in", AUTOSTART_ID, crate::autostart::is_enabled())?;
    let updates = opening.updates.map(|checked| add_checkbox(hwnd, "Check for updates", UPDATES_ID, checked)).transpose()?;
    PANEL.with(|panel| {
        *panel.borrow_mut() = Some(Panel {
            hwnd,
            font: HFONT::default(),
            checkboxes,
            option_boxes,
            groups,
            texts: opening.texts.clone(),
            prompt: None,
            autostart,
            updates,
        })
    });
    for (list, items) in lists {
        fill(list, &items);
    }
    Ok(())
}

/// One row per address, then "Add account".
fn add_accounts(parent: HWND, group: &mut Group, addresses: &[String]) -> Result<()> {
    for address in addresses {
        let label = add_label(parent, address)?;
        let remove = add_button(parent, "Remove", REMOVE_ID)?;
        group.rows.push(AccountRow { address: address.clone(), label, remove });
    }
    group.add = Some(add_button(parent, "Add account", ADD_ID)?);
    Ok(())
}

/// The text options and the item list of component `index` (spec GLB "Settings").
fn add_extras(parent: HWND, index: usize, group: &mut Group, values: &[String]) -> Result<()> {
    let extras = &REGISTRY[index].extras;
    for (text_index, text) in extras.texts.iter().enumerate() {
        let label = add_label(parent, text.name)?;
        let value = values.get(text_index).map(String::as_str).unwrap_or_default();
        let edit = add_edit(parent, value, TEXT_ID_BASE + index * OPTION_STRIDE + text_index, 0)?;
        group.texts.push((label, edit));
    }
    if let Some(name) = extras.items {
        let label = add_label(parent, name)?;
        let list = add_list(parent, LIST_ID_BASE + index)?;
        group.items = Some(ItemList { label, list, items: Vec::new() });
    }
    if let Some(list) = &extras.entries {
        group.entries = Some(EntryList {
            label: add_label(parent, list.name)?,
            edit: add_edit(parent, "", 0, 0)?,
            add: add_button(parent, "Add", ENTRY_ADD_ID)?,
            rows: Vec::new(),
            status: Note { label: add_control(parent, w!("STATIC"), "", 0, WINDOW_STYLE(SS_NOPREFIX))?, text: String::new() },
        });
    }
    if REGISTRY[index].accounts && group.note.is_none() {
        group.note = Some(Note { label: add_control(parent, w!("STATIC"), "", 0, WINDOW_STYLE(SS_NOPREFIX))?, text: String::new() });
    }
    Ok(())
}

/// One row per entry of an editable list, labeled, with "Remove".
fn entry_rows(parent: HWND, entries: &[(String, String)]) -> Result<Vec<EntryRow>> {
    entries
        .iter()
        .map(|(value, label)| {
            Ok(EntryRow { value: value.clone(), label: add_label(parent, label)?, remove: add_button(parent, "Remove", ENTRY_REMOVE_ID)? })
        })
        .collect()
}

/// The code of a device sign-in; empty while it is asked for.
fn code_text(code: &str) -> String {
    if code.is_empty() { "Asking GitHub for a code…".to_string() } else { format!("Code: {code}") }
}

fn add_device(parent: HWND, code: &str) -> Result<Device> {
    let copy = add_button(parent, "Copy", COPY_ID)?;
    unsafe {
        let _ = EnableWindow(copy, !code.is_empty());
    }
    Ok(Device { label: add_label(parent, &code_text(code))?, copy, code: code.to_string() })
}

/// What the panel says while a device sign-in waits for the user.
const DEVICE_HINT: &str = "Type the code on GitHub's page in your browser, then accept";

/// The codes of the device sign-ins changed (spec GHB "Accounts"): shows,
/// updates or removes them.
pub fn set_sign_in_codes(codes: &[Option<String>]) {
    let Some(hwnd) = panel_hwnd() else { return };
    let mut changed = false;
    for (index, code) in codes.iter().enumerate() {
        let (exists, shown, group_exists, note) = PANEL.with(|panel| {
            let panel = panel.borrow();
            let group = panel.as_ref().and_then(|p| p.groups.get(index));
            (
                group.and_then(|g| g.device.as_ref()).map(|d| d.label),
                group.and_then(|g| g.device.as_ref()).map(|d| d.code.clone()),
                group.is_some_and(|g| g.add.is_some()),
                group.and_then(|g| g.note.as_ref()).map(|n| n.label),
            )
        });
        if !group_exists || shown.as_ref() == code.as_ref() {
            continue;
        }
        changed = true;
        let mut old = Vec::new();
        let mut note_text = None;
        match (code, exists) {
            (Some(code), Some(label)) => {
                set_text(label, &code_text(code));
                note_text = Some(if code.is_empty() { String::new() } else { DEVICE_HINT.to_string() });
                PANEL.with(|panel| {
                    if let Some(device) = panel.borrow_mut().as_mut().and_then(|p| p.groups.get_mut(index)?.device.as_mut()) {
                        device.code = code.clone();
                        unsafe {
                            let _ = EnableWindow(device.copy, !code.is_empty());
                        }
                    }
                });
            }
            (Some(code), None) => {
                let Ok(device) = add_device(hwnd, code) else { continue };
                note_text = Some(String::new());
                PANEL.with(|panel| {
                    if let Some(group) = panel.borrow_mut().as_mut().and_then(|p| p.groups.get_mut(index)) {
                        group.device = Some(device);
                    }
                });
            }
            (None, _) => PANEL.with(|panel| {
                if let Some(device) = panel.borrow_mut().as_mut().and_then(|p| p.groups.get_mut(index)?.device.take()) {
                    old.extend([device.label, device.copy]);
                }
                // A hint left from the sign-in goes with it; an error stays.
                if let Some(note) = panel.borrow_mut().as_mut().and_then(|p| p.groups.get_mut(index)?.note.as_mut())
                    && note.text == DEVICE_HINT
                {
                    note.text.clear();
                }
            }),
        }
        if let (Some(text), Some(label)) = (note_text, note) {
            PANEL.with(|panel| {
                if let Some(note) = panel.borrow_mut().as_mut().and_then(|p| p.groups.get_mut(index)?.note.as_mut()) {
                    note.text = text.clone();
                }
            });
            set_text(label, &text);
        }
        destroy(old.into_iter());
    }
    if changed {
        relayout(hwnd);
    }
}

/// The editable lists changed: rebuilds the rows of those that differ.
pub fn set_entries(entries: &[Vec<(String, String)>]) {
    let Some(hwnd) = panel_hwnd() else { return };
    let mut changed = false;
    for (index, new) in entries.iter().enumerate() {
        let differs = PANEL.with(|panel| {
            let panel = panel.borrow();
            let list = panel.as_ref().and_then(|p| p.groups.get(index)?.entries.as_ref());
            list.is_some_and(|list| {
                let shown: Vec<(String, String)> = list.rows.iter().map(|row| (row.value.clone(), text_of(row.label))).collect();
                shown != *new
            })
        });
        if !differs {
            continue;
        }
        let Ok(rows) = entry_rows(hwnd, new) else { continue };
        let old = PANEL.with(|panel| {
            let mut panel = panel.borrow_mut();
            let list = panel.as_mut().and_then(|p| p.groups.get_mut(index)?.entries.as_mut());
            list.map(|list| std::mem::replace(&mut list.rows, rows)).unwrap_or_default()
        });
        destroy(old.into_iter().flat_map(|row| [row.label, row.remove]));
        changed = true;
    }
    if changed {
        relayout(hwnd);
    }
}

/// The result of "Add" next to an editable list: a success empties the
/// field, a failure says why (spec GHB AC21).
pub fn set_entry_result(index: usize, result: std::result::Result<(), String>) {
    let Some(hwnd) = panel_hwnd() else { return };
    let controls = PANEL.with(|panel| {
        let mut panel = panel.borrow_mut();
        let list = panel.as_mut()?.groups.get_mut(index)?.entries.as_mut()?;
        list.status.text = result.clone().err().unwrap_or_default();
        Some((list.edit, list.status.label, list.status.text.clone()))
    });
    let Some((edit, status, text)) = controls else { return };
    if result.is_ok() {
        set_text(edit, "");
    }
    set_text(status, &text);
    relayout(hwnd);
}

/// The application the administrator of a self-managed instance creates for
/// Notch (spec GLB AC36).
fn application_description() -> String {
    format!(
        "Ask your GitLab administrator to create an application: name Notch, redirect URI {}, Confidential unchecked, scope read_api. Then paste its application ID:",
        gitlab::REDIRECT_URI
    )
}

/// The checks of "Application ID" and "Personal access token": exactly one.
/// Set by hand, as `BM_SETCHECK` does not uncheck the other button of the
/// group (spec GLB AC35).
fn way_checks(with_token: bool) -> (bool, bool) {
    (!with_token, with_token)
}

fn set_way(prompt: &Prompt, with_token: bool) {
    let (application, token) = way_checks(with_token);
    set_check(prompt.application, application);
    set_check(prompt.token, token);
}

fn add_prompt(parent: HWND, index: usize, address: &str) -> Result<Prompt> {
    let description = application_description();
    let radio = |text: &str, first: bool| {
        let group = if first { WS_GROUP } else { WINDOW_STYLE(0) };
        add_control(parent, w!("BUTTON"), text, WAY_ID, WS_TABSTOP | group | WINDOW_STYLE(BS_AUTORADIOBUTTON as u32))
    };
    let prompt = Prompt {
        index,
        address: add_edit(parent, address, 0, 0)?,
        next: add_button(parent, "Next", NEXT_ID)?,
        application: radio("Application ID", true)?,
        token: radio("Personal access token", false)?,
        description: add_edit(parent, &description, 0, ES_MULTILINE | ES_READONLY)?,
        id: add_edit(parent, "", 0, 0)?,
        sign_in: add_button(parent, "Sign in", SIGN_IN_ID)?,
        token_page: add_button(parent, "Create a token", TOKEN_PAGE_ID)?,
        hint: add_label(parent, "Paste a token with the read_api scope:")?,
        secret: add_edit(parent, "", 0, ES_PASSWORD)?,
        add: add_button(parent, "Add", TOKEN_ADD_ID)?,
        status: add_control(parent, w!("STATIC"), "", 0, WINDOW_STYLE(SS_NOPREFIX))?,
        base: None,
        with_token: false,
        status_text: String::new(),
    };
    set_way(&prompt, false);
    Ok(prompt)
}

/// Replaces the account controls of component `index`: `None` removes them
/// with its other controls and its prompt (the component is unchecked). The
/// caller lays the panel out again.
fn replace_accounts(hwnd: HWND, index: usize, addresses: Option<&[String]>) {
    let mut new = Group::default();
    if let Some(addresses) = addresses {
        let _ = add_accounts(hwnd, &mut new, addresses);
    }
    let mut old_windows: Vec<HWND> = Vec::new();
    PANEL.with(|panel| {
        let mut panel = panel.borrow_mut();
        let Some(panel) = panel.as_mut() else { return };
        let Some(group) = panel.groups.get_mut(index) else { return };
        old_windows.extend(group.account_windows());
        group.rows = std::mem::take(&mut new.rows);
        group.add = new.add.take();
        if addresses.is_none() {
            old_windows.extend(group.extra_windows());
            group.texts.clear();
            group.items = None;
            group.device = None;
            group.note = None;
            group.entries = None;
            if panel.prompt.as_ref().is_some_and(|prompt| prompt.index == index) {
                old_windows.extend(panel.prompt.take().into_iter().flat_map(|prompt| prompt.windows()));
            }
        }
    });
    // Destroyed outside the borrow: DestroyWindow sends messages.
    destroy(old_windows.into_iter());
}

fn destroy(windows: impl Iterator<Item = HWND>) {
    for window in windows.filter(|window| !window.is_invalid()) {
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

fn add_button(parent: HWND, label: &str, id: usize) -> Result<HWND> {
    add_control(parent, w!("BUTTON"), label, id, WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32))
}

fn add_label(parent: HWND, text: &str) -> Result<HWND> {
    add_control(parent, w!("STATIC"), text, 0, WINDOW_STYLE(SS_CENTERIMAGE | SS_NOPREFIX | SS_ENDELLIPSIS))
}

fn add_edit(parent: HWND, text: &str, id: usize, style: u32) -> Result<HWND> {
    let scroll = if style & ES_MULTILINE == 0 { ES_AUTOHSCROLL } else { 0 };
    add_control(parent, w!("EDIT"), text, id, WS_TABSTOP | WS_BORDER | WINDOW_STYLE(style | scroll))
}

/// A list view with a checkbox per item, no header (design "Settings").
fn add_list(parent: HWND, id: usize) -> Result<HWND> {
    let style = WINDOW_STYLE(LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SINGLESEL);
    let list = add_control(parent, WC_LISTVIEWW, "", id, WS_TABSTOP | WS_BORDER | style)?;
    unsafe {
        let extended = LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT;
        SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, Some(WPARAM(extended as usize)), Some(LPARAM(extended as isize)));
        let column = LVCOLUMNW { mask: LVCF_WIDTH, cx: 100, ..Default::default() };
        SendMessageW(list, LVM_INSERTCOLUMNW, Some(WPARAM(0)), Some(LPARAM(&column as *const _ as isize)));
    }
    Ok(list)
}

/// Fills an item list; its checkbox changes meanwhile are not the user's.
fn fill(list: HWND, items: &[(String, bool)]) {
    FILLING.set(true);
    unsafe {
        SendMessageW(list, LVM_DELETEALLITEMS, None, None);
        for (index, (text, checked)) in items.iter().enumerate() {
            let mut wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let item = LVITEMW { mask: LVIF_TEXT, iItem: index as i32, pszText: PWSTR(wide.as_mut_ptr()), ..Default::default() };
            SendMessageW(list, LVM_INSERTITEMW, None, Some(LPARAM(&item as *const _ as isize)));
            let state = LVITEMW {
                stateMask: LVIS_STATEIMAGEMASK,
                state: LIST_VIEW_ITEM_STATE_FLAGS(if *checked { 2 << 12 } else { 1 << 12 }),
                ..Default::default()
            };
            SendMessageW(list, LVM_SETITEMSTATE, Some(WPARAM(index)), Some(LPARAM(&state as *const _ as isize)));
        }
    }
    FILLING.set(false);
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

fn text_of(control: HWND) -> String {
    unsafe {
        let mut buffer = vec![0u16; GetWindowTextLengthW(control) as usize + 1];
        let length = GetWindowTextW(control, &mut buffer);
        String::from_utf16_lossy(&buffer[..length.max(0) as usize])
    }
}

fn set_text(control: HWND, text: &str) {
    unsafe {
        let _ = SetWindowTextW(control, &HSTRING::from(text));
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
        let Some((old_font, lines, hidden)) = PANEL.with(|panel| {
            panel.borrow_mut().as_mut().map(|p| {
                let lines = p.lines();
                let hidden = p.hidden(&lines);
                (std::mem::replace(&mut p.font, font), lines, hidden)
            })
        }) else {
            return;
        };

        let place = |control: HWND, top: i32, left: i32, width: i32, rows: i32| {
            let _ = SetWindowPos(control, None, px(left), top, px(width), px(rows * ROW - 4), SWP_NOZORDER | SWP_NOACTIVATE);
            SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            let _ = ShowWindow(control, SW_SHOWNA);
        };
        let inner = WIDTH - 2 * MARGIN - INDENT;
        let mut row = 0;
        for line in &lines {
            let top = px(MARGIN + row * ROW);
            match *line {
                Line::Box(checkbox, indented) => {
                    let indent = if indented { INDENT } else { 0 };
                    place(checkbox, top, MARGIN + indent, WIDTH - 2 * MARGIN - indent, 1);
                }
                Line::Pair(control, button) => {
                    place(control, top, MARGIN + INDENT, inner - GAP - BUTTON_WIDTH, 1);
                    place(button, top, WIDTH - MARGIN - BUTTON_WIDTH, BUTTON_WIDTH, 1);
                }
                Line::Add(button) => place(button, top, MARGIN + INDENT, ADD_WIDTH, 1),
                Line::Wide(control, rows) => {
                    place(control, top, MARGIN + INDENT, inner, rows);
                    // The item list's only column takes its whole width.
                    SendMessageW(control, LVM_SETCOLUMNWIDTH, Some(WPARAM(0)), Some(LPARAM(LVSCW_AUTOSIZE_USEHEADER as isize)));
                    row += rows - 1;
                }
                Line::Empty => {}
            }
            row += 1;
        }
        for window in hidden {
            let _ = ShowWindow(window, SW_HIDE);
        }
        if !old_font.is_invalid() {
            let _ = DeleteObject(old_font.into());
        }

        let height = 2 * MARGIN + row * ROW - 4;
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
        panel.as_ref()?.groups.iter().enumerate().find_map(|(index, group)| {
            if group.add == Some(button) {
                return Some((index, None));
            }
            let row = group.rows.iter().find(|row| row.remove == button)?;
            Some((index, Some(row.address.clone())))
        })
    })
}

/// The component and text of an editable list's field.
fn entry_field(focus: HWND) -> Option<(usize, String)> {
    PANEL.with(|panel| {
        let panel = panel.borrow();
        panel.as_ref()?.groups.iter().enumerate().find_map(|(index, group)| {
            let list = group.entries.as_ref().filter(|list| list.edit == focus)?;
            Some((index, text_of(list.edit)))
        })
    })
}

/// "Copy" of a device sign-in, "Add" or "Remove" of an editable list.
fn list_button(hwnd: HWND, button: HWND) {
    enum Click {
        Copy(String),
        Add(usize, String),
        Remove(usize, String),
    }
    let click = PANEL.with(|panel| {
        let panel = panel.borrow();
        panel.as_ref()?.groups.iter().enumerate().find_map(|(index, group)| {
            if let Some(device) = group.device.as_ref().filter(|device| device.copy == button) {
                return Some(Click::Copy(device.code.clone()));
            }
            let list = group.entries.as_ref()?;
            if list.add == button {
                return Some(Click::Add(index, text_of(list.edit)));
            }
            list.rows.iter().find(|row| row.remove == button).map(|row| Click::Remove(index, row.value.clone()))
        })
    });
    match click {
        Some(Click::Copy(code)) => {
            let _ = crate::components::gitlab::copy_to_clipboard(hwnd, &code);
        }
        Some(Click::Add(index, text)) => crate::island::add_entry(index, &text),
        Some(Click::Remove(index, value)) => crate::island::remove_entry(index, &value),
        None => {}
    }
}

/// What a button of the prompt asks for.
enum PromptStep {
    Next,
    Way,
    SignIn,
    TokenPage,
    AddToken,
    /// Enter: the shown step's button.
    Default,
}

/// Runs a step of the prompt (design "Settings").
fn prompt_step(hwnd: HWND, step: PromptStep) {
    // Read what is needed, then act outside the borrow: the island and the
    // controls send messages.
    let Some((index, address, base, with_token, id, secret, way_token)) = PANEL.with(|panel| {
        let panel = panel.borrow();
        let prompt = panel.as_ref()?.prompt.as_ref()?;
        Some((
            prompt.index,
            text_of(prompt.address),
            prompt.base.clone(),
            prompt.with_token,
            text_of(prompt.id),
            text_of(prompt.secret),
            is_checked(prompt.token),
        ))
    }) else {
        return;
    };
    let step = match step {
        PromptStep::Default => match (&base, with_token) {
            (None, _) => PromptStep::Next,
            (Some(_), false) => PromptStep::SignIn,
            (Some(_), true) => PromptStep::AddToken,
        },
        step => step,
    };
    let mut status: Option<&str> = None;
    let mut new_base = base.clone();
    let mut new_way = with_token;
    match step {
        PromptStep::Next => match gitlab::normalize_address(&address) {
            None => status = Some("Type the address of a GitLab instance, starting with https://"),
            Some(address) if gitlab::is_gitlab_com(&address) => {
                new_base = None;
                status = Some("Continue in your browser");
                crate::island::add_account_with(index, AccountRequest::SignIn { address });
            }
            Some(address) => {
                new_base = Some(address);
                status = Some("");
            }
        },
        PromptStep::Way => new_way = way_token,
        PromptStep::SignIn => match (&base, id.trim()) {
            (Some(_), "") => status = Some("Paste the application ID"),
            (Some(address), id) => {
                status = Some("Continue in your browser");
                crate::island::add_account_with(index, AccountRequest::Application { address: address.clone(), id: id.into() });
            }
            (None, _) => {}
        },
        PromptStep::TokenPage => {
            if let Some(address) = &base {
                gitlab::open(&gitlab::token_page(address));
            }
        }
        PromptStep::AddToken => match (&base, secret.trim()) {
            (Some(_), "") => status = Some("Paste the token"),
            (Some(address), token) => {
                status = Some("Checking the token…");
                crate::island::add_account_with(index, AccountRequest::Token { address: address.clone(), token: token.into() });
            }
            (None, _) => {}
        },
        PromptStep::Default => {}
    }
    let focus = PANEL.with(|panel| {
        let mut panel = panel.borrow_mut();
        let prompt = panel.as_mut()?.prompt.as_mut().filter(|prompt| prompt.index == index)?;
        let opened = prompt.base.is_none() && new_base.is_some();
        let switched = prompt.with_token != new_way;
        prompt.base = new_base;
        prompt.with_token = new_way;
        if let Some(text) = status {
            prompt.status_text = text.to_string();
        }
        let focus = (opened || switched).then_some(if new_way { prompt.secret } else { prompt.id });
        Some((prompt.status, prompt.status_text.clone(), focus))
    });
    if let Some((control, text, focus)) = focus {
        set_text(control, &text);
        relayout(hwnd);
        if let Some(focus) = focus {
            unsafe {
                let _ = SetFocus(Some(focus));
            }
        }
    }
}

/// The component and text option of a text edit control.
fn text_option(id: usize) -> Option<(usize, usize)> {
    let offset = id.checked_sub(TEXT_ID_BASE).filter(|offset| *offset < REGISTRY.len() * OPTION_STRIDE)?;
    Some((offset / OPTION_STRIDE, offset % OPTION_STRIDE))
}

/// A text option left: saved when it changed (design "Settings").
fn save_text(edit: HWND, id: usize) {
    let Some((index, text)) = text_option(id) else { return };
    let value = text_of(edit);
    let changed = PANEL.with(|panel| {
        let mut panel = panel.borrow_mut();
        let stored = panel.as_mut()?.texts.get_mut(index)?.get_mut(text)?;
        (*stored != value).then(|| *stored = value.clone())
    });
    if changed.is_some() {
        crate::island::set_text(index, text, &value);
    }
}

/// A checkbox of an item list changed: the unchecked items are ignored at once (spec GLB AC23).
fn item_changed(list: HWND, index: usize) {
    if FILLING.get() {
        return;
    }
    let ignored = PANEL.with(|panel| {
        let mut panel = panel.borrow_mut();
        let items = panel.as_mut()?.groups.get_mut(index)?.items.as_mut().filter(|items| items.list == list)?;
        for (position, (_, checked)) in items.items.iter_mut().enumerate() {
            let state = unsafe { SendMessageW(list, LVM_GETITEMSTATE, Some(WPARAM(position)), Some(LPARAM(LVIS_STATEIMAGEMASK.0 as isize))) };
            *checked = (state.0 as u32 & LVIS_STATEIMAGEMASK.0) >> 12 == 2;
        }
        Some(items.items.iter().filter(|(_, checked)| !checked).map(|(item, _)| item.clone()).collect::<Vec<_>>())
    });
    if let Some(ignored) = ignored {
        crate::island::set_ignored(index, ignored);
    }
}

/// Every text edit control with its id, to save them when the panel closes.
fn text_edits() -> Vec<(HWND, usize)> {
    PANEL.with(|panel| {
        let panel = panel.borrow();
        let Some(panel) = panel.as_ref() else { return Vec::new() };
        panel
            .groups
            .iter()
            .enumerate()
            .flat_map(|(index, group)| {
                group.texts.iter().enumerate().map(move |(text, (_, edit))| (*edit, TEXT_ID_BASE + index * OPTION_STRIDE + text))
            })
            .collect()
    })
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            let control = HWND(lparam.0 as *mut _);
            if id == IDCANCEL.0 as usize {
                // Esc, through IsDialogMessageW.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            } else if id == IDOK.0 as usize {
                // Enter, through IsDialogMessageW: the button next to the field
                // with the focus, else the prompt's button, if any.
                match entry_field(unsafe { GetFocus() }) {
                    Some((index, text)) => crate::island::add_entry(index, &text),
                    None => prompt_step(hwnd, PromptStep::Default),
                }
            } else if code == BN_CLICKED && (id == COPY_ID || id == ENTRY_ADD_ID || id == ENTRY_REMOVE_ID) {
                list_button(hwnd, control);
            } else if code == EN_KILLFOCUS && text_option(id).is_some() {
                save_text(control, id);
            } else if code == BN_CLICKED && id == AUTOSTART_ID {
                let checked = is_checked(control);
                // On failure, show the real state again.
                if crate::autostart::set_enabled(checked).is_err() {
                    set_check(control, crate::autostart::is_enabled());
                }
            } else if code == BN_CLICKED && id == UPDATES_ID {
                crate::island::set_check_updates(is_checked(control));
            } else if code == BN_CLICKED && (id == ADD_ID || id == REMOVE_ID) {
                match account_button(control) {
                    Some((index, None)) => crate::island::add_account(index),
                    Some((index, Some(address))) => crate::island::remove_account(index, &address),
                    None => {}
                }
            } else if code == BN_CLICKED && (NEXT_ID..=TOKEN_ADD_ID).contains(&id) {
                let step = match id {
                    NEXT_ID => PromptStep::Next,
                    WAY_ID => PromptStep::Way,
                    SIGN_IN_ID => PromptStep::SignIn,
                    TOKEN_PAGE_ID => PromptStep::TokenPage,
                    _ => PromptStep::AddToken,
                };
                prompt_step(hwnd, step);
            } else if code == BN_CLICKED && (OPTION_ID_BASE..TEXT_ID_BASE).contains(&id) {
                let checked = is_checked(control);
                let (index, option) = ((id - OPTION_ID_BASE) / OPTION_STRIDE, (id - OPTION_ID_BASE) % OPTION_STRIDE);
                let actual = crate::island::set_option(index, option, checked);
                if actual != checked {
                    set_check(control, actual);
                }
            } else if code == BN_CLICKED && (CHECKBOX_ID_BASE..OPTION_ID_BASE).contains(&id) {
                let checked = is_checked(control);
                let index = id - CHECKBOX_ID_BASE;
                // Its controls first: enabling may open its prompt at once (spec GLB AC1).
                show_group(hwnd, index, checked);
                let actual = crate::island::set_component(index, checked);
                if actual != checked {
                    set_check(control, actual);
                    show_group(hwnd, index, actual);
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
        WM_NOTIFY => {
            let header = unsafe { &*(lparam.0 as *const NMHDR) };
            if header.code == LVN_ITEMCHANGED
                && let Some(index) = header.idFrom.checked_sub(LIST_ID_BASE).filter(|index| *index < REGISTRY.len())
            {
                let change = unsafe { &*(lparam.0 as *const NMLISTVIEW) };
                let mask = LVIS_STATEIMAGEMASK.0;
                if change.uChanged.0 & LVIF_STATE.0 != 0 && (change.uNewState ^ change.uOldState) & mask != 0 {
                    item_changed(header.hwndFrom, index);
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
        WM_DESTROY => {
            // A text option typed but not left yet is saved too (design "Settings").
            for (edit, id) in text_edits() {
                save_text(edit, id);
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

/// Shows or removes the controls of component `index` that exist only while
/// it is checked: its accounts (filled by `set_accounts` once the component
/// has read them), its text options and its item list.
fn show_group(hwnd: HWND, index: usize, checked: bool) {
    let exists = PANEL.with(|panel| {
        panel.borrow().as_ref().and_then(|p| p.groups.get(index)).is_some_and(|g| g.add.is_some() || !g.texts.is_empty() || g.items.is_some() || g.entries.is_some())
    });
    if checked == exists {
        return;
    }
    if !checked {
        replace_accounts(hwnd, index, None);
        relayout(hwnd);
        return;
    }
    if REGISTRY[index].accounts {
        replace_accounts(hwnd, index, Some(&[]));
    }
    let texts = PANEL.with(|panel| panel.borrow().as_ref().and_then(|p| p.texts.get(index).cloned()).unwrap_or_default());
    let mut extras = Group::default();
    if add_extras(hwnd, index, &mut extras, &texts).is_ok() {
        PANEL.with(|panel| {
            if let Some(group) = panel.borrow_mut().as_mut().and_then(|p| p.groups.get_mut(index)) {
                group.texts = extras.texts;
                group.items = extras.items;
                group.entries = extras.entries;
                group.note = extras.note;
            }
        });
    }
    relayout(hwnd);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_to_create_on_a_self_managed_instance() {
        // GLB AC36: its name, redirect URI, confidentiality and scope.
        let text = application_description();
        for part in ["name Notch", "redirect URI http://127.0.0.1:7180/callback", "Confidential unchecked", "scope read_api"] {
            assert!(text.contains(part), "{part}");
        }
    }

    #[test]
    fn one_way_checked_at_a_time() {
        // GLB AC35: opened for an expired token, "Personal access token" alone.
        assert_eq!(way_checks(true), (false, true));
        assert_eq!(way_checks(false), (true, false));
    }
}