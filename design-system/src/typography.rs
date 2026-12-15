use gpui_kit::{FontWeight, Pixels, Styled, px};

const SMALL: &str = "Segoe UI Variable Small";
const TEXT: &str = "Segoe UI Variable Text";
const DISPLAY_SIZE: &str = "Segoe UI Variable Display";

const REGULAR: FontWeight = FontWeight::NORMAL;
const SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;

/// A style of the type ramp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub name: &'static str,
    pub family: &'static str,
    pub weight: FontWeight,
    pub size: Pixels,
    pub line_height: Pixels,
}

impl TextStyle {
    const fn new(
        name: &'static str,
        family: &'static str,
        weight: FontWeight,
        size: f32,
        line_height: f32,
    ) -> Self {
        Self {
            name,
            family,
            weight,
            size: px(size),
            line_height: px(line_height),
        }
    }

    pub fn apply<E: Styled>(&self, element: E) -> E {
        element
            .font_family(self.family)
            .font_weight(self.weight)
            .text_size(self.size)
            .line_height(self.line_height)
    }
}

pub const CAPTION: TextStyle = TextStyle::new("Caption", SMALL, REGULAR, 12., 16.);
pub const BODY: TextStyle = TextStyle::new("Body", TEXT, REGULAR, 14., 20.);
pub const BODY_STRONG: TextStyle = TextStyle::new("Body strong", TEXT, SEMIBOLD, 14., 20.);
pub const BODY_LARGE: TextStyle = TextStyle::new("Body large", TEXT, REGULAR, 18., 24.);
pub const BODY_LARGE_STRONG: TextStyle =
    TextStyle::new("Body large strong", TEXT, SEMIBOLD, 18., 24.);
pub const SUBTITLE: TextStyle = TextStyle::new("Subtitle", DISPLAY_SIZE, SEMIBOLD, 20., 28.);
pub const TITLE: TextStyle = TextStyle::new("Title", DISPLAY_SIZE, SEMIBOLD, 28., 36.);
pub const TITLE_LARGE: TextStyle = TextStyle::new("Title large", DISPLAY_SIZE, SEMIBOLD, 40., 52.);
pub const DISPLAY: TextStyle = TextStyle::new("Display", DISPLAY_SIZE, SEMIBOLD, 68., 92.);

pub const RAMP: &[TextStyle] = &[
    CAPTION,
    BODY,
    BODY_STRONG,
    BODY_LARGE,
    BODY_LARGE_STRONG,
    SUBTITLE,
    TITLE,
    TITLE_LARGE,
    DISPLAY,
];
