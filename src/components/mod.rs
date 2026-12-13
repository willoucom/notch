//! Island components (spec CMP, extended by spec OTK).
//!
//! A component is either enabled (`Some`, an instance exists) or disabled
//! (`None`, nothing exists). Disabling drops the instance, and each component
//! releases everything it owns in `Drop`: a disabled component costs nothing.
//!
//! The island shape is split into the row (top strip, `COLLAPSED` high; the
//! whole shape when no component has a body) and the body below it, where
//! each component gets a slice of the height it asks for.

pub mod calendar;
pub mod clock;
pub mod fonts;
pub mod gmail;
pub mod github;
pub mod github_issues;
pub mod gitlab;
pub mod google_calendar;
pub mod issues;
pub mod kanban_board;
pub mod list;
pub mod mailbox;
pub mod notifications;
pub mod outlook365;
pub mod outlook365_calendar;
pub mod pin;
#[cfg(debug_assertions)]
pub mod simulated_mailbox;
pub mod tabs;

use std::any::Any;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::Result;

use notifications::{CARD_HEIGHT, Notification, Notifications, Sender};
use pin::Pin;
use tabs::{Headers, Tab};

/// Posted by a component (from any thread) to the island window:
/// `wparam` = slot and generation, `lparam` = boxed payload.
pub const WM_COMPONENT: u32 = WM_APP + 2;

/// Space between the row's right edge and the first indicator, in DIPs,
/// collapsed then expanded.
const SLOT_PADDING: (f32, f32) = (12.0, 20.0);
/// Space between two indicators, in DIPs.
const SLOT_GAP: f32 = 8.0;
/// Space between two non-empty bodies, in DIPs.
const BODY_SPACING: f32 = 8.0;

/// What a component needs to draw one frame. Rectangles are in physical pixels.
pub struct Frame {
    /// Visible top strip of the shape (the whole visible shape when no
    /// component has a body).
    pub row: D2D_RECT_F,
    /// This component's indicator area, at the right of the row.
    pub slot: D2D_RECT_F,
    /// This component's area below the row, laid out for the fully expanded
    /// shape (the island clips what is not visible yet). Empty without a body.
    pub body: D2D_RECT_F,
    /// The island shows its expanded shape.
    pub expanded: bool,
    pub scale: f32,
    /// The row of tab headers, when shown (SKL "Tabs").
    pub headers: Option<D2D_RECT_F>,
    /// The pin, when shown: pushed in (SKL "Minimizing to a line").
    pub pin: Option<bool>,
    /// The gear, when shown: highlighted while the settings panel is shown
    /// (CMP "Settings in the island").
    pub gear: Option<bool>,
    /// The update icon is shown (UPD "Update icon").
    pub update: bool,
    /// The area of a component tab, below the headers; unused on "Home".
    pub tab: D2D_RECT_F,
}

#[derive(Clone, Copy)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn within(self, rect: &D2D_RECT_F) -> bool {
        self.x >= rect.left && self.x < rect.right && self.y >= rect.top && self.y < rect.bottom
    }
}

#[derive(Clone, Copy)]
pub enum SystemEvent {
    TimeChanged,
    Resumed,
    ScaleChanged(f32),
}

/// What the island must do after a component handled something.
#[derive(Default)]
pub struct Response {
    pub redraw: bool,
    /// A body height or an indicator width changed (implies a redraw).
    pub relayout: bool,
    /// To show in the island (spec NTF). `Components` moves them to the
    /// waiting line: a response returned to the island holds none.
    pub notifications: Vec<Notification>,
    /// The component's account list changed (spec CMP, AC18 and AC19).
    pub accounts: bool,
    /// The component's kept lists (`Component::lists`) changed: they are saved.
    pub lists: bool,
    /// The id of the component whose "Add account" starts in the settings
    /// panel, enabling it first when it is disabled (spec GHI, design D3).
    pub sign_in: Option<&'static str>,
}

impl Response {
    pub const NONE: Self = Self { redraw: false, relayout: false, notifications: Vec::new(), accounts: false, lists: false, sign_in: None };
    // Spelled out: a constant cannot drop the rest of `NONE` (`..Self::NONE`).
    pub const REDRAW: Self = Self { redraw: true, relayout: false, notifications: Vec::new(), accounts: false, lists: false, sign_in: None };
    pub const RELAYOUT: Self = Self { redraw: false, relayout: true, notifications: Vec::new(), accounts: false, lists: false, sign_in: None };

    pub fn merge(mut self, mut other: Self) -> Self {
        self.notifications.append(&mut other.notifications);
        Self {
            redraw: self.redraw | other.redraw,
            relayout: self.relayout | other.relayout,
            accounts: self.accounts | other.accounts,
            lists: self.lists | other.lists,
            sign_in: self.sign_in.or(other.sign_in),
            ..self
        }
    }
}

/// Posts payloads to the component's `on_message` on the UI thread. Plain
/// integers: can be sent to another thread.
#[derive(Clone, Copy)]
pub struct Poster {
    hwnd: isize,
    wparam: usize,
}

impl Poster {
    /// Returns false when the island window is gone.
    pub fn post(&self, payload: Box<dyn Any + Send>) -> bool {
        let raw = Box::into_raw(Box::new(payload));
        let posted = unsafe {
            PostMessageW(Some(HWND(self.hwnd as *mut _)), WM_COMPONENT, WPARAM(self.wparam), LPARAM(raw as isize))
        };
        if posted.is_err() {
            // SAFETY: not posted, so still owned here.
            drop(unsafe { Box::from_raw(raw) });
            return false;
        }
        true
    }
}

/// Takes back the payload of a `WM_COMPONENT` message.
///
/// # Safety
/// `lparam` must come from a `WM_COMPONENT` message, and be taken once.
pub unsafe fn take_payload(lparam: LPARAM) -> Box<dyn Any + Send> {
    unsafe { *Box::from_raw(lparam.0 as *mut Box<dyn Any + Send>) }
}

/// Resources lent by the island to a component.
pub struct Host {
    hwnd: isize,
    /// The component's own `WM_TIMER` id on the island window.
    pub timer_id: usize,
    pub scale: f32,
    /// State of each of the descriptor's options.
    pub options: Vec<bool>,
    /// Value of each of the descriptor's text options (`Extras::texts`).
    pub texts: Vec<String>,
    /// The items the user unchecked in the panel (`Extras::items`).
    pub ignored: Vec<String>,
    /// The kept entries of `Extras::entries` and of `Extras::memory`.
    pub entries: Vec<String>,
    pub memory: Vec<String>,
    /// Enabled by the user in the settings panel, not restored at launch.
    pub by_user: bool,
    pub poster: Poster,
}

impl Host {
    pub fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut _)
    }
}

/// Side of the row where a component's indicator sits.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
}

/// How urgent a calendar indicator is (spec CAL, AC11). Ordered from the most
/// urgent: an event about to start (its UTC start, the earlier first), then
/// one in progress.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Urgency {
    Soon(u64),
    Now,
}

/// Index of the most urgent indicator; at equal urgency, the first one
/// (`REGISTRY` order, which is the settings panel order).
fn most_urgent(urgencies: impl Iterator<Item = Option<Urgency>>) -> Option<usize> {
    urgencies.enumerate().filter_map(|(index, urgency)| urgency.map(|urgency| (urgency, index))).min().map(|(_, index)| index)
}

pub trait Component {
    /// Draws into the island, after the shape, on every island frame.
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame);

    /// Width of the indicator in the row, in DIPs (0: none).
    fn row_width(&self) -> f32 {
        0.0
    }

    /// Side of the row where the indicator sits.
    fn row_side(&self) -> Side {
        Side::Right
    }

    /// Urgency of a calendar indicator: only the most urgent one is shown
    /// (spec CAL, AC11). `None` for every other indicator.
    fn urgency(&self) -> Option<Urgency> {
        None
    }

    /// Height of the body in the expanded island, in DIPs (0: none).
    fn body_height(&self) -> f32 {
        0.0
    }

    /// The component's own timer fired.
    fn on_timer(&mut self) -> Response {
        Response::NONE
    }

    fn on_event(&mut self, _event: SystemEvent) -> Response {
        Response::NONE
    }

    /// Click (button released) at a point of the island, in physical pixels.
    fn on_click(&mut self, _point: Point) -> Response {
        Response::NONE
    }

    /// Mouse moved over the island (`None`: it left).
    fn on_hover(&mut self, _point: Option<Point>) -> Response {
        Response::NONE
    }

    /// A payload posted through `Host::poster`.
    fn on_message(&mut self, _payload: Box<dyn Any + Send>) -> Response {
        Response::NONE
    }

    fn on_option(&mut self, _option: usize, _value: bool) -> Response {
        Response::NONE
    }

    /// The user disables the component; it is dropped right after. Not
    /// called when Notch quits, which drops every component too.
    fn on_disable(&mut self) {}

    /// Addresses of the signed-in accounts, in the component's order
    /// (`Descriptor::accounts`, spec CMP AC17).
    fn accounts(&self) -> Vec<String> {
        Vec::new()
    }

    /// "Add account" in the settings panel (CMP AC18).
    fn add_account(&mut self) -> Response {
        Response::NONE
    }

    /// "Remove" in the settings panel (CMP AC19).
    fn remove_account(&mut self, _address: &str) -> Response {
        Response::NONE
    }

    /// The header of the component's own tab in the expanded island; `None`:
    /// no tab (SKL "Tabs").
    fn tab_title(&self) -> Option<String> {
        None
    }

    /// The tab's size in DIPs: the island's width, and the height of the
    /// content below the headers; each at most `max`.
    fn tab_size(&self, _max: (f32, f32)) -> (f32, f32) {
        (0.0, 0.0)
    }

    /// Draws the tab's content in `rect` (physical pixels).
    fn draw_tab(&mut self, _target: &ID2D1RenderTarget, _rect: &D2D_RECT_F, _scale: f32) {}

    /// Click on the tab's content, in physical pixels.
    fn on_tab_click(&mut self, _point: Point) -> Response {
        Response::NONE
    }

    /// The tab is no longer shown: what only it needed is released.
    fn on_tab_closed(&mut self) {}

    /// The island is about to make a new Direct2D factory (SKL design D10):
    /// every brush made from the current render target is released, and made
    /// again at the next frame.
    fn release_device_resources(&mut self) {}

    /// A text option changed in the settings panel.
    fn on_text(&mut self, _text: usize, _value: &str) -> Response {
        Response::NONE
    }

    /// The items the component knows now, for the panel's list (`Extras::items`).
    fn items(&self) -> Vec<String> {
        Vec::new()
    }

    /// The user unchecked or checked items in the panel: `ignored` holds the unchecked ones.
    fn on_ignored(&mut self, _ignored: &[String]) -> Response {
        Response::NONE
    }

    /// "Add account" filled in the panel's prompt (see `take_prompt`).
    fn add_account_with(&mut self, _request: AccountRequest) -> Response {
        Response::NONE
    }

    /// The result of the last "Add account" since the previous call: `Err`
    /// holds the text the panel shows.
    fn take_add_result(&mut self) -> Option<std::result::Result<(), String>> {
        None
    }

    /// The panel's prompt to open for a new sign-in of an account: its
    /// instance's address, and whether it uses a personal access token.
    fn take_prompt(&mut self) -> Option<(String, bool)> {
        None
    }

    /// The code to type on the sign-in page of a device flow (GHB): `Some("")`
    /// while it is being asked for, `None` when no sign-in is waiting.
    fn sign_in_code(&self) -> Option<String> {
        None
    }

    /// The entries of `Extras::entries`: the kept value and the panel's label.
    fn entries(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// "Add" next to the entries' field; the result comes back through
    /// `take_entry_result`.
    fn add_entry(&mut self, _text: &str) -> Response {
        Response::NONE
    }

    /// "Remove" on an entry: its kept value.
    fn remove_entry(&mut self, _entry: &str) -> Response {
        Response::NONE
    }

    /// The result of the last "Add" since the previous call: `Err` holds the
    /// text the panel shows.
    fn take_entry_result(&mut self) -> Option<std::result::Result<(), String>> {
        None
    }

    /// What is kept of `Extras::entries` and `Extras::memory`.
    fn lists(&self) -> (Vec<String>, Vec<String>) {
        (Vec::new(), Vec::new())
    }
}

/// The results of "Add account" by component, and the prompt to open:
/// component, address, personal access token.
pub type PanelRequests = (Vec<(usize, std::result::Result<(), String>)>, Option<(usize, String, bool)>);

/// What the panel's "Add account" prompt asks for (spec GLB "Accounts and access").
#[derive(Clone, Debug, PartialEq)]
pub enum AccountRequest {
    /// The browser sign-in of an instance whose application Notch knows (GitLab.com).
    SignIn { address: String },
    /// The browser sign-in with the application ID of a self-managed instance.
    Application { address: String, id: String },
    /// A personal access token of a self-managed instance.
    Token { address: String, token: String },
}

/// A text option of a component, shown as a text field in the panel.
pub struct TextDescriptor {
    /// Key in the settings file, after `<component id>.`.
    pub id: &'static str,
    pub name: &'static str,
}

/// What a component adds to the settings panel besides its options and accounts.
pub struct Extras {
    pub texts: &'static [TextDescriptor],
    /// The label of a list of items with a checkbox each, kept as the
    /// unchecked ones under `<component id>.ignored`; `None`: no list.
    pub items: Option<&'static str>,
    /// An editable list: a field, "Add", then one row per entry with
    /// "Remove" (spec GHB "Watched repositories"); `None`: no list.
    pub entries: Option<ListDescriptor>,
    /// Key of a list the component keeps for itself, not shown (GHB
    /// `github.opened`); forgotten when the user disables the component.
    pub memory: Option<&'static str>,
}

impl Extras {
    pub const NONE: Self = Self { texts: &[], items: None, entries: None, memory: None };
}

/// An editable list of a component, kept under `<component id>.<id>`.
pub struct ListDescriptor {
    pub id: &'static str,
    pub name: &'static str,
}

pub struct OptionDescriptor {
    /// Key in the settings file, after `<component id>.`.
    pub id: &'static str,
    /// Label in the settings panel.
    pub name: &'static str,
    pub default: bool,
}

pub struct Descriptor {
    /// Stable key in the settings file.
    pub id: &'static str,
    /// Label in the settings panel.
    pub name: &'static str,
    /// State when the settings file does not mention the component.
    pub enabled_by_default: bool,
    pub options: &'static [OptionDescriptor],
    /// Signs in to several accounts, listed in the settings panel (CMP AC17).
    pub accounts: bool,
    pub extras: Extras,
    pub create: fn(Host) -> Result<Box<dyn Component>>,
}

/// Every component the application knows, in display order
/// (indicators are laid out from the right edge in this order).
pub static REGISTRY: &[Descriptor] =
    &[
        clock::DESCRIPTOR,
        outlook365::DESCRIPTOR,
        gmail::DESCRIPTOR,
        outlook365_calendar::DESCRIPTOR,
        google_calendar::DESCRIPTOR,
        gitlab::DESCRIPTOR,
        github::DESCRIPTOR,
        // Just after GitHub, whose accounts it reads (spec GHI, design D8).
        github_issues::DESCRIPTOR,
    ];

/// Timer ids below this value belong to the island itself.
const TIMER_BASE: usize = 100;

pub struct Components {
    slots: Vec<Option<Box<dyn Component>>>,
    /// Option states, kept whether the component is enabled or not.
    options: Vec<Vec<bool>>,
    /// Text option values and ignored items, kept the same way.
    texts: Vec<Vec<String>>,
    ignored: Vec<Vec<String>>,
    /// The kept lists of `Extras::entries` and `Extras::memory`, kept the same way.
    lists: Vec<(Vec<String>, Vec<String>)>,
    /// Incremented at each creation, so that a message posted by a dropped
    /// instance never reaches a later one.
    generations: Vec<u16>,
    notifications: Notifications,
    /// Debug builds: the simulated mailboxes, after the registered components
    /// (spec SKL, AC30 to AC34). Empty without `--simulate-mail`.
    #[cfg(debug_assertions)]
    extra: Vec<simulated_mailbox::SimulatedMailbox>,
    /// Debug builds: last step of the mail scenario played.
    #[cfg(debug_assertions)]
    mail_step: u32,
    /// The tab shown in the expanded island (SKL "Tabs").
    tab: Tab,
    /// The last tab `switch_tab` showed (spec GHI, design D7).
    measured: Tab,
    headers: Option<Headers>,
    /// Lives as long as `headers` (CMP AC10); draws the gear too.
    pin: Option<Pin>,
    /// The settings panel is shown in the place of a tab (CMP design
    /// "Settings in the island", D2).
    settings: bool,
}

impl Components {
    pub fn new(options: Vec<Vec<bool>>, texts: Vec<Vec<String>>, ignored: Vec<Vec<String>>, lists: Vec<(Vec<String>, Vec<String>)>) -> Self {
        let mut lists = lists;
        lists.resize(REGISTRY.len(), Default::default());
        Self {
            slots: REGISTRY.iter().map(|_| None).collect(),
            options,
            texts,
            ignored,
            lists,
            generations: vec![0; REGISTRY.len()],
            notifications: Notifications::default(),
            #[cfg(debug_assertions)]
            extra: Vec::new(),
            #[cfg(debug_assertions)]
            mail_step: 0,
            tab: None,
            measured: None,
            headers: None,
            pin: None,
            settings: false,
        }
    }

    /// The settings panel is shown, or no longer: while it is, the component
    /// tab shown is closed, the bodies are not drawn, no header is
    /// highlighted and the components get no click (CMP AC24).
    pub fn set_settings(&mut self, shown: bool) {
        if shown {
            self.close_tab();
        }
        self.settings = shown;
    }

    /// What the settings panel shows of the components, and "Check for updates".
    pub fn panel_data(&self, updates: Option<bool>) -> crate::settings::panel::Data {
        crate::settings::panel::Data {
            states: self.states(),
            options: self.options.clone(),
            accounts: self.accounts(),
            texts: self.texts.clone(),
            items: self.items(),
            codes: self.sign_in_codes(),
            entries: self.entries(),
            updates,
        }
    }

    /// The header under a point of the last frame.
    pub fn header_hit(&self, point: Point) -> Option<Tab> {
        self.headers.as_ref().and_then(|headers| headers.hit(point))
    }

    /// Shows a tab, as a click on its header (SKL AC37, CMP AC25).
    pub fn show_tab(&mut self, tab: Tab) -> Response {
        if tab == self.tab {
            return Response::NONE;
        }
        self.close_tab();
        self.tab = tab;
        Response::RELAYOUT
    }

    /// Whether a point of the last frame is on the gear (CMP AC24, AC25).
    pub fn gear_hit(&self, point: Point) -> bool {
        self.pin.as_ref().is_some_and(|pin| pin.gear_hit(point))
    }

    /// Whether a point of the last frame is on the update icon (UPD AC16).
    pub fn update_hit(&self, point: Point) -> bool {
        self.pin.as_ref().is_some_and(|pin| pin.update_hit(point))
    }

    /// Every component instance: the registered ones, then (debug builds) the
    /// simulated mailboxes.
    fn all(&self) -> impl Iterator<Item = &dyn Component> + '_ {
        let all = self.slots.iter().flatten().map(|component| component.as_ref());
        #[cfg(debug_assertions)]
        let all = all.chain(self.extra.iter().map(|component| component as &dyn Component));
        all
    }

    fn all_mut(&mut self) -> impl Iterator<Item = &mut (dyn Component + 'static)> + '_ {
        let all = self.slots.iter_mut().flatten().map(|component| component.as_mut());
        #[cfg(debug_assertions)]
        let all = all.chain(self.extra.iter_mut().map(|component| component as &mut dyn Component));
        all
    }

    pub fn states(&self) -> Vec<bool> {
        self.slots.iter().map(Option::is_some).collect()
    }

    pub fn options(&self) -> &[Vec<bool>] {
        &self.options
    }

    pub fn texts(&self) -> &[Vec<String>] {
        &self.texts
    }

    pub fn ignored(&self) -> &[Vec<String>] {
        &self.ignored
    }

    pub fn lists(&self) -> &[(Vec<String>, Vec<String>)] {
        &self.lists
    }

    /// Takes the kept lists of the enabled components, after a response
    /// with `lists` (spec GHB "Settings").
    pub fn sync_lists(&mut self) {
        for (slot, kept) in self.slots.iter().zip(self.lists.iter_mut()) {
            if let Some(component) = slot {
                *kept = component.lists();
            }
        }
    }

    /// The code of a device sign-in waiting, for each `REGISTRY` entry.
    pub fn sign_in_codes(&self) -> Vec<Option<String>> {
        self.slots.iter().map(|slot| slot.as_ref().and_then(|component| component.sign_in_code())).collect()
    }

    /// The editable list entries of each `REGISTRY` entry: kept value and label.
    pub fn entries(&self) -> Vec<Vec<(String, String)>> {
        self.slots.iter().map(|slot| slot.as_ref().map(|component| component.entries()).unwrap_or_default()).collect()
    }

    pub fn add_entry(&mut self, index: usize, text: &str) -> Response {
        let response = match self.slots.get_mut(index).and_then(Option::as_mut) {
            Some(component) => component.add_entry(text),
            None => Response::NONE,
        };
        self.notifications.take(Sender::Component(index), response)
    }

    pub fn remove_entry(&mut self, index: usize, entry: &str) -> Response {
        let response = match self.slots.get_mut(index).and_then(Option::as_mut) {
            Some(component) => component.remove_entry(entry),
            None => Response::NONE,
        };
        self.notifications.take(Sender::Component(index), response)
    }

    /// The results of "Add" in the editable lists since the previous call.
    pub fn take_entry_results(&mut self) -> Vec<(usize, std::result::Result<(), String>)> {
        let results = self.slots.iter_mut().enumerate();
        results.filter_map(|(index, slot)| Some((index, slot.as_mut()?.take_entry_result()?))).collect()
    }

    /// Stores a text option and tells the component when it is enabled.
    /// `None` when the text option does not exist or did not change.
    pub fn set_text(&mut self, index: usize, text: usize, value: &str) -> Option<Response> {
        let stored = self.texts.get_mut(index)?.get_mut(text)?;
        if stored == value {
            return None;
        }
        *stored = value.to_string();
        let response = match self.slots[index].as_mut() {
            Some(component) => component.on_text(text, value),
            None => Response::NONE,
        };
        Some(self.notifications.take(Sender::Component(index), response))
    }

    /// Stores the ignored items and tells the component when it is enabled.
    pub fn set_ignored(&mut self, index: usize, ignored: Vec<String>) -> Option<Response> {
        let stored = self.ignored.get_mut(index)?;
        *stored = ignored;
        let response = match self.slots[index].as_mut() {
            Some(component) => component.on_ignored(stored),
            None => Response::NONE,
        };
        Some(self.notifications.take(Sender::Component(index), response))
    }

    /// The panel's item list of every `REGISTRY` entry: the items the enabled
    /// component knows and the ignored ones, sorted, each with its checkbox
    /// state (checked: shown).
    pub fn items(&self) -> Vec<Vec<(String, bool)>> {
        self.slots
            .iter()
            .zip(&self.ignored)
            .map(|(slot, ignored)| match slot {
                Some(component) => item_list(component.items(), ignored),
                None => Vec::new(),
            })
            .collect()
    }

    pub fn add_account_with(&mut self, index: usize, request: AccountRequest) -> Response {
        let response = match self.slots.get_mut(index).and_then(Option::as_mut) {
            Some(component) => component.add_account_with(request),
            None => Response::NONE,
        };
        self.notifications.take(Sender::Component(index), response)
    }

    /// The results of "Add account" and the prompts to open since the previous call.
    pub fn take_panel_requests(&mut self) -> PanelRequests {
        let mut results = Vec::new();
        let mut prompt = None;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if let Some(component) = slot {
                results.extend(component.take_add_result().map(|result| (index, result)));
                if let Some((address, token)) = component.take_prompt() {
                    prompt = Some((index, address, token));
                }
            }
        }
        (results, prompt)
    }

    /// Creates or drops the component at `index`. Returns true when the state changed.
    pub fn set_enabled(&mut self, index: usize, enabled: bool, hwnd: HWND, scale: f32, by_user: bool) -> Result<bool> {
        let Some(slot) = self.slots.get_mut(index) else {
            return Ok(false);
        };
        match (enabled, slot.is_some()) {
            (true, false) => {
                let generation = self.generations[index].wrapping_add(1);
                self.generations[index] = generation;
                let hwnd = hwnd.0 as isize;
                let host = Host {
                    hwnd,
                    timer_id: TIMER_BASE + index,
                    scale,
                    options: self.options[index].clone(),
                    texts: self.texts[index].clone(),
                    ignored: self.ignored[index].clone(),
                    entries: self.lists[index].0.clone(),
                    memory: self.lists[index].1.clone(),
                    by_user,
                    poster: Poster { hwnd, wparam: index | (generation as usize) << 16 },
                };
                *slot = Some((REGISTRY[index].create)(host)?);
                Ok(true)
            }
            (false, true) => {
                if let Some(component) = slot.as_mut() {
                    component.on_disable();
                }
                *slot = None;
                // What the component kept for itself goes with it; its entries stay (GHB AC27).
                self.lists[index].1.clear();
                // The island shows "Home" instead (SKL AC40).
                if self.tab == Some(index) {
                    self.tab = None;
                }
                // No component left: no DirectWrite factory either (CMP AC10).
                if self.all().next().is_none() {
                    self.headers = None;
                    self.pin = None;
                }
                self.notifications.drop_sender(Sender::Component(index));
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Stores an option and tells the component when it is enabled.
    /// `None` when the option does not exist.
    pub fn set_option(&mut self, index: usize, option: usize, value: bool) -> Option<Response> {
        *self.options.get_mut(index)?.get_mut(option)? = value;
        let response = match self.slots[index].as_mut() {
            Some(component) => component.on_option(option, value),
            None => Response::NONE,
        };
        Some(self.notifications.take(Sender::Component(index),response))
    }

    pub fn is_enabled(&self, index: usize) -> bool {
        self.slots.get(index).is_some_and(Option::is_some)
    }

    /// Accounts of every `REGISTRY` entry (empty when disabled).
    pub fn accounts(&self) -> Vec<Vec<String>> {
        self.slots.iter().map(|slot| slot.as_ref().map(|component| component.accounts()).unwrap_or_default()).collect()
    }

    pub fn add_account(&mut self, index: usize) -> Response {
        let response = match self.slots.get_mut(index).and_then(Option::as_mut) {
            Some(component) => component.add_account(),
            None => Response::NONE,
        };
        self.notifications.take(Sender::Component(index),response)
    }

    pub fn remove_account(&mut self, index: usize, address: &str) -> Response {
        let response = match self.slots.get_mut(index).and_then(Option::as_mut) {
            Some(component) => component.remove_account(address),
            None => Response::NONE,
        };
        self.notifications.take(Sender::Component(index),response)
    }

    /// Routes a `WM_TIMER`. `None` when the id belongs to no component.
    pub fn on_timer(&mut self, timer_id: usize) -> Option<Response> {
        let index = timer_id.checked_sub(TIMER_BASE)?;
        let response = self.slots.get_mut(index)?.as_mut()?.on_timer();
        Some(self.notifications.take(Sender::Component(index),response))
    }

    /// Calls `f` on every component and moves their notifications to the
    /// waiting line, tagged with their sender (spec NTF).
    fn each(&mut self, mut f: impl FnMut(&mut dyn Component) -> Response) -> Response {
        let mut response = Response::NONE;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if let Some(component) = slot {
                let own = f(component.as_mut());
                response = response.merge(self.notifications.take(Sender::Component(index),own));
            }
        }
        #[cfg(debug_assertions)]
        for component in self.extra.iter_mut() {
            let own = f(component);
            response = response.merge(self.notifications.take(Sender::Simulation,own));
        }
        response
    }

    pub fn on_event(&mut self, event: SystemEvent) -> Response {
        if let SystemEvent::ScaleChanged(scale) = event {
            self.notifications.rescale(scale);
        }
        self.each(|component| component.on_event(event))
    }

    /// Whether a point of the last frame is on the pin (SKL AC46, AC47).
    pub fn pin_hit(&self, point: Point) -> bool {
        self.pin.as_ref().is_some_and(|pin| pin.hit(point))
    }

    /// While a notification is shown, the components' bodies are not drawn and
    /// have no click target: only the card reacts.
    pub fn on_click(&mut self, point: Point) -> Response {
        // The island hands the panel's clicks to the panel (CMP D2); a
        // notification, shown in its place, still gets its own.
        if self.settings && !self.notifications.is_shown() {
            return Response::NONE;
        }
        // A header shows its tab at once (SKL AC37).
        if let Some(tab) = self.header_hit(point) {
            return self.show_tab(tab);
        }
        // On a component tab, its content alone takes the clicks.
        if let Some(index) = self.tab {
            let response = match self.slots.get_mut(index).and_then(Option::as_mut) {
                Some(component) => component.on_tab_click(point),
                None => Response::NONE,
            };
            return self.notifications.take(Sender::Component(index), response);
        }
        self.notifications.on_click(point);
        self.each(|component| component.on_click(point))
    }

    pub fn on_hover(&mut self, point: Option<Point>) -> Response {
        if self.settings && !self.notifications.is_shown() {
            return Response::NONE;
        }
        if let Some(index) = self.tab {
            let response = match self.slots.get_mut(index).and_then(Option::as_mut) {
                Some(component) => component.on_hover(point),
                None => Response::NONE,
            };
            return self.notifications.take(Sender::Component(index), response);
        }
        let mut response = self.each(|component| component.on_hover(point));
        response.redraw |= self.notifications.on_hover(point);
        response
    }

    /// Routes a `WM_COMPONENT` payload; dropped when its sender no longer exists.
    pub fn on_message(&mut self, wparam: WPARAM, payload: Box<dyn Any + Send>) -> Response {
        let index = wparam.0 & 0xFFFF;
        let generation = (wparam.0 >> 16) as u16;
        if self.generations.get(index) != Some(&generation) {
            return Response::NONE;
        }
        let response = match self.slots.get_mut(index).and_then(Option::as_mut) {
            Some(component) => component.on_message(payload),
            None => Response::NONE,
        };
        self.notifications.take(Sender::Component(index),response)
    }

    /// Body height in DIPs: the notification card when `notification` and one
    /// is shown, otherwise the sum of the component bodies and the spacing
    /// between them.
    pub fn body_height(&self, notification: bool) -> f32 {
        if notification {
            return if self.notifications.is_shown() { CARD_HEIGHT } else { 0.0 };
        }
        let heights = self.all().map(|component| component.body_height());
        let (total, count) = heights.filter(|h| *h > 0.0).fold((0.0, 0), |(total, count), h| (total + h, count + 1));
        total + BODY_SPACING * (count.max(1) - 1) as f32
    }

    /// The size in DIPs of the component tab shown (see `Component::tab_size`);
    /// `None` on "Home".
    pub fn tab_size(&self, max: (f32, f32)) -> Option<(f32, f32)> {
        let index = self.tab?;
        Some(self.slots.get(index)?.as_ref()?.tab_size(max))
    }

    /// `--measure-tabs` (SKL AC42): shows the component tab after the last one
    /// it showed, in header order, as a click on its header would, so that
    /// every tab is shown in turn (spec GHI, design D7); or "Home" when a
    /// component tab is shown.
    pub fn switch_tab(&mut self) -> Response {
        if self.close_tab() {
            return Response::RELAYOUT;
        }
        let tabs: Vec<usize> =
            self.slots.iter().enumerate().filter(|(_, slot)| slot.as_ref().is_some_and(|component| component.tab_title().is_some())).map(|(index, _)| index).collect();
        let Some(&first) = tabs.first() else { return Response::NONE };
        let next = self.measured.and_then(|last| tabs.iter().copied().find(|&index| index > last)).unwrap_or(first);
        self.tab = Some(next);
        self.measured = Some(next);
        Response::RELAYOUT
    }

    /// Goes back to "Home" (SKL AC38). Returns true when a component tab was
    /// shown (the surface can shrink). With every component disabled, the
    /// headers' resources go too (CMP AC10).
    pub fn close_tab(&mut self) -> bool {
        let closed = match self.tab.take() {
            Some(index) => {
                if let Some(component) = self.slots.get_mut(index).and_then(Option::as_mut) {
                    component.on_tab_closed();
                }
                true
            }
            None => false,
        };
        if self.all().next().is_none() {
            self.headers = None;
            self.pin = None;
        } else {
            if let Some(headers) = self.headers.as_mut() {
                headers.hide();
            }
            if let Some(pin) = self.pin.as_mut() {
                pin.hide();
                pin.hide_gear();
                pin.hide_update();
            }
        }
        closed
    }

    /// Releases every brush made from the render target, before the island
    /// makes a new Direct2D factory (SKL design D10).
    pub fn release_device_resources(&mut self) {
        self.each(|component| {
            component.release_device_resources();
            Response::NONE
        });
        if let Some(headers) = self.headers.as_mut() {
            headers.release_device_resources();
        }
        if let Some(pin) = self.pin.as_mut() {
            pin.release_device_resources();
        }
        self.notifications.release_device_resources();
    }

    /// Queues a notification of Notch itself about a new version (spec UPD).
    pub fn notify_update(&mut self, notification: Notification) {
        self.notifications.take(Sender::Updates, Response { notifications: vec![notification], ..Response::NONE });
    }

    /// Drops the update notifications, waiting or shown (NTF AC12).
    pub fn drop_update_notifications(&mut self) {
        self.notifications.drop_sender(Sender::Updates);
    }

    pub fn notification_shown(&self) -> bool {
        self.notifications.is_shown()
    }

    /// Shows the next waiting notification in place of the current one.
    /// False when none waits.
    pub fn show_next(&mut self) -> bool {
        self.notifications.show_next()
    }

    /// The island collapsed. Returns true when a notification was shown (the
    /// surface can shrink).
    pub fn end_notification(&mut self) -> bool {
        self.notifications.end()
    }

    /// Draws each component in its own slot and body slice. `frame` holds the
    /// whole row and body; its `slot` is ignored.
    pub fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        let s = frame.scale;
        let padding = if frame.expanded { SLOT_PADDING.1 } else { SLOT_PADDING.0 };
        let mut left = frame.row.left + padding * s;
        let mut right = frame.row.right - padding * s;
        let shown = self.notifications.is_shown();
        // On a component tab or the settings panel, the bodies are not drawn.
        let bodies = !shown && self.tab.is_none() && !self.settings;
        let mut top = frame.body.top;
        let most_urgent = most_urgent(self.all().map(|component| component.urgency()));
        for (index, component) in self.all_mut().enumerate() {
            // A less urgent calendar indicator gets no slot (spec CAL, AC11).
            let hidden = component.urgency().is_some() && Some(index) != most_urgent;
            let width = if hidden { 0.0 } else { component.row_width() * s };
            let slot = match component.row_side() {
                Side::Left => D2D_RECT_F { left, right: left + width, ..frame.row },
                Side::Right => D2D_RECT_F { left: right - width, right, ..frame.row },
            };
            if width > 0.0 {
                match component.row_side() {
                    Side::Left => left += width + SLOT_GAP * s,
                    Side::Right => right -= width + SLOT_GAP * s,
                }
            }
            // While a notification is shown, the card takes the body (NTF AC1).
            let height = if bodies { component.body_height() * s } else { 0.0 };
            let body = D2D_RECT_F { top, bottom: top + height, ..frame.body };
            if height > 0.0 {
                top += height + BODY_SPACING * s;
            }
            let own = Frame { slot, body, ..*frame };
            component.draw(target, &own);
        }
        if shown {
            let body = D2D_RECT_F { bottom: frame.body.top + CARD_HEIGHT * s, ..frame.body };
            self.notifications.draw(target, &body, s);
        }
        match frame.headers {
            Some(row) => {
                if self.headers.is_none() {
                    self.headers = Headers::new(s).ok();
                }
                let titles = self
                    .slots
                    .iter()
                    .enumerate()
                    .map(|(index, slot)| (index, slot.as_ref().and_then(|component| component.tab_title())));
                let tabs = tabs::order(titles);
                let highlighted = if self.settings { None } else { Some(self.tab) };
                if let Some(headers) = self.headers.as_mut() {
                    headers.draw(target, &row, &tabs, highlighted, s);
                }
            }
            None => {
                if let Some(headers) = self.headers.as_mut() {
                    headers.hide();
                }
            }
        }
        match frame.pin {
            Some(pushed) => {
                if self.pin.is_none() {
                    self.pin = Pin::new(s).ok();
                }
                if let Some(pin) = self.pin.as_mut() {
                    pin.draw(target, &frame.row, pushed, s);
                }
            }
            None => {
                if let Some(pin) = self.pin.as_mut() {
                    pin.hide();
                }
            }
        }
        match frame.gear {
            Some(highlighted) => {
                if self.pin.is_none() {
                    self.pin = Pin::new(s).ok();
                }
                if let Some(pin) = self.pin.as_mut() {
                    pin.draw_gear(target, &frame.row, highlighted, s);
                }
            }
            None => {
                if let Some(pin) = self.pin.as_mut() {
                    pin.hide_gear();
                }
            }
        }
        if let Some(pin) = self.pin.as_mut() {
            if frame.update {
                pin.draw_update(target, &frame.row, s);
            } else {
                pin.hide_update();
            }
        }
        if let Some(component) = self.tab.and_then(|index| self.slots.get_mut(index)).and_then(Option::as_mut) {
            component.draw_tab(target, &frame.tab, s);
        }
    }

    /// Debug builds: queues a simulated new mail notification (spec SKL, AC16).
    #[cfg(debug_assertions)]
    pub fn simulate(&mut self) {
        let notification = Notification {
            title: "Notch (simulated)".into(),
            note: String::new(),
            text: "Simulated new mail".into(),
            click: None,
        };
        self.notifications.take(Sender::Simulation,Response { notifications: vec![notification], ..Response::NONE });
    }

    /// Debug builds: plays the next step of the simulated mail scenario,
    /// creating the simulated mailboxes at the first one (spec SKL, AC30, AC31).
    /// Returns the step's response and whether it was the last one.
    #[cfg(debug_assertions)]
    pub fn simulate_mail_step(&mut self, scale: f32) -> (Response, bool) {
        if self.mail_step == 0 {
            match simulated_mailbox::SimulatedMailbox::pair(scale) {
                Ok(pair) => self.extra = pair,
                Err(_) => return (Response::NONE, true),
            }
        }
        self.mail_step += 1;
        let response = simulated_mailbox::play(self.mail_step, &mut self.extra);
        (self.notifications.take(Sender::Simulation,response), self.mail_step >= simulated_mailbox::STEPS)
    }
}

/// The known items and the ignored ones, sorted, each checked when shown.
fn item_list(known: Vec<String>, ignored: &[String]) -> Vec<(String, bool)> {
    let mut items: Vec<String> = known.into_iter().chain(ignored.iter().cloned()).collect();
    items.sort();
    items.dedup();
    items.into_iter().map(|item| { let shown = !ignored.contains(&item); (item, shown) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A component with a tab, as GitLab's.
    struct Tabbed;

    impl Component for Tabbed {
        fn draw(&mut self, _target: &ID2D1RenderTarget, _frame: &Frame) {}

        fn tab_title(&self) -> Option<String> {
            Some("GitLab".into())
        }

        fn tab_size(&self, _max: (f32, f32)) -> (f32, f32) {
            (948.0, 300.0)
        }
    }

    /// Components with `Tabbed` in the last slot, as GitLab in `REGISTRY`.
    fn with_tab() -> (Components, usize) {
        let mut components = Components::new(Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let index = components.slots.len() - 1;
        components.slots[index] = Some(Box::new(Tabbed));
        (components, index)
    }

    #[test]
    fn a_header_click_shows_its_tab() {
        // SKL AC37: the headers drawn below the clock; a click on "GitLab"
        // shows its tab and the island takes its size.
        let (mut components, index) = with_tab();
        let mut renderer = crate::render::Renderer::new().unwrap();
        renderer.resize(windows::Win32::Foundation::SIZE { cx: 420, cy: 110 }).unwrap();
        let row = D2D_RECT_F { left: 0.0, top: 0.0, right: 420.0, bottom: 34.0 };
        let headers = D2D_RECT_F { left: 20.0, top: 34.0, right: 400.0, bottom: 62.0 };
        let frame = Frame { row, slot: row, body: headers, expanded: true, scale: 1.0, headers: Some(headers), pin: Some(true), gear: Some(false), update: false, tab: headers };
        renderer.draw(|target| components.draw(target, &frame)).unwrap();
        let point = (20..400)
            .map(|x| Point { x: x as f32, y: 48.0 })
            .find(|point| components.headers.as_ref().and_then(|headers| headers.hit(*point)) == Some(Some(index)))
            .expect("a GitLab header");
        assert!(components.on_click(point).relayout);
        assert_eq!(components.tab, Some(index));
        assert_eq!(components.tab_size((2_000.0, 1_000.0)), Some((948.0, 300.0)));
        // A second click on it changes nothing.
        assert!(!components.on_click(point).relayout);
    }

    #[test]
    fn collapsing_goes_back_home() {
        // SKL AC38: the tab closes with the collapse; the next expansion shows "Home".
        let (mut components, index) = with_tab();
        assert!(components.switch_tab().relayout);
        assert_eq!(components.tab, Some(index));
        assert!(components.close_tab());
        assert_eq!(components.tab, None);
        assert!(!components.close_tab());
    }

    #[test]
    fn disabling_the_shown_tab_goes_back_home() {
        // SKL AC40: GitLab disabled while its tab is shown: "Home".
        let (mut components, index) = with_tab();
        components.switch_tab();
        assert!(components.set_enabled(index, false, HWND::default(), 1.0, true).unwrap());
        assert_eq!(components.tab, None);
        // SKL AC35: no component tab left, "Home" alone.
        assert!(!components.switch_tab().relayout);
    }

    #[test]
    fn measuring_shows_every_tab_in_turn() {
        // GHI design D7: each tab step shows the tab after the last one shown.
        let (mut components, last) = with_tab();
        components.slots[last - 1] = Some(Box::new(Tabbed));
        let mut shown = Vec::new();
        for _ in 0..3 {
            components.switch_tab();
            shown.push(components.tab);
            components.switch_tab();
        }
        assert_eq!(shown, [Some(last - 1), Some(last), Some(last - 1)]);
    }

    #[test]
    fn ignored_items_stay_listed_unchecked() {
        // GLB AC23: an ignored project stays in the list, unchecked, even when
        // it has no open merge request any more.
        let items = item_list(vec!["b/two".into(), "a/one".into()], &["c/three".into(), "a/one".into()]);
        assert_eq!(items, [("a/one".into(), false), ("b/two".into(), true), ("c/three".into(), false)]);
    }

    #[test]
    fn most_urgent_indicator() {
        // CAL AC11: an event about to start before one in progress.
        assert_eq!(most_urgent([Some(Urgency::Now), None, Some(Urgency::Soon(10))].into_iter()), Some(2));
        // The earlier start first.
        assert_eq!(most_urgent([Some(Urgency::Soon(20)), Some(Urgency::Soon(10))].into_iter()), Some(1));
        // At equal urgency, the first in order.
        assert_eq!(most_urgent([None, Some(Urgency::Now), Some(Urgency::Now)].into_iter()), Some(1));
        assert_eq!(most_urgent([None, None].into_iter()), None);
    }
}
