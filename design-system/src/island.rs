use gpui_kit::{Div, Pixels, Styled, div, px};

use crate::{
    Accent, Color, Theme,
    layout::{JOINED_EDGE_RADIUS, OVERLAY_CORNER_RADIUS, Radius},
};

pub const WIDTH: Pixels = px(200.);
pub const HEIGHT: Pixels = px(32.);
pub const TOP_RADIUS: Radius = JOINED_EDGE_RADIUS;
pub const BOTTOM_RADIUS: Radius = OVERLAY_CORNER_RADIUS;
pub const BACKGROUND: Color = Color::SolidBackgroundFillColorBase;

/// The empty island.
pub fn island(theme: Theme, accent: &Accent) -> Div {
    div()
        .flex_none()
        .w(WIDTH)
        .h(HEIGHT)
        .rounded_t(TOP_RADIUS.size)
        .rounded_b(BOTTOM_RADIUS.size)
        .bg(BACKGROUND.resolve(theme, accent))
}
