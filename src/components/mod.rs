//! Island components (spec 002).
//!
//! A component is either enabled (`Some`, an instance exists) or disabled
//! (`None`, nothing exists). Disabling drops the instance, and each component
//! releases everything it owns in `Drop`: a disabled component costs nothing.

pub mod clock;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

/// What a component needs to draw one frame.
pub struct Frame {
    /// Current island shape in physical pixels (its top may be off-screen).
    pub pill: D2D_RECT_F,
}

#[derive(Clone, Copy)]
pub enum SystemEvent {
    TimeChanged,
    Resumed,
    ScaleChanged(f32),
}

/// Resources lent by the island to a component.
#[derive(Clone, Copy)]
pub struct Host {
    pub hwnd: HWND,
    /// The component's own `WM_TIMER` id on `hwnd`.
    pub timer_id: usize,
    pub scale: f32,
}

pub trait Component {
    /// Draws into the island, after the shape, on every island frame.
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame);

    /// The component's own timer fired. Returns true when a redraw is needed.
    fn on_timer(&mut self) -> bool {
        false
    }

    /// A system event occurred. Returns true when a redraw is needed.
    fn on_event(&mut self, _event: SystemEvent) -> bool {
        false
    }
}

pub struct Descriptor {
    /// Stable key in the settings file.
    pub id: &'static str,
    /// Label in the settings panel.
    pub name: &'static str,
    pub create: fn(&Host) -> Result<Box<dyn Component>>,
}

/// Every component the application knows, in display order.
pub static REGISTRY: &[Descriptor] = &[clock::DESCRIPTOR];

/// Timer ids below this value belong to the island itself.
const TIMER_BASE: usize = 100;

pub struct Components {
    slots: Vec<Option<Box<dyn Component>>>,
}

impl Components {
    pub fn new() -> Self {
        Self { slots: REGISTRY.iter().map(|_| None).collect() }
    }

    pub fn states(&self) -> Vec<bool> {
        self.slots.iter().map(Option::is_some).collect()
    }

    /// Creates or drops the component at `index`. Returns true when the state changed.
    pub fn set_enabled(&mut self, index: usize, enabled: bool, hwnd: HWND, scale: f32) -> Result<bool> {
        let Some(slot) = self.slots.get_mut(index) else {
            return Ok(false);
        };
        match (enabled, slot.is_some()) {
            (true, false) => {
                let host = Host { hwnd, timer_id: TIMER_BASE + index, scale };
                *slot = Some((REGISTRY[index].create)(&host)?);
                Ok(true)
            }
            (false, true) => {
                *slot = None;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Routes a `WM_TIMER`. `None` when the id belongs to no component.
    pub fn on_timer(&mut self, timer_id: usize) -> Option<bool> {
        let index = timer_id.checked_sub(TIMER_BASE)?;
        let component = self.slots.get_mut(index)?.as_mut()?;
        Some(component.on_timer())
    }

    /// Forwards a system event to enabled components. Returns true when one needs a redraw.
    pub fn on_event(&mut self, event: SystemEvent) -> bool {
        self.slots
            .iter_mut()
            .flatten()
            .fold(false, |redraw, component| component.on_event(event) | redraw)
    }

    pub fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        for component in self.slots.iter_mut().flatten() {
            component.draw(target, frame);
        }
    }
}
