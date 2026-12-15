use gpui_kit::{Pixels, px};

/// The space between the two elements that `between` names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub between: &'static str,
    pub size: Pixels,
}

impl Spacing {
    const fn new(between: &'static str, size: f32) -> Self {
        Self {
            between,
            size: px(size),
        }
    }
}

pub const BUTTONS: Spacing = Spacing::new("two buttons", 8.);
pub const BUTTON_AND_FLYOUT: Spacing = Spacing::new("a button and its flyout", 8.);
pub const CONTROL_AND_HEADER: Spacing = Spacing::new("a control and its header", 8.);
pub const CONTROL_AND_LABEL: Spacing = Spacing::new("a control and its label", 12.);
pub const CONTENT_AREAS: Spacing = Spacing::new("two content areas", 12.);
pub const SURFACE_EDGE_AND_TEXT: Spacing = Spacing::new("the edge of a surface and its text", 16.);
pub const CONTROL_AND_EXPANDER_BUTTON: Spacing =
    Spacing::new("a control and the button of an expander", 16.);
pub const EXPANDER_INDENT: Spacing = Spacing::new(
    "the edge of an expander and the controls it contains (indent)",
    48.,
);

pub const SPACINGS: &[Spacing] = &[
    BUTTONS,
    BUTTON_AND_FLYOUT,
    CONTROL_AND_HEADER,
    CONTROL_AND_LABEL,
    CONTENT_AREAS,
    SURFACE_EDGE_AND_TEXT,
    CONTROL_AND_EXPANDER_BUTTON,
    EXPANDER_INDENT,
];

/// The corner radius of the elements that `element` names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    pub element: &'static str,
    pub size: Pixels,
}

impl Radius {
    const fn new(element: &'static str, size: f32) -> Self {
        Self {
            element,
            size: px(size),
        }
    }
}

pub const OVERLAY_CORNER_RADIUS: Radius = Radius::new(
    "OverlayCornerRadius: top-level containers (window, flyout, dialog)",
    8.,
);
pub const CONTROL_CORNER_RADIUS: Radius = Radius::new(
    "ControlCornerRadius: elements in the page (button, checkbox, drop-down list, \
     text field, list, background of a list item, tooltip, progress bar, \
     scroll bar, slider)",
    4.,
);
pub const JOINED_EDGE_RADIUS: Radius =
    Radius::new("Straight edge that touches another straight edge", 0.);
pub const SNAPPED_WINDOW_RADIUS: Radius = Radius::new("Snapped or maximized window", 0.);

pub const RADII: &[Radius] = &[
    OVERLAY_CORNER_RADIUS,
    CONTROL_CORNER_RADIUS,
    JOINED_EDGE_RADIUS,
    SNAPPED_WINDOW_RADIUS,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowClass {
    Small,
    Medium,
    Large,
}

impl WindowClass {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn for_width(width: Pixels) -> Self {
        if width <= px(640.) {
            Self::Small
        } else if width < px(1008.) {
            Self::Medium
        } else {
            Self::Large
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    pub fn range(self) -> &'static str {
        match self {
            Self::Small => "up to 640 epx",
            Self::Medium => "from 641 to 1007 epx",
            Self::Large => "1008 epx and more",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_takes_the_class_of_its_width() {
        assert_eq!(WindowClass::for_width(px(640.)), WindowClass::Small);
        assert_eq!(WindowClass::for_width(px(641.)), WindowClass::Medium);
        assert_eq!(WindowClass::for_width(px(1007.)), WindowClass::Medium);
        assert_eq!(WindowClass::for_width(px(1008.)), WindowClass::Large);
    }
}
