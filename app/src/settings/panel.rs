//! Settings panel drawn in the island (spec CMP, "Settings in the island",
//! issue #44): one checkbox per component, with one indented checkbox per
//! option below it, dimmed while the component is unchecked. While a
//! component is checked: its accounts, each with "Remove", then "Add account"
//! or GitLab's prompt in its place (CMP AC17 to AC19, spec GLB), the code of a
//! device sign-in (spec GHB), why the last "Add account" failed, its text
//! options, its item list and its editable list. Then, after an empty row,
//! "Start at sign-in" (spec SKL) and, in an installed copy, "Check for
//! updates" (spec UPD).
//!
//! The island lays it out in the place of a tab and hands it the clicks, the
//! wheel and the keys; the panel returns what the island must do as
//! `Command`s (design D4). It keeps only what the components do not (D3).

use std::rc::Rc;

use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_DELETE, VK_END, VK_HOME, VK_LEFT, VK_RIGHT};
use windows::core::{Result, w};
use windows_numerics::Vector2;

use crate::components::{AccountRequest, Point, REGISTRY};
use crate::gitlab;

/// Layout in DIPs.
const ROW: f32 = 28.0;
const INDENT: f32 = 20.0;
const GAP: f32 = 8.0;
const BUTTON_WIDTH: f32 = 72.0;
const ADD_WIDTH: f32 = 110.0;
const PILL_HEIGHT: f32 = 22.0;
const BOX: f32 = 14.0;
const FONT_SIZE: f32 = 12.0;
/// Text inset in a field.
const FIELD_PADDING: f32 = 6.0;
/// Scroll bar: its width and its distance right of the panel.
const BAR_WIDTH: f32 = 3.0;
const BAR_OFFSET: f32 = 8.0;
/// Rows scrolled per wheel notch (design D9).
const WHEEL_ROWS: f32 = 3.0;
/// Rows of the application's description and of a result line.
const DESCRIPTION_LINES: u32 = 4;
const NOTE_LINES: u32 = 2;
/// Clipboard format of Unicode text.
const CF_UNICODETEXT: u32 = 13;

const WHITE: D2D1_COLOR_F = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
const BLACK: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
/// Dimmed controls and notes.
const GREY: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.55, g: 0.55, b: 0.55, a: 1.0 };
/// Buttons, as the tab headers' pill.
const PILL: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.25, g: 0.25, b: 0.25, a: 1.0 };
const FIELD: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.12, g: 0.12, b: 0.12, a: 1.0 };
const OUTLINE: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.4, g: 0.4, b: 0.4, a: 1.0 };

/// What the panel shows of the components, one entry per `REGISTRY` entry,
/// read at each layout (design D3).
pub struct Data {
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

/// What the island does for the panel (design D4).
#[derive(Debug, PartialEq)]
pub enum Command {
    Component(usize, bool),
    Option(usize, usize, bool),
    AddAccount(usize),
    AddAccountWith(usize, AccountRequest),
    RemoveAccount(usize, String),
    Text(usize, usize, String),
    Ignored(usize, Vec<String>),
    AddEntry(usize, String),
    RemoveEntry(usize, String),
    CheckUpdates(bool),
    /// "Start at sign-in" checked or unchecked (CMP AC12 to AC16).
    Autostart(bool),
    Copy(String),
    Open(String),
}

/// A text field of the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    /// A text option: component, text option.
    Text(usize, usize),
    /// The field of an editable list.
    Entry(usize),
    /// GitLab's prompt: the address, the application ID, the token.
    Address,
    Id,
    Secret,
}

/// What a click on a row, or on its button, does.
#[derive(Clone, Debug)]
enum Target {
    Component(usize, bool),
    Option(usize, usize, bool),
    AddAccount(usize),
    RemoveAccount(usize, String),
    Copy(String),
    Field(Field),
    Prompt(PromptStep),
    AddEntry(usize),
    RemoveEntry(usize, String),
    /// An item checked or unchecked: the ignored items afterwards.
    Item(usize, Vec<String>),
    Autostart,
    Updates(bool),
}

/// What a button of the prompt asks for.
#[derive(Clone, Copy, Debug)]
enum PromptStep {
    Next,
    /// "Personal access token" chosen, or "Application ID".
    Way(bool),
    SignIn,
    TokenPage,
    AddToken,
}

enum Kind {
    /// A checkbox and its label; dimmed when disabled.
    Check { label: String, checked: bool, enabled: bool },
    Radio { label: &'static str, checked: bool },
    /// Text over this many lines, wrapped; grey when `dim`.
    Label { text: String, lines: u32, dim: bool },
    /// Text, then a button on the right.
    Pair { text: String, button: &'static str, enabled: bool },
    Button { label: &'static str },
    /// A field, then its button on the right, if any.
    Field { field: Field, button: Option<&'static str> },
    Empty,
}

/// One row of the panel, top to bottom; `target`: its click, or its button's.
struct Row {
    indent: f32,
    kind: Kind,
    target: Option<Target>,
}

impl Row {
    fn new(indent: f32, kind: Kind, target: Option<Target>) -> Self {
        Self { indent, kind, target }
    }

    /// Height in DIPs.
    fn height(&self) -> f32 {
        match self.kind {
            Kind::Label { lines, .. } => lines as f32 * ROW,
            _ => ROW,
        }
    }
}

/// GitLab's "Add account" prompt (spec GLB "Accounts and access", design "Settings").
struct Prompt {
    index: usize,
    address: String,
    id: String,
    secret: String,
    /// The self-managed instance confirmed with "Next".
    base: Option<String>,
    /// "Personal access token" chosen rather than "Application ID".
    with_token: bool,
    status: String,
}

/// The field being typed in and the caret, a byte offset in its text.
struct Typing {
    field: Field,
    caret: usize,
    /// The first half of a surrogate pair, until the second arrives.
    high: Option<u16>,
}

/// What a key did.
#[derive(Debug, PartialEq)]
pub enum Key {
    /// Not for the panel: no field is typed in.
    Ignored,
    Edited,
    /// The typing ended (Esc, Enter): what to do afterwards.
    Ended(Vec<Command>),
}

struct Resources {
    /// Holds the shared factory while the panel draws (CMP AC10).
    _factory: Rc<IDWriteFactory>,
    scale: f32,
    text: IDWriteTextFormat,
    center: IDWriteTextFormat,
    wrap: IDWriteTextFormat,
    brush: Option<ID2D1SolidColorBrush>,
}

pub struct Panel {
    /// Scroll from the top, in DIPs.
    scroll: f32,
    /// The height of the shown part at the last frame, in DIPs.
    shown: f32,
    /// "Start at sign-in", read when the panel opens (CMP AC14, AC15).
    autostart: bool,
    prompt: Option<Prompt>,
    /// The last known value of each text option, edited in place.
    texts: Vec<Vec<String>>,
    /// Per component: why the last "Add account" without a prompt failed.
    notes: Vec<String>,
    /// Per component: the text of the editable list's field and its result line.
    entry_fields: Vec<String>,
    entry_status: Vec<String>,
    /// Per component: the device sign-in code shown, to see it change.
    codes: Vec<Option<String>>,
    typing: Option<Typing>,
    /// Click targets of the last frame, in pixels.
    targets: Vec<(D2D_RECT_F, Target)>,
    resources: Option<Resources>,
}

/// What the panel says while a device sign-in waits for the user.
const DEVICE_HINT: &str = "Type the code on GitHub's page in your browser, then accept";

impl Panel {
    /// `autostart`: the state of "Start at sign-in", read by the island as
    /// the panel opens (CMP AC14, AC15).
    pub fn new(data: &Data, autostart: bool) -> Self {
        let count = REGISTRY.len();
        Self {
            scroll: 0.0,
            shown: 0.0,
            autostart,
            prompt: None,
            texts: data.texts.clone(),
            notes: vec![String::new(); count],
            entry_fields: vec![String::new(); count],
            entry_status: vec![String::new(); count],
            codes: data.codes.clone(),
            typing: None,
            targets: Vec::new(),
            resources: None,
        }
    }

    /// Height of the whole panel in DIPs.
    pub fn height(&self, data: &Data) -> f32 {
        self.rows(data).iter().map(Row::height).sum()
    }

    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// The state of "Start at sign-in" after `Command::Autostart`.
    pub fn set_autostart(&mut self, enabled: bool) {
        self.autostart = enabled;
    }

    /// The island collapsed: the panel keeps its state, not its resources (design D8).
    pub fn release(&mut self) {
        self.resources = None;
        self.targets.clear();
    }

    /// Releases the brush, made again at the next frame (SKL design D10).
    pub fn release_device_resources(&mut self) {
        if let Some(resources) = self.resources.as_mut() {
            resources.brush = None;
        }
    }

    /// The components changed (`Response::accounts`): a new device sign-in
    /// clears the line of the previous one.
    pub fn sync(&mut self, data: &Data) {
        for (index, code) in data.codes.iter().enumerate() {
            if self.codes.get(index) != Some(code) {
                if code.is_some()
                    && let Some(note) = self.notes.get_mut(index)
                {
                    note.clear();
                }
                if let Some(shown) = self.codes.get_mut(index) {
                    *shown = code.clone();
                }
            }
        }
    }

    /// The result of "Add account": a success closes the prompt (CMP AC18), a
    /// failure says why (spec GLB AC3 to AC5, AC34); without a prompt, the
    /// component's line says why it failed (spec GHB).
    pub fn add_result(&mut self, index: usize, result: std::result::Result<(), String>) {
        match self.prompt.as_mut() {
            Some(prompt) if prompt.index == index => match result {
                Ok(()) => {
                    self.prompt = None;
                    if self.typing.as_ref().is_some_and(|typing| matches!(typing.field, Field::Address | Field::Id | Field::Secret)) {
                        self.typing = None;
                    }
                }
                Err(text) => prompt.status = text,
            },
            _ => {
                if let Some(note) = self.notes.get_mut(index) {
                    *note = result.err().unwrap_or_default();
                }
            }
        }
    }

    /// The result of "Add" next to an editable list: a success empties the
    /// field, a failure says why (spec GHB AC21).
    pub fn entry_result(&mut self, index: usize, result: std::result::Result<(), String>) {
        let Some(status) = self.entry_status.get_mut(index) else { return };
        *status = result.clone().err().unwrap_or_default();
        if result.is_ok()
            && let Some(field) = self.entry_fields.get_mut(index)
        {
            field.clear();
            if let Some(typing) = self.typing.as_mut().filter(|typing| typing.field == Field::Entry(index)) {
                typing.caret = 0;
            }
        }
    }

    /// Opens the "Add account" prompt of component `index`, filled with
    /// `address`; `token`: "Personal access token" chosen (a token that
    /// expired, spec GLB AC35).
    pub fn open_prompt(&mut self, index: usize, address: &str, token: bool, data: &Data) {
        if !data.states.get(index).copied().unwrap_or(false) {
            return;
        }
        if self.typing.as_ref().is_some_and(|typing| matches!(typing.field, Field::Address | Field::Id | Field::Secret)) {
            self.typing = None;
        }
        let mut prompt = Prompt {
            index,
            address: address.to_string(),
            id: String::new(),
            secret: String::new(),
            base: None,
            with_token: false,
            status: String::new(),
        };
        if token && let Some(base) = gitlab::normalize_address(address) {
            prompt.base = Some(base);
            prompt.with_token = true;
        }
        self.prompt = Some(prompt);
    }

    /// The wheel turned by `delta` (120 per notch, positive away from the user).
    pub fn wheel(&mut self, delta: i16, data: &Data) {
        let content = self.height(data);
        self.scroll = clamp_scroll(self.scroll - delta as f32 / 120.0 * WHEEL_ROWS * ROW, content, self.shown);
    }

    /// A click at `point` (pixels of the last frame). A click outside a field
    /// ends the typing first.
    pub fn click(&mut self, point: Point, data: &Data) -> Vec<Command> {
        let hit = self.targets.iter().find(|(rect, _)| point.within(rect)).map(|(_, target)| target.clone());
        let mut commands = Vec::new();
        match hit {
            Some(Target::Field(field)) => {
                if self.typing.as_ref().is_some_and(|typing| typing.field != field) {
                    commands.extend(self.end_typing(data));
                }
                self.type_in(field);
            }
            hit => {
                commands.extend(self.end_typing(data));
                if let Some(target) = hit {
                    commands.extend(self.run(target));
                }
            }
        }
        commands
    }

    /// Starts typing in `field`, the caret at the end of its text (CMP AC29).
    fn type_in(&mut self, field: Field) {
        let caret = self.field_text(field).map_or(0, str::len);
        self.typing = Some(Typing { field, caret, high: None });
    }

    /// Ends the typing: a text option is kept when it changed (design "Settings").
    pub fn end_typing(&mut self, data: &Data) -> Vec<Command> {
        let Some(typing) = self.typing.take() else { return Vec::new() };
        match typing.field {
            Field::Text(index, text) => {
                let value = self.texts.get(index).and_then(|texts| texts.get(text)).cloned().unwrap_or_default();
                let stored = data.texts.get(index).and_then(|texts| texts.get(text));
                if stored != Some(&value) { vec![Command::Text(index, text, value)] } else { Vec::new() }
            }
            _ => Vec::new(),
        }
    }

    /// The panel closes: a text option being typed is kept (CMP "Settings in the island").
    pub fn close(&mut self, data: &Data) -> Vec<Command> {
        self.end_typing(data)
    }

    fn run(&mut self, target: Target) -> Vec<Command> {
        match target {
            Target::Component(index, enabled) => {
                if !enabled {
                    // Its prompt and lines go with it.
                    if self.prompt.as_ref().is_some_and(|prompt| prompt.index == index) {
                        self.prompt = None;
                    }
                    for lines in [&mut self.notes, &mut self.entry_status] {
                        if let Some(line) = lines.get_mut(index) {
                            line.clear();
                        }
                    }
                }
                vec![Command::Component(index, enabled)]
            }
            Target::Option(index, option, value) => vec![Command::Option(index, option, value)],
            Target::AddAccount(index) => vec![Command::AddAccount(index)],
            Target::RemoveAccount(index, address) => vec![Command::RemoveAccount(index, address)],
            Target::Copy(code) => vec![Command::Copy(code)],
            Target::Field(field) => {
                self.type_in(field);
                Vec::new()
            }
            Target::Prompt(step) => self.prompt_step(step),
            Target::AddEntry(index) => vec![Command::AddEntry(index, self.entry_fields.get(index).cloned().unwrap_or_default())],
            Target::RemoveEntry(index, value) => vec![Command::RemoveEntry(index, value)],
            Target::Item(index, ignored) => vec![Command::Ignored(index, ignored)],
            Target::Autostart => vec![Command::Autostart(!self.autostart)],
            Target::Updates(check) => vec![Command::CheckUpdates(check)],
        }
    }

    /// Runs a step of the prompt (design "Settings").
    fn prompt_step(&mut self, step: PromptStep) -> Vec<Command> {
        let Some(prompt) = self.prompt.as_mut() else { return Vec::new() };
        let index = prompt.index;
        let mut commands = Vec::new();
        let mut status: Option<&str> = None;
        match step {
            PromptStep::Next => match gitlab::normalize_address(&prompt.address) {
                None => status = Some("Type the address of a GitLab instance, starting with https://"),
                Some(address) if gitlab::is_gitlab_com(&address) => {
                    prompt.base = None;
                    status = Some("Continue in your browser");
                    commands.push(Command::AddAccountWith(index, AccountRequest::SignIn { address }));
                }
                Some(address) => {
                    prompt.base = Some(address);
                    status = Some("");
                }
            },
            PromptStep::Way(with_token) => prompt.with_token = with_token,
            PromptStep::SignIn => match (&prompt.base, prompt.id.trim()) {
                (Some(_), "") => status = Some("Paste the application ID"),
                (Some(address), id) => {
                    status = Some("Continue in your browser");
                    commands.push(Command::AddAccountWith(index, AccountRequest::Application { address: address.clone(), id: id.into() }));
                }
                (None, _) => {}
            },
            PromptStep::TokenPage => {
                if let Some(address) = &prompt.base {
                    commands.push(Command::Open(gitlab::token_page(address)));
                }
            }
            PromptStep::AddToken => match (&prompt.base, prompt.secret.trim()) {
                (Some(_), "") => status = Some("Paste the token"),
                (Some(address), token) => {
                    status = Some("Checking the token…");
                    commands.push(Command::AddAccountWith(index, AccountRequest::Token { address: address.clone(), token: token.into() }));
                }
                (None, _) => {}
            },
        }
        if let Some(text) = status {
            prompt.status = text.to_string();
        }
        commands
    }

    /// `WM_CHAR`: a character, Backspace, Enter, Esc or Ctrl+V (design D5).
    pub fn char(&mut self, unit: u16, hwnd: HWND, data: &Data) -> Key {
        let Some(typing) = self.typing.as_mut() else { return Key::Ignored };
        match unit {
            0x08 => {
                let caret = typing.caret;
                let field = typing.field;
                if let Some(text) = self.field_text_mut(field)
                    && let Some(previous) = text[..caret].chars().next_back()
                {
                    let start = caret - previous.len_utf8();
                    text.replace_range(start..caret, "");
                    self.set_caret(start);
                }
                Key::Edited
            }
            0x0D => {
                let field = typing.field;
                let mut commands = self.end_typing(data);
                commands.extend(self.enter(field));
                Key::Ended(commands)
            }
            0x1B => Key::Ended(self.end_typing(data)),
            0x16 => {
                self.insert(&read_clipboard(hwnd));
                Key::Edited
            }
            unit if unit < 0x20 || unit == 0x7F => Key::Edited,
            0xD800..=0xDBFF => {
                typing.high = Some(unit);
                Key::Edited
            }
            unit => {
                let units: Vec<u16> = typing.high.take().into_iter().chain([unit]).collect();
                let text: String = char::decode_utf16(units).filter_map(std::result::Result::ok).collect();
                self.insert(&text);
                Key::Edited
            }
        }
    }

    /// `WM_KEYDOWN`: Delete, Left, Right, Home, End (design D5).
    pub fn key_down(&mut self, key: VIRTUAL_KEY) -> Key {
        let Some(typing) = self.typing.as_ref() else { return Key::Ignored };
        let (field, caret) = (typing.field, typing.caret);
        let Some(text) = self.field_text(field) else { return Key::Ignored };
        let caret = match key {
            VK_LEFT => text[..caret].chars().next_back().map_or(caret, |c| caret - c.len_utf8()),
            VK_RIGHT => text[caret..].chars().next().map_or(caret, |c| caret + c.len_utf8()),
            VK_HOME => 0,
            VK_END => text.len(),
            VK_DELETE => {
                if let Some(text) = self.field_text_mut(field)
                    && let Some(next) = text[caret..].chars().next()
                {
                    text.replace_range(caret..caret + next.len_utf8(), "");
                }
                caret
            }
            _ => return Key::Ignored,
        };
        self.set_caret(caret);
        Key::Edited
    }

    /// Enter in `field`: the button next to it (CMP AC29).
    fn enter(&mut self, field: Field) -> Vec<Command> {
        match field {
            Field::Text(..) => Vec::new(),
            Field::Entry(index) => self.run(Target::AddEntry(index)),
            Field::Address => self.prompt_step(PromptStep::Next),
            Field::Id => self.prompt_step(PromptStep::SignIn),
            Field::Secret => self.prompt_step(PromptStep::AddToken),
        }
    }

    /// Inserts text at the caret, control characters removed.
    fn insert(&mut self, inserted: &str) {
        let Some(typing) = self.typing.as_ref() else { return };
        let (field, caret) = (typing.field, typing.caret);
        let clean: String = inserted.chars().filter(|c| !c.is_control()).collect();
        if let Some(text) = self.field_text_mut(field) {
            text.insert_str(caret, &clean);
            self.set_caret(caret + clean.len());
        }
    }

    fn set_caret(&mut self, caret: usize) {
        if let Some(typing) = self.typing.as_mut() {
            typing.caret = caret;
        }
    }

    fn field_text(&self, field: Field) -> Option<&str> {
        match field {
            Field::Text(index, text) => self.texts.get(index)?.get(text).map(String::as_str),
            Field::Entry(index) => self.entry_fields.get(index).map(String::as_str),
            Field::Address => self.prompt.as_ref().map(|prompt| prompt.address.as_str()),
            Field::Id => self.prompt.as_ref().map(|prompt| prompt.id.as_str()),
            Field::Secret => self.prompt.as_ref().map(|prompt| prompt.secret.as_str()),
        }
    }

    fn field_text_mut(&mut self, field: Field) -> Option<&mut String> {
        match field {
            Field::Text(index, text) => self.texts.get_mut(index)?.get_mut(text),
            Field::Entry(index) => self.entry_fields.get_mut(index),
            Field::Address => self.prompt.as_mut().map(|prompt| &mut prompt.address),
            Field::Id => self.prompt.as_mut().map(|prompt| &mut prompt.id),
            Field::Secret => self.prompt.as_mut().map(|prompt| &mut prompt.secret),
        }
    }

    /// The rows of the panel for `data`, top to bottom.
    fn rows(&self, data: &Data) -> Vec<Row> {
        let mut rows = Vec::new();
        for (index, descriptor) in REGISTRY.iter().enumerate() {
            let enabled = data.states.get(index).copied().unwrap_or(false);
            rows.push(Row::new(
                0.0,
                Kind::Check { label: descriptor.name.to_string(), checked: enabled, enabled: true },
                Some(Target::Component(index, !enabled)),
            ));
            for (option_index, option) in descriptor.options.iter().enumerate() {
                let checked = data.options.get(index).and_then(|options| options.get(option_index)).copied().unwrap_or(option.default);
                rows.push(Row::new(
                    INDENT,
                    Kind::Check { label: option.name.to_string(), checked, enabled },
                    enabled.then_some(Target::Option(index, option_index, !checked)),
                ));
            }
            if !enabled {
                continue;
            }
            let code = data.codes.get(index).cloned().flatten();
            if descriptor.accounts {
                for address in data.accounts.get(index).into_iter().flatten() {
                    rows.push(Row::new(
                        INDENT,
                        Kind::Pair { text: address.clone(), button: "Remove", enabled: true },
                        Some(Target::RemoveAccount(index, address.clone())),
                    ));
                }
                match &self.prompt {
                    Some(prompt) if prompt.index == index => rows.extend(prompt_rows(prompt)),
                    _ => rows.push(Row::new(INDENT, Kind::Button { label: "Add account" }, Some(Target::AddAccount(index)))),
                }
            }
            if let Some(code) = &code {
                rows.push(Row::new(
                    INDENT,
                    Kind::Pair { text: code_text(code), button: "Copy", enabled: !code.is_empty() },
                    (!code.is_empty()).then(|| Target::Copy(code.clone())),
                ));
            }
            if descriptor.accounts {
                let note = self.notes.get(index).map(String::as_str).unwrap_or_default();
                let note = if note.is_empty() && code.as_ref().is_some_and(|code| !code.is_empty()) { DEVICE_HINT } else { note };
                if !note.is_empty() {
                    rows.push(Row::new(INDENT, Kind::Label { text: note.to_string(), lines: NOTE_LINES, dim: true }, None));
                }
            }
            for (text_index, text) in descriptor.extras.texts.iter().enumerate() {
                rows.push(Row::new(INDENT, Kind::Label { text: text.name.to_string(), lines: 1, dim: false }, None));
                rows.push(Row::new(INDENT, Kind::Field { field: Field::Text(index, text_index), button: None }, None));
            }
            if let Some(name) = descriptor.extras.items {
                rows.push(Row::new(INDENT, Kind::Label { text: name.to_string(), lines: 1, dim: false }, None));
                let items = data.items.get(index).map(Vec::as_slice).unwrap_or_default();
                for (position, (item, checked)) in items.iter().enumerate() {
                    rows.push(Row::new(
                        2.0 * INDENT,
                        Kind::Check { label: item.clone(), checked: *checked, enabled: true },
                        Some(Target::Item(index, ignored_after(items, position))),
                    ));
                }
            }
            if let Some(list) = &descriptor.extras.entries {
                rows.push(Row::new(INDENT, Kind::Label { text: list.name.to_string(), lines: 1, dim: false }, None));
                rows.push(Row::new(INDENT, Kind::Field { field: Field::Entry(index), button: Some("Add") }, Some(Target::AddEntry(index))));
                if let Some(status) = self.entry_status.get(index).filter(|status| !status.is_empty()) {
                    rows.push(Row::new(INDENT, Kind::Label { text: status.clone(), lines: NOTE_LINES, dim: true }, None));
                }
                for (value, label) in data.entries.get(index).into_iter().flatten() {
                    rows.push(Row::new(
                        INDENT,
                        Kind::Pair { text: label.clone(), button: "Remove", enabled: true },
                        Some(Target::RemoveEntry(index, value.clone())),
                    ));
                }
            }
        }
        rows.push(Row::new(0.0, Kind::Empty, None));
        rows.push(Row::new(
            0.0,
            Kind::Check { label: "Start at sign-in".into(), checked: self.autostart, enabled: true },
            Some(Target::Autostart),
        ));
        if let Some(check) = data.updates {
            rows.push(Row::new(
                0.0,
                Kind::Check { label: "Check for updates".into(), checked: check, enabled: true },
                Some(Target::Updates(!check)),
            ));
        }
        rows
    }

    /// Draws the panel in `area` (pixels), scrolled; keeps the click targets.
    pub fn draw(&mut self, target: &ID2D1RenderTarget, area: &D2D_RECT_F, scale: f32, data: &Data) {
        let s = scale;
        if self.prepare(target, s).is_err() {
            return;
        }
        let rows = self.rows(data);
        let content: f32 = rows.iter().map(Row::height).sum();
        self.shown = (area.bottom - area.top) / s;
        self.scroll = clamp_scroll(self.scroll, content, self.shown);
        self.targets.clear();
        let mut targets = Vec::new();
        unsafe { target.PushAxisAlignedClip(area, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        let mut top = area.top - self.scroll * s;
        for row in &rows {
            let height = row.height() * s;
            let rect = D2D_RECT_F { left: area.left + row.indent * s, top, right: area.right, bottom: top + height };
            if rect.bottom > area.top && rect.top < area.bottom {
                self.draw_row(target, row, &rect, s, &mut targets);
            }
            top += height;
        }
        unsafe { target.PopAxisAlignedClip() };
        // Only the shown part takes clicks.
        self.targets = targets
            .into_iter()
            .map(|(rect, hit): (D2D_RECT_F, Target)| (D2D_RECT_F { top: rect.top.max(area.top), bottom: rect.bottom.min(area.bottom), ..rect }, hit))
            .filter(|(rect, _)| rect.bottom > rect.top)
            .collect();
        // The scroll bar, right of the panel (design D9).
        if content > self.shown {
            let height = (area.bottom - area.top) * self.shown / content;
            let range = content - self.shown;
            let bar_top = area.top + (area.bottom - area.top - height) * self.scroll / range;
            let left = area.right + BAR_OFFSET * s;
            let bar = D2D_RECT_F { left, top: bar_top, right: left + BAR_WIDTH * s, bottom: bar_top + height };
            self.fill(target, &bar, BAR_WIDTH * s / 2.0, GREY);
        }
    }

    fn draw_row(&self, target: &ID2D1RenderTarget, row: &Row, rect: &D2D_RECT_F, s: f32, targets: &mut Vec<(D2D_RECT_F, Target)>) {
        let Some(resources) = self.resources.as_ref() else { return };
        let middle = (rect.top + rect.bottom) / 2.0;
        let button_rect = |width: f32| D2D_RECT_F {
            left: rect.right - width * s,
            top: middle - PILL_HEIGHT * s / 2.0,
            right: rect.right,
            bottom: middle + PILL_HEIGHT * s / 2.0,
        };
        match &row.kind {
            Kind::Check { label, checked, enabled } => {
                let color = if *enabled { WHITE } else { GREY };
                let check = D2D_RECT_F { left: rect.left, top: middle - BOX * s / 2.0, right: rect.left + BOX * s, bottom: middle + BOX * s / 2.0 };
                if *checked {
                    self.fill(target, &check, 3.0 * s, color);
                    self.tick(target, &check, s);
                } else {
                    self.outline(target, &check, 3.0 * s, color, s);
                }
                let text = D2D_RECT_F { left: check.right + GAP * s, ..*rect };
                self.text(target, label, &resources.text, &text, color);
            }
            Kind::Radio { label, checked } => {
                let center = Vector2 { X: rect.left + BOX * s / 2.0, Y: middle };
                if let Some(brush) = self.brush(WHITE) {
                    let radius = BOX * s / 2.0;
                    unsafe {
                        target.DrawEllipse(&D2D1_ELLIPSE { point: center, radiusX: radius, radiusY: radius }, &brush, 1.2 * s, None);
                        if *checked {
                            target.FillEllipse(&D2D1_ELLIPSE { point: center, radiusX: radius / 2.0, radiusY: radius / 2.0 }, &brush);
                        }
                    }
                }
                let text = D2D_RECT_F { left: rect.left + (BOX + GAP) * s, ..*rect };
                self.text(target, label, &resources.text, &text, WHITE);
            }
            Kind::Label { text, dim, .. } => {
                self.text(target, text, &resources.wrap, rect, if *dim { GREY } else { WHITE });
            }
            Kind::Pair { text, button, enabled } => {
                let pill = button_rect(BUTTON_WIDTH);
                let label = D2D_RECT_F { right: pill.left - GAP * s, ..*rect };
                self.text(target, text, &resources.text, &label, WHITE);
                self.button(target, button, &pill, *enabled, s);
                if let Some(hit) = &row.target {
                    targets.push((pill, hit.clone()));
                }
            }
            Kind::Button { label } => {
                let pill = D2D_RECT_F { left: rect.left, right: rect.left + ADD_WIDTH * s, ..button_rect(ADD_WIDTH) };
                self.button(target, label, &pill, true, s);
                if let Some(hit) = &row.target {
                    targets.push((pill, hit.clone()));
                }
            }
            Kind::Field { field, button } => {
                let pill = button_rect(BUTTON_WIDTH);
                let right = if button.is_some() { pill.left - GAP * s } else { rect.right };
                let frame = D2D_RECT_F { left: rect.left, top: pill.top, right, bottom: pill.bottom };
                self.field(target, *field, &frame, s);
                targets.push((frame, Target::Field(*field)));
                if let Some(label) = button {
                    self.button(target, label, &pill, true, s);
                    if let Some(hit) = &row.target {
                        targets.push((pill, hit.clone()));
                    }
                }
            }
            Kind::Empty => {}
        }
        if matches!(row.kind, Kind::Check { .. } | Kind::Radio { .. })
            && let Some(hit) = &row.target
        {
            targets.push((*rect, hit.clone()));
        }
    }

    /// A field: its text, as dots for a token (CMP AC33), and the caret
    /// while it is typed in, the text moved left so that the caret shows.
    fn field(&self, target: &ID2D1RenderTarget, field: Field, frame: &D2D_RECT_F, s: f32) {
        let Some(resources) = self.resources.as_ref() else { return };
        let typing = self.typing.as_ref().filter(|typing| typing.field == field);
        let radius = 4.0 * s;
        self.fill(target, frame, radius, FIELD);
        self.outline(target, frame, radius, if typing.is_some() { WHITE } else { OUTLINE }, s);
        let inner = D2D_RECT_F { left: frame.left + FIELD_PADDING * s, right: frame.right - FIELD_PADDING * s, ..*frame };
        let text = self.field_text(field).unwrap_or_default();
        let shown = shown_text(field, text);
        let Some(typing) = typing else {
            self.text(target, &shown, &resources.text, &inner, WHITE);
            return;
        };
        let wide: Vec<u16> = shown.encode_utf16().collect();
        let caret = caret_units(field, text, typing.caret);
        let height = inner.bottom - inner.top;
        let Ok(layout) = (unsafe { resources._factory.CreateTextLayout(&wide, &resources.text, f32::MAX / 4.0, height) }) else { return };
        let (mut x, mut y) = (0.0, 0.0);
        let mut metrics = DWRITE_HIT_TEST_METRICS::default();
        let _ = unsafe { layout.HitTestTextPosition(caret, false, &mut x, &mut y, &mut metrics) };
        let offset = (x - (inner.right - inner.left) + s).max(0.0);
        let Some(brush) = self.brush(WHITE) else { return };
        unsafe {
            target.PushAxisAlignedClip(&inner, D2D1_ANTIALIAS_MODE_ALIASED);
            target.DrawTextLayout(Vector2 { X: inner.left - offset, Y: inner.top }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            let caret_x = (inner.left - offset + x).round() + 0.5;
            let top = inner.top + 4.0 * s;
            let bottom = inner.bottom - 4.0 * s;
            target.DrawLine(Vector2 { X: caret_x, Y: top }, Vector2 { X: caret_x, Y: bottom }, &brush, s.max(1.0), None);
            target.PopAxisAlignedClip();
        }
    }

    fn button(&self, target: &ID2D1RenderTarget, label: &str, pill: &D2D_RECT_F, enabled: bool, s: f32) {
        let Some(resources) = self.resources.as_ref() else { return };
        self.fill(target, pill, PILL_HEIGHT * s / 2.0, PILL);
        self.text(target, label, &resources.center, pill, if enabled { WHITE } else { GREY });
    }

    /// The tick of a checked box, in black.
    fn tick(&self, target: &ID2D1RenderTarget, check: &D2D_RECT_F, s: f32) {
        let Some(brush) = self.brush(BLACK) else { return };
        let at = |x: f32, y: f32| Vector2 { X: check.left + x * s, Y: check.top + y * s };
        unsafe {
            target.DrawLine(at(3.0, 7.0), at(6.0, 10.0), &brush, 1.6 * s, None);
            target.DrawLine(at(6.0, 10.0), at(11.0, 4.0), &brush, 1.6 * s, None);
        }
    }

    fn fill(&self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
        if let Some(brush) = self.brush(color) {
            unsafe { target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: *rect, radiusX: radius, radiusY: radius }, &brush) };
        }
    }

    fn outline(&self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, radius: f32, color: D2D1_COLOR_F, s: f32) {
        if let Some(brush) = self.brush(color) {
            let half = 0.6 * s;
            let inset = D2D_RECT_F { left: rect.left + half, top: rect.top + half, right: rect.right - half, bottom: rect.bottom - half };
            unsafe { target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: inset, radiusX: radius, radiusY: radius }, &brush, 1.2 * s, None) };
        }
    }

    fn text(&self, target: &ID2D1RenderTarget, text: &str, format: &IDWriteTextFormat, rect: &D2D_RECT_F, color: D2D1_COLOR_F) {
        if let Some(brush) = self.brush(color) {
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe { target.DrawText(&wide, format, rect, &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL) };
        }
    }

    /// The one brush, set to `color`.
    fn brush(&self, color: D2D1_COLOR_F) -> Option<ID2D1SolidColorBrush> {
        let brush = self.resources.as_ref()?.brush.clone()?;
        unsafe { brush.SetColor(&color) };
        Some(brush)
    }

    /// The formats for `scale` and the brush (design "Rows").
    fn prepare(&mut self, target: &ID2D1RenderTarget, scale: f32) -> Result<()> {
        if self.resources.as_ref().is_none_or(|resources| resources.scale != scale) {
            let factory = crate::components::fonts::factory()?;
            let text = text_format(&factory, scale, false)?;
            let center = text_format(&factory, scale, false)?;
            unsafe { center.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)? };
            let wrap = text_format(&factory, scale, true)?;
            self.resources = Some(Resources { _factory: factory, scale, text, center, wrap, brush: None });
        }
        if let Some(resources) = self.resources.as_mut()
            && resources.brush.is_none()
        {
            resources.brush = Some(unsafe { target.CreateSolidColorBrush(&WHITE, None)? });
        }
        Ok(())
    }
}

/// The rows of GitLab's prompt (spec GLB, design "Settings").
fn prompt_rows(prompt: &Prompt) -> Vec<Row> {
    let mut rows = vec![Row::new(INDENT, Kind::Field { field: Field::Address, button: Some("Next") }, Some(Target::Prompt(PromptStep::Next)))];
    if prompt.base.is_some() {
        let (application, token) = way_checks(prompt.with_token);
        rows.push(Row::new(INDENT, Kind::Radio { label: "Application ID", checked: application }, Some(Target::Prompt(PromptStep::Way(false)))));
        rows.push(Row::new(INDENT, Kind::Radio { label: "Personal access token", checked: token }, Some(Target::Prompt(PromptStep::Way(true)))));
        if prompt.with_token {
            rows.push(Row::new(INDENT, Kind::Button { label: "Create a token" }, Some(Target::Prompt(PromptStep::TokenPage))));
            rows.push(Row::new(INDENT, Kind::Label { text: "Paste a token with the read_api scope:".into(), lines: 1, dim: false }, None));
            rows.push(Row::new(INDENT, Kind::Field { field: Field::Secret, button: Some("Add") }, Some(Target::Prompt(PromptStep::AddToken))));
        } else {
            rows.push(Row::new(INDENT, Kind::Label { text: application_description(), lines: DESCRIPTION_LINES, dim: true }, None));
            rows.push(Row::new(INDENT, Kind::Field { field: Field::Id, button: Some("Sign in") }, Some(Target::Prompt(PromptStep::SignIn))));
        }
    }
    if !prompt.status.is_empty() {
        rows.push(Row::new(INDENT, Kind::Label { text: prompt.status.clone(), lines: NOTE_LINES, dim: true }, None));
    }
    rows
}

/// The ignored items once the item at `position` is checked or unchecked
/// (spec GLB AC23).
fn ignored_after(items: &[(String, bool)], position: usize) -> Vec<String> {
    items
        .iter()
        .enumerate()
        .filter(|(index, (_, checked))| if *index == position { *checked } else { !*checked })
        .map(|(_, (item, _))| item.clone())
        .collect()
}

/// The code of a device sign-in; empty while it is asked for.
fn code_text(code: &str) -> String {
    if code.is_empty() { "Asking GitHub for a code…".to_string() } else { format!("Code: {code}") }
}

/// The application the administrator of a self-managed instance creates for
/// Notch (spec GLB AC36).
fn application_description() -> String {
    format!(
        "Ask your GitLab administrator to create an application: name Notch, redirect URI {}, Confidential unchecked, scope read_api. Then paste its application ID:",
        gitlab::REDIRECT_URI
    )
}

/// The checks of "Application ID" and "Personal access token": exactly one
/// (spec GLB AC35).
fn way_checks(with_token: bool) -> (bool, bool) {
    (!with_token, with_token)
}

/// What a field shows of its text: a token as dots (CMP AC33).
fn shown_text(field: Field, text: &str) -> String {
    match field {
        Field::Secret => "•".repeat(text.chars().count()),
        _ => text.to_string(),
    }
}

/// The caret's position in UTF-16 units of the shown text.
fn caret_units(field: Field, text: &str, caret: usize) -> u32 {
    let before = &text[..caret.min(text.len())];
    match field {
        Field::Secret => before.chars().count() as u32,
        _ => before.encode_utf16().count() as u32,
    }
}

/// The scroll within `[0, content − shown]`, in DIPs (CMP AC31).
fn clamp_scroll(scroll: f32, content: f32, shown: f32) -> f32 {
    scroll.min(content - shown).max(0.0)
}

/// The clipboard's text; empty when it holds none.
fn read_clipboard(hwnd: HWND) -> String {
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return String::new();
        }
        let mut text = String::new();
        if let Ok(handle) = GetClipboardData(CF_UNICODETEXT) {
            let memory = HGLOBAL(handle.0);
            let pointer = GlobalLock(memory) as *const u16;
            if !pointer.is_null() {
                // Up to the terminating zero, never past the memory block.
                let units = GlobalSize(memory) / size_of::<u16>();
                let mut length = 0;
                while length < units && *pointer.add(length) != 0 {
                    length += 1;
                }
                text = String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length));
                let _ = GlobalUnlock(memory);
            }
        }
        let _ = CloseClipboard();
        text
    }
}

fn text_format(factory: &IDWriteFactory, scale: f32, wrap: bool) -> Result<IDWriteTextFormat> {
    unsafe {
        let format = factory.CreateTextFormat(
            w!("Segoe UI Variable Text"),
            None,
            DWRITE_FONT_WEIGHT_REGULAR,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            FONT_SIZE * scale,
            w!("en-us"),
        )?;
        if wrap {
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        } else {
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let ellipsis = factory.CreateEllipsisTrimmingSign(&format)?;
            let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
            format.SetTrimming(&trimming, &ellipsis)?;
        }
        Ok(format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        let count = REGISTRY.len();
        Data {
            states: vec![true; count],
            options: vec![Vec::new(); count],
            accounts: vec![Vec::new(); count],
            texts: REGISTRY.iter().map(|descriptor| vec![String::new(); descriptor.extras.texts.len()]).collect(),
            items: vec![Vec::new(); count],
            codes: vec![None; count],
            entries: vec![Vec::new(); count],
            updates: None,
        }
    }

    /// The component with an editable list (spec GHB).
    fn with_entries() -> usize {
        REGISTRY.iter().position(|descriptor| descriptor.extras.entries.is_some()).unwrap()
    }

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

    #[test]
    fn keys_edit_the_field_at_the_caret() {
        // CMP AC29: typing, Backspace, Delete, Left, Right, Home, End, then Enter runs "Add".
        let data = data();
        let index = with_entries();
        let mut panel = Panel::new(&data, false);
        panel.type_in(Field::Entry(index));
        let hwnd = HWND::default();
        for unit in "owner/nam".encode_utf16() {
            assert_eq!(panel.char(unit, hwnd, &data), Key::Edited);
        }
        panel.char(0x08, hwnd, &data);
        assert_eq!(panel.entry_fields[index], "owner/na");
        panel.key_down(VK_HOME);
        panel.key_down(VK_DELETE);
        panel.key_down(VK_END);
        panel.char(u16::from(b'x'), hwnd, &data);
        panel.key_down(VK_LEFT);
        panel.key_down(VK_LEFT);
        panel.char(u16::from(b'-'), hwnd, &data);
        panel.key_down(VK_RIGHT);
        panel.char(u16::from(b'!'), hwnd, &data);
        assert_eq!(panel.entry_fields[index], "wner/n-a!x");
        // A character outside the basic plane, as two UTF-16 units.
        panel.key_down(VK_END);
        for unit in "é😀".encode_utf16() {
            panel.char(unit, hwnd, &data);
        }
        panel.char(0x08, hwnd, &data);
        assert_eq!(panel.entry_fields[index], "wner/n-a!xé");
        assert_eq!(panel.char(0x0D, hwnd, &data), Key::Ended(vec![Command::AddEntry(index, "wner/n-a!xé".into())]));
        assert!(!panel.is_typing());
        // Esc ends the typing without running the button.
        panel.type_in(Field::Entry(index));
        assert_eq!(panel.char(0x1B, hwnd, &data), Key::Ended(Vec::new()));
        // No field typed in: keys are not for the panel.
        assert_eq!(panel.char(u16::from(b'a'), hwnd, &data), Key::Ignored);
        assert_eq!(panel.key_down(VK_LEFT), Key::Ignored);
    }

    #[test]
    fn a_text_option_is_kept_when_the_typing_ends() {
        // CMP "Settings in the island": a text option is kept when its typing ends, once, when it changed.
        let data = data();
        let index = REGISTRY.iter().position(|descriptor| !descriptor.extras.texts.is_empty()).unwrap();
        let mut panel = Panel::new(&data, false);
        panel.type_in(Field::Text(index, 0));
        assert!(panel.end_typing(&data).is_empty());
        panel.type_in(Field::Text(index, 0));
        panel.char(u16::from(b'a'), HWND::default(), &data);
        assert_eq!(panel.close(&data), vec![Command::Text(index, 0, "a".into())]);
    }

    #[test]
    fn a_token_shows_as_dots() {
        // CMP AC33: only dots, one per character; the caret counts them.
        assert_eq!(shown_text(Field::Secret, "glpat-é1"), "••••••••");
        assert_eq!(caret_units(Field::Secret, "glpat-é1", "glpat-é".len()), 7);
        assert_eq!(shown_text(Field::Address, "https://x"), "https://x");
    }

    #[test]
    fn the_wheel_scrolls_within_the_panel() {
        // CMP AC31: from the first line to the last and back, no further.
        assert_eq!(clamp_scroll(-84.0, 1_000.0, 600.0), 0.0);
        assert_eq!(clamp_scroll(500.0, 1_000.0, 600.0), 400.0);
        assert_eq!(clamp_scroll(84.0, 1_000.0, 600.0), 84.0);
        // A panel that fits does not scroll.
        assert_eq!(clamp_scroll(84.0, 500.0, 600.0), 0.0);
        let data = data();
        let mut panel = Panel::new(&data, false);
        panel.shown = 100.0;
        panel.wheel(-120, &data);
        assert_eq!(panel.scroll, WHEEL_ROWS * ROW);
        panel.wheel(120 * 10, &data);
        assert_eq!(panel.scroll, 0.0);
    }

    /// The checkboxes of `rows`: label, checked, enabled, clickable.
    fn checks(rows: &[Row]) -> Vec<(String, bool, bool, bool)> {
        rows.iter()
            .filter_map(|row| match &row.kind {
                Kind::Check { label, checked, enabled } => Some((label.clone(), *checked, *enabled, row.target.is_some())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn one_checkbox_per_component_reflecting_its_state() {
        // CMP AC4: one checkbox per component, checked when enabled;
        // AC6, AC7: a click asks for the other state.
        let mut data = data();
        data.states = (0..REGISTRY.len()).map(|index| index % 2 == 0).collect();
        let mut panel = Panel::new(&data, false);
        let rows = panel.rows(&data);
        for (index, descriptor) in REGISTRY.iter().enumerate() {
            let enabled = data.states[index];
            let row = rows
                .iter()
                .find(|row| row.indent == 0.0 && matches!(&row.kind, Kind::Check { label, .. } if label == descriptor.name))
                .unwrap();
            assert!(matches!(row.kind, Kind::Check { checked, enabled: true, .. } if checked == enabled), "{}", descriptor.name);
            let target = row.target.clone().unwrap();
            assert_eq!(panel.run(target), vec![Command::Component(index, !enabled)]);
        }
    }

    #[test]
    fn options_are_dimmed_while_the_component_is_unchecked() {
        // CMP "Settings panel": an option is enabled only while its component is checked.
        let index = REGISTRY.iter().position(|descriptor| !descriptor.options.is_empty()).unwrap();
        let option = REGISTRY[index].options[0].name;
        let mut data = data();
        let panel = Panel::new(&data, false);
        let find = |rows: &[Row]| checks(rows).into_iter().find(|(label, ..)| label == option).unwrap();
        let (_, _, enabled, clickable) = find(&panel.rows(&data));
        assert!(enabled && clickable);
        data.states[index] = false;
        let (_, _, enabled, clickable) = find(&panel.rows(&data));
        assert!(!enabled && !clickable);
    }

    #[test]
    fn accounts_are_listed_with_remove_then_add_account() {
        // CMP AC17: each address with "Remove", then "Add account"; AC19: "Remove" removes that account.
        let index = REGISTRY.iter().position(|descriptor| descriptor.accounts).unwrap();
        let mut data = data();
        data.accounts[index] = vec!["a@example.com".into(), "b@example.com".into()];
        let mut panel = Panel::new(&data, false);
        let rows = panel.rows(&data);
        let own: Vec<&Row> = rows
            .iter()
            .filter(|row| {
                matches!(&row.target, Some(Target::RemoveAccount(i, _)) | Some(Target::AddAccount(i)) if *i == index)
            })
            .collect();
        assert_eq!(own.len(), 3);
        for (row, address) in own.iter().zip(["a@example.com", "b@example.com"]) {
            assert!(matches!(&row.kind, Kind::Pair { text, button: "Remove", enabled: true } if text == address));
        }
        assert!(matches!(own[2].kind, Kind::Button { label: "Add account" }));
        let remove = own[0].target.clone().unwrap();
        assert_eq!(panel.run(remove), vec![Command::RemoveAccount(index, "a@example.com".into())]);
        assert_eq!(panel.run(Target::AddAccount(index)), vec![Command::AddAccount(index)]);
        // Unchecked: no account row.
        data.states[index] = false;
        assert!(!panel.rows(&data).iter().any(|row| matches!(&row.target, Some(Target::RemoveAccount(i, _)) if *i == index)));
    }

    #[test]
    fn start_at_sign_in_and_check_for_updates() {
        // CMP AC12 to AC14: "Start at sign-in" shows the state read on opening, a click asks for the other;
        // AC20, AC21: "Check for updates" only in an installed copy.
        let mut data = data();
        let mut panel = Panel::new(&data, true);
        let rows = checks(&panel.rows(&data));
        assert!(rows.contains(&("Start at sign-in".into(), true, true, true)));
        assert!(!rows.iter().any(|(label, ..)| label == "Check for updates"));
        assert_eq!(panel.run(Target::Autostart), vec![Command::Autostart(false)]);
        panel.set_autostart(false);
        assert!(checks(&panel.rows(&data)).contains(&("Start at sign-in".into(), false, true, true)));
        data.updates = Some(true);
        assert!(checks(&panel.rows(&data)).contains(&("Check for updates".into(), true, true, true)));
        assert_eq!(panel.run(Target::Updates(false)), vec![Command::CheckUpdates(false)]);
    }

    #[test]
    fn the_panel_keeps_its_state_across_a_collapse() {
        // CMP AC27: the scroll, the typed text and the field being typed in stay; the resources go.
        let data = data();
        let index = with_entries();
        let mut panel = Panel::new(&data, false);
        panel.scroll = 84.0;
        panel.type_in(Field::Entry(index));
        for unit in "owner/name".encode_utf16() {
            panel.char(unit, HWND::default(), &data);
        }
        panel.release();
        assert!(panel.resources.is_none() && panel.targets.is_empty());
        assert_eq!(panel.scroll, 84.0);
        assert_eq!(panel.entry_fields[index], "owner/name");
        assert!(panel.is_typing());
    }

    #[test]
    fn unchecking_an_item_ignores_it() {
        // GLB AC23: the unchecked items are the ignored ones.
        let items = vec![("a".to_string(), true), ("b".to_string(), false), ("c".to_string(), true)];
        assert_eq!(ignored_after(&items, 0), vec!["a".to_string(), "b".to_string()]);
        assert_eq!(ignored_after(&items, 1), Vec::<String>::new());
    }
}
