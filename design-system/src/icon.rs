use gpui_kit::{Div, ParentElement, Pixels, Styled, div, px};

pub const ICON_SIZES: [Pixels; 7] = [
    px(16.),
    px(20.),
    px(24.),
    px(32.),
    px(40.),
    px(48.),
    px(64.),
];

/// A glyph of Segoe Fluent Icons in a square of `size`, one of [`ICON_SIZES`].
pub fn icon(glyph: char, size: Pixels) -> Div {
    div()
        .flex_none()
        .size(size)
        .font_family("Segoe Fluent Icons")
        .text_size(size)
        .line_height(size)
        .child(glyph.to_string())
}
