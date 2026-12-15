use gpui_kit::{Rgba, rgb};
use windows::UI::ViewManagement::{UIColorType, UISettings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentVariant {
    Light1,
    Light2,
    Light3,
    Dark1,
    Dark2,
    Dark3,
}

/// The variants of the accent color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Accent {
    pub light1: Rgba,
    pub light2: Rgba,
    pub light3: Rgba,
    pub dark1: Rgba,
    pub dark2: Rgba,
    pub dark3: Rgba,
}

impl Accent {
    /// Reads the accent chosen in the personalization settings of Windows.
    pub fn from_windows() -> windows::core::Result<Self> {
        let settings = UISettings::new()?;
        let read = |color_type| -> windows::core::Result<Rgba> {
            let color = settings.GetColorValue(color_type)?;
            Ok(rgb(u32::from_be_bytes([0, color.R, color.G, color.B])))
        };
        Ok(Self {
            light1: read(UIColorType::AccentLight1)?,
            light2: read(UIColorType::AccentLight2)?,
            light3: read(UIColorType::AccentLight3)?,
            dark1: read(UIColorType::AccentDark1)?,
            dark2: read(UIColorType::AccentDark2)?,
            dark3: read(UIColorType::AccentDark3)?,
        })
    }

    pub fn variant(&self, variant: AccentVariant) -> Rgba {
        match variant {
            AccentVariant::Light1 => self.light1,
            AccentVariant::Light2 => self.light2,
            AccentVariant::Light3 => self.light3,
            AccentVariant::Dark1 => self.dark1,
            AccentVariant::Dark2 => self.dark2,
            AccentVariant::Dark3 => self.dark3,
        }
    }
}
