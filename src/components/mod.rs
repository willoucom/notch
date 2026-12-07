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
pub mod google_calendar;
pub mod list;
pub mod mailbox;
pub mod notifications;
pub mod outlook365;
pub mod outlook365_calendar;
#[cfg(debug_assertions)]
pub mod simulated_mailbox;

use std::any::Any;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::Result;

use notifications::{CARD_HEIGHT, Notification, Notifications, Sender};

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
}

impl Response {
    pub const NONE: Self = Self { redraw: false, relayout: false, notifications: Vec::new(), accounts: false };
    // Spelled out: a constant cannot drop the rest of `NONE` (`..Self::NONE`).
    pub const REDRAW: Self = Self { redraw: true, relayout: false, notifications: Vec::new(), accounts: false };
    pub const RELAYOUT: Self = Self { redraw: false, relayout: true, notifications: Vec::new(), accounts: false };

    pub fn merge(mut self, mut other: Self) -> Self {
        self.notifications.append(&mut other.notifications);
        Self {
            redraw: self.redraw | other.redraw,
            relayout: self.relayout | other.relayout,
            accounts: self.accounts | other.accounts,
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
    pub create: fn(Host) -> Result<Box<dyn Component>>,
}

/// Every component the application knows, in display order
/// (indicators are laid out from the right edge in this order).
pub static REGISTRY: &[Descriptor] =
    &[clock::DESCRIPTOR, outlook365::DESCRIPTOR, gmail::DESCRIPTOR, outlook365_calendar::DESCRIPTOR, google_calendar::DESCRIPTOR];

/// Timer ids below this value belong to the island itself.
const TIMER_BASE: usize = 100;

pub struct Components {
    slots: Vec<Option<Box<dyn Component>>>,
    /// Option states, kept whether the component is enabled or not.
    options: Vec<Vec<bool>>,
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
}

impl Components {
    pub fn new(options: Vec<Vec<bool>>) -> Self {
        Self {
            slots: REGISTRY.iter().map(|_| None).collect(),
            options,
            generations: vec![0; REGISTRY.len()],
            notifications: Notifications::default(),
            #[cfg(debug_assertions)]
            extra: Vec::new(),
            #[cfg(debug_assertions)]
            mail_step: 0,
        }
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

    /// While a notification is shown, the components' bodies are not drawn and
    /// have no click target: only the card reacts.
    pub fn on_click(&mut self, point: Point) -> Response {
        self.notifications.on_click(point);
        self.each(|component| component.on_click(point))
    }

    pub fn on_hover(&mut self, point: Option<Point>) -> Response {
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
            let height = if shown { 0.0 } else { component.body_height() * s };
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

#[cfg(test)]
mod tests {
    use super::*;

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
