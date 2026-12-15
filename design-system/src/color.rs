use std::fmt;

use gpui_kit::{Rgba, rgba};

use crate::{
    Accent, AccentVariant,
    AccentVariant::{Dark1, Dark2, Dark3, Light2, Light3},
    Theme,
};

/// The value of a color in one theme. It displays as it is written in
/// `README.md`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColorValue {
    Argb(u32),
    /// A variant of the accent and its opacity.
    SystemAccent(AccentVariant, f32),
}

use ColorValue::{Argb, SystemAccent};

impl fmt::Display for ColorValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Argb(argb) if argb >> 24 == 0xFF => write!(f, "#{:06X}", argb & 0x00FF_FFFF),
            Argb(argb) => write!(f, "#{argb:08X}"),
            SystemAccent(variant, 1.0) => write!(f, "SystemAccentColor{variant:?}"),
            SystemAccent(variant, opacity) => {
                write!(f, "SystemAccentColor{variant:?}, opacity {opacity}")
            }
        }
    }
}

pub struct ColorGroup {
    pub title: &'static str,
    pub colors: &'static [Color],
}

macro_rules! colors {
    ($($title:literal { $($name:ident: $light:expr, $dark:expr;)* })*) => {
        /// The colors, under the names of the WinUI theme resources.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Color {
            $($($name,)*)*
        }

        impl Color {
            pub fn name(self) -> &'static str {
                match self {
                    $($(Self::$name => stringify!($name),)*)*
                }
            }

            pub fn value(self, theme: Theme) -> ColorValue {
                let (light, dark) = match self {
                    $($(Self::$name => ($light, $dark),)*)*
                };
                match theme {
                    Theme::Light => light,
                    Theme::Dark => dark,
                }
            }
        }

        pub const COLOR_GROUPS: &[ColorGroup] = &[
            $(ColorGroup { title: $title, colors: &[$(Color::$name),*] },)*
        ];
    };
}

impl Color {
    pub fn resolve(self, theme: Theme, accent: &Accent) -> Rgba {
        match self.value(theme) {
            Argb(argb) => rgba(argb.rotate_left(8)),
            SystemAccent(variant, opacity) => Rgba {
                a: opacity,
                ..accent.variant(variant)
            },
        }
    }
}

colors! {
    "Accent" {
        AccentFillColorDefault: SystemAccent(Dark1, 1.0), SystemAccent(Light2, 1.0);
        AccentFillColorSecondary: SystemAccent(Dark1, 0.9), SystemAccent(Light2, 0.9);
        AccentFillColorTertiary: SystemAccent(Dark1, 0.8), SystemAccent(Light2, 0.8);
        AccentFillColorDisabled: Argb(0x37000000), Argb(0x28FFFFFF);
        AccentTextFillColorPrimary: SystemAccent(Dark2, 1.0), SystemAccent(Light3, 1.0);
        AccentTextFillColorSecondary: SystemAccent(Dark3, 1.0), SystemAccent(Light3, 1.0);
        AccentTextFillColorTertiary: SystemAccent(Dark1, 1.0), SystemAccent(Light2, 1.0);
        AccentTextFillColorDisabled: Argb(0x5C000000), Argb(0x5DFFFFFF);
    }
    "Text" {
        TextFillColorPrimary: Argb(0xE4000000), Argb(0xFFFFFFFF);
        TextFillColorSecondary: Argb(0x9E000000), Argb(0xC5FFFFFF);
        TextFillColorTertiary: Argb(0x72000000), Argb(0x87FFFFFF);
        TextFillColorDisabled: Argb(0x5C000000), Argb(0x5DFFFFFF);
        TextFillColorInverse: Argb(0xFFFFFFFF), Argb(0xE4000000);
        TextOnAccentFillColorPrimary: Argb(0xFFFFFFFF), Argb(0xFF000000);
        TextOnAccentFillColorSecondary: Argb(0xB3FFFFFF), Argb(0x80000000);
        TextOnAccentFillColorDisabled: Argb(0xFFFFFFFF), Argb(0x87FFFFFF);
        TextOnAccentFillColorSelectedText: Argb(0xFFFFFFFF), Argb(0xFFFFFFFF);
    }
    "Control fill" {
        ControlFillColorDefault: Argb(0xB3FFFFFF), Argb(0x0FFFFFFF);
        ControlFillColorSecondary: Argb(0x80F9F9F9), Argb(0x15FFFFFF);
        ControlFillColorTertiary: Argb(0x4DF9F9F9), Argb(0x08FFFFFF);
        ControlFillColorQuarternary: Argb(0xC2F3F3F3), Argb(0x0FFFFFFF);
        ControlFillColorDisabled: Argb(0x4DF9F9F9), Argb(0x0BFFFFFF);
        ControlFillColorTransparent: Argb(0x00FFFFFF), Argb(0x00FFFFFF);
        ControlFillColorInputActive: Argb(0xFFFFFFFF), Argb(0xB31E1E1E);
        ControlStrongFillColorDefault: Argb(0x72000000), Argb(0x8BFFFFFF);
        ControlStrongFillColorDisabled: Argb(0x51000000), Argb(0x3FFFFFFF);
        SubtleFillColorTransparent: Argb(0x00FFFFFF), Argb(0x00FFFFFF);
        SubtleFillColorSecondary: Argb(0x09000000), Argb(0x0FFFFFFF);
        SubtleFillColorTertiary: Argb(0x06000000), Argb(0x0AFFFFFF);
        SubtleFillColorDisabled: Argb(0x00FFFFFF), Argb(0x00FFFFFF);
        ControlAltFillColorTransparent: Argb(0x00FFFFFF), Argb(0x00FFFFFF);
        ControlAltFillColorSecondary: Argb(0x06000000), Argb(0x19000000);
        ControlAltFillColorTertiary: Argb(0x0F000000), Argb(0x0BFFFFFF);
        ControlAltFillColorQuarternary: Argb(0x18000000), Argb(0x12FFFFFF);
        ControlAltFillColorDisabled: Argb(0x00FFFFFF), Argb(0x00FFFFFF);
        ControlOnImageFillColorDefault: Argb(0xC9FFFFFF), Argb(0xB31C1C1C);
        ControlOnImageFillColorSecondary: Argb(0xFFF3F3F3), Argb(0xFF1A1A1A);
        ControlOnImageFillColorTertiary: Argb(0xFFEBEBEB), Argb(0xFF131313);
        ControlOnImageFillColorDisabled: Argb(0x00FFFFFF), Argb(0xFF1E1E1E);
    }
    "Strokes" {
        ControlStrokeColorDefault: Argb(0x0F000000), Argb(0x12FFFFFF);
        ControlStrokeColorSecondary: Argb(0x29000000), Argb(0x18FFFFFF);
        ControlStrokeColorOnAccentDefault: Argb(0x14FFFFFF), Argb(0x14FFFFFF);
        ControlStrokeColorOnAccentSecondary: Argb(0x66000000), Argb(0x23000000);
        ControlStrokeColorOnAccentTertiary: Argb(0x37000000), Argb(0x37000000);
        ControlStrokeColorOnAccentDisabled: Argb(0x0F000000), Argb(0x33000000);
        ControlStrokeColorForStrongFillWhenOnImage: Argb(0x59FFFFFF), Argb(0x6B000000);
        ControlStrongStrokeColorDefault: Argb(0x72000000), Argb(0x8BFFFFFF);
        ControlStrongStrokeColorDisabled: Argb(0x37000000), Argb(0x28FFFFFF);
        CardStrokeColorDefault: Argb(0x0F000000), Argb(0x19000000);
        CardStrokeColorDefaultSolid: Argb(0xFFEBEBEB), Argb(0xFF1C1C1C);
        SurfaceStrokeColorDefault: Argb(0x66757575), Argb(0x66757575);
        SurfaceStrokeColorFlyout: Argb(0x0F000000), Argb(0x33000000);
        SurfaceStrokeColorInverse: Argb(0x15FFFFFF), Argb(0x0F000000);
        DividerStrokeColorDefault: Argb(0x0F000000), Argb(0x15FFFFFF);
        FocusStrokeColorOuter: Argb(0xE4000000), Argb(0xFFFFFFFF);
        FocusStrokeColorInner: Argb(0xB3FFFFFF), Argb(0xB3000000);
    }
    "Backgrounds" {
        CardBackgroundFillColorDefault: Argb(0xB3FFFFFF), Argb(0x0DFFFFFF);
        CardBackgroundFillColorSecondary: Argb(0x80F6F6F6), Argb(0x08FFFFFF);
        CardBackgroundFillColorTertiary: Argb(0xFFFFFFFF), Argb(0x12FFFFFF);
        CardBackgroundFillColorOnThinAcrylicDefault: Argb(0xE6F6F6F6), Argb(0xA6000000);
        CardBackgroundFillColorOnThinAcrylicSecondary: Argb(0xFFF9F9F9), Argb(0x86000000);
        SmokeFillColorDefault: Argb(0x4D000000), Argb(0x4D000000);
        LayerFillColorDefault: Argb(0x80FFFFFF), Argb(0x4C3A3A3A);
        LayerFillColorAlt: Argb(0xFFFFFFFF), Argb(0x0DFFFFFF);
        LayerOnMicaBaseAltFillColorDefault: Argb(0xB3FFFFFF), Argb(0x733A3A3A);
        LayerOnMicaBaseAltFillColorSecondary: Argb(0x0A000000), Argb(0x0FFFFFFF);
        LayerOnMicaBaseAltFillColorTertiary: Argb(0xFFF9F9F9), Argb(0xFF2C2C2C);
        LayerOnMicaBaseAltFillColorTransparent: Argb(0x00000000), Argb(0x00FFFFFF);
        SolidBackgroundFillColorBase: Argb(0xFFF3F3F3), Argb(0xFF202020);
        SolidBackgroundFillColorBaseAlt: Argb(0xFFDADADA), Argb(0xFF0A0A0A);
        SolidBackgroundFillColorSecondary: Argb(0xFFEEEEEE), Argb(0xFF1C1C1C);
        SolidBackgroundFillColorTertiary: Argb(0xFFF9F9F9), Argb(0xFF282828);
        SolidBackgroundFillColorQuarternary: Argb(0xFFFFFFFF), Argb(0xFF2C2C2C);
        SolidBackgroundFillColorQuinary: Argb(0xFFFDFDFD), Argb(0xFF333333);
        SolidBackgroundFillColorSenary: Argb(0xFFFFFFFF), Argb(0xFF373737);
        SolidBackgroundFillColorTransparent: Argb(0x00F3F3F3), Argb(0x00202020);
    }
    "System colors" {
        SystemFillColorSuccess: Argb(0xFF0F7B0F), Argb(0xFF6CCB5F);
        SystemFillColorCaution: Argb(0xFF9D5D00), Argb(0xFFFCE100);
        SystemFillColorCritical: Argb(0xFFC42B1C), Argb(0xFFFF99A4);
        SystemFillColorNeutral: Argb(0x72000000), Argb(0x8BFFFFFF);
        SystemFillColorSolidNeutral: Argb(0xFF8A8A8A), Argb(0xFF9D9D9D);
        SystemFillColorAttentionBackground: Argb(0x80F6F6F6), Argb(0x08FFFFFF);
        SystemFillColorSuccessBackground: Argb(0xFFDFF6DD), Argb(0xFF393D1B);
        SystemFillColorCautionBackground: Argb(0xFFFFF4CE), Argb(0xFF433519);
        SystemFillColorCriticalBackground: Argb(0xFFFDE7E9), Argb(0xFF442726);
        SystemFillColorNeutralBackground: Argb(0x06000000), Argb(0x08FFFFFF);
        SystemFillColorSolidAttentionBackground: Argb(0xFFF7F7F7), Argb(0xFF2E2E2E);
        SystemFillColorSolidNeutralBackground: Argb(0xFFF3F3F3), Argb(0xFF2E2E2E);
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::rgb;

    use super::*;

    const ACCENT: Accent = Accent {
        light1: Rgba {
            r: 0.1,
            g: 0.,
            b: 0.,
            a: 1.,
        },
        light2: Rgba {
            r: 0.2,
            g: 0.,
            b: 0.,
            a: 1.,
        },
        light3: Rgba {
            r: 0.3,
            g: 0.,
            b: 0.,
            a: 1.,
        },
        dark1: Rgba {
            r: 0.4,
            g: 0.,
            b: 0.,
            a: 1.,
        },
        dark2: Rgba {
            r: 0.5,
            g: 0.,
            b: 0.,
            a: 1.,
        },
        dark3: Rgba {
            r: 0.6,
            g: 0.,
            b: 0.,
            a: 1.,
        },
    };

    #[test]
    fn a_fixed_color_resolves_to_its_argb_value() {
        let color = Color::SystemFillColorCritical;
        assert_eq!(color.resolve(Theme::Light, &ACCENT), rgb(0xC42B1C));

        let translucent = Color::SurfaceStrokeColorDefault;
        assert_eq!(translucent.resolve(Theme::Dark, &ACCENT), rgba(0x75757566));
    }

    #[test]
    fn an_accent_color_resolves_to_the_given_accent() {
        let color = Color::AccentFillColorSecondary;
        assert_eq!(
            color.resolve(Theme::Light, &ACCENT),
            Rgba {
                a: 0.9,
                ..ACCENT.dark1
            }
        );
        assert_eq!(
            color.resolve(Theme::Dark, &ACCENT),
            Rgba {
                a: 0.9,
                ..ACCENT.light2
            }
        );
    }
}
