use gpui_kit::{App, Hsla, WindowAppearance, component};

use crate::{Accent, Color};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    /// The theme that matches the current mode of Windows.
    pub fn from_windows(cx: &App) -> Self {
        match cx.window_appearance() {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::Light,
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::Dark,
        }
    }

    /// Switches the gpui-kit controls to this theme and to `accent`.
    pub fn apply(self, accent: &Accent, cx: &mut App) {
        let mode = match self {
            Self::Light => component::ThemeMode::Light,
            Self::Dark => component::ThemeMode::Dark,
        };
        component::Theme::change(mode, None, cx);

        let fill = Hsla::from(Color::AccentFillColorDefault.resolve(self, accent));
        let text = Color::TextOnAccentFillColorPrimary.resolve(self, accent);
        component::Theme::update(cx, |theme| {
            theme.colors.primary = fill;
            theme.colors.primary_foreground = text.into();
            theme.colors.ring = fill;
            // gpui-kit keeps the color of the selected text: an opaque
            // selection would hide it.
            theme.colors.selection = fill.alpha(theme.colors.selection.a);
        });
    }
}
