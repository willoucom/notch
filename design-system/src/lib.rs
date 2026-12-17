//! The elements of the design system described in `README.md`.

mod accent;
mod color;
pub mod controls;
mod icon;
pub mod island;
pub mod layout;
pub mod panel;
mod theme;
pub mod typography;

pub use accent::{Accent, AccentVariant};
pub use color::{COLOR_GROUPS, Color, ColorGroup, ColorValue};
pub use icon::{ICON_SIZES, icon};
pub use theme::Theme;

use gpui_kit::{
    App,
    base::{ReduceMotionPreference, set_reduce_motion_preference},
};

/// Initializes gpui-kit with its animations turned off. Call it once, before
/// opening a window.
pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
}
