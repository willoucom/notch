//! Drawing shared by the list components (Outlook 365 mail and calendar):
//! text formats, brushes, two-line rows, row indicator, clickable areas.

use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{HSTRING, Result, w};
use windows_numerics::Vector2;

use super::Point;

// Sizes in DIPs.
pub const ROW_HEIGHT: f32 = 40.0;
pub const LINE_HEIGHT: f32 = 18.0;
pub const GLYPH_WIDTH: f32 = 16.0;
const LABEL_GAP: f32 = 4.0;
const ASIDE_GAP: f32 = 8.0;
const HIGHLIGHT_OUTSET: f32 = 8.0;
const HIGHLIGHT_RADIUS: f32 = 8.0;

/// Width of a row indicator in DIPs: the glyph, then the label if any.
pub fn indicator_width(label_width: Option<f32>) -> f32 {
    GLYPH_WIDTH + label_width.map_or(0.0, |width| LABEL_GAP + width)
}

/// Row `index` of `height` DIPs in `body`.
pub fn row(body: &D2D_RECT_F, index: usize, height: f32, scale: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        top: body.top + index as f32 * height * scale,
        bottom: body.top + (index + 1) as f32 * height * scale,
        ..*body
    }
}

/// Two lines: `primary`, then `account` if any, with `aside` right-aligned,
/// then `secondary`.
pub struct Lines {
    primary: IDWriteTextLayout,
    /// Dimmed text after `primary`, at this offset from the left, in pixels.
    account: Option<(f32, IDWriteTextLayout)>,
    aside: IDWriteTextLayout,
    secondary: IDWriteTextLayout,
}

struct Formats {
    glyph: IDWriteTextFormat,
    label: IDWriteTextFormat,
    primary: IDWriteTextFormat,
    secondary: IDWriteTextFormat,
    aside: IDWriteTextFormat,
    info: IDWriteTextFormat,
}

impl Formats {
    fn new(factory: &IDWriteFactory, icon_family: &str, scale: f32) -> Result<Self> {
        let text = "Segoe UI Variable Text";
        let format = |family: &str, weight, size: f32, alignment, wrap: bool| -> Result<IDWriteTextFormat> {
            unsafe {
                // The render target works in physical pixels: scale the size by hand.
                let format = factory.CreateTextFormat(
                    &HSTRING::from(family),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size * scale,
                    w!("en-us"),
                )?;
                format.SetTextAlignment(alignment)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                if !wrap {
                    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                    let sign = factory.CreateEllipsisTrimmingSign(&format)?;
                    let trimming = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    format.SetTrimming(&trimming, &sign)?;
                }
                Ok(format)
            }
        };
        let (regular, semibold) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD);
        let (leading, center, trailing) =
            (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_TRAILING);
        Ok(Self {
            glyph: format(icon_family, regular, 14.0, center, false)?,
            label: format(text, semibold, 13.0, leading, false)?,
            primary: format(text, semibold, 13.0, leading, false)?,
            secondary: format(text, regular, 12.5, leading, false)?,
            aside: format(text, regular, 12.0, trailing, false)?,
            info: format(text, regular, 13.0, center, true)?,
        })
    }
}

/// A component's own text resources, at the island scale.
pub struct Text {
    /// Shared with the other enabled components (spec OTC, D5).
    factory: Rc<IDWriteFactory>,
    icon_family: &'static str,
    scale: f32,
    formats: Formats,
}

impl Text {
    pub fn new(scale: f32) -> Result<Self> {
        let factory = super::fonts::factory()?;
        let icon_family = icon_family(&factory);
        let formats = Formats::new(&factory, icon_family, scale)?;
        Ok(Self { factory, icon_family, scale, formats })
    }

    pub fn rescale(&mut self, scale: f32) {
        if let Ok(formats) = Formats::new(&self.factory, self.icon_family, scale) {
            self.formats = formats;
            self.scale = scale;
        }
    }

    /// Width of an indicator label in DIPs.
    pub fn label_width(&self, text: &str) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let width = unsafe {
            self.factory.CreateTextLayout(&wide, &self.formats.label, 10_000.0, 1_000.0).and_then(|layout| {
                let mut metrics = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut metrics)?;
                Ok(metrics.widthIncludingTrailingWhitespace)
            })
        };
        width.unwrap_or(0.0) / self.scale
    }

    /// Layouts of a two-line row `width` pixels wide. `account`: dimmed text
    /// after `primary` (spec MBX, "Several accounts"); `primary` keeps its
    /// natural width up to half of the line, `account` takes the rest.
    pub fn lines(&self, primary: &str, account: Option<&str>, aside: &str, secondary: &str, width: f32) -> Result<Lines> {
        let height = LINE_HEIGHT * self.scale;
        let layout = |text: &str, format: &IDWriteTextFormat, max: f32| {
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe { self.factory.CreateTextLayout(&wide, format, max.max(0.0), height) }
        };
        let width_of = |layout: &IDWriteTextLayout| -> Result<f32> {
            let mut metrics = DWRITE_TEXT_METRICS::default();
            unsafe { layout.GetMetrics(&mut metrics)? };
            Ok(metrics.width)
        };
        let aside = layout(aside, &self.formats.aside, width)?;
        let aside_width = width_of(&aside)?;
        let gap = if aside_width > 0.0 { ASIDE_GAP * self.scale } else { 0.0 };
        let available = width - aside_width - gap;
        let primary = layout(primary, &self.formats.primary, available)?;
        let account = match account {
            Some(account) => {
                let used = width_of(&primary)?.min(available / 2.0);
                unsafe { primary.SetMaxWidth(used.max(0.0))? };
                let offset = used + ASIDE_GAP * self.scale;
                Some((offset, layout(account, &self.formats.secondary, available - offset)?))
            }
            None => None,
        };
        Ok(Lines { primary, account, aside, secondary: layout(secondary, &self.formats.secondary, width)? })
    }

    /// Glyph then optional label in `slot`, dimmed at half opacity.
    pub fn draw_indicator(
        &self,
        target: &ID2D1RenderTarget,
        slot: &D2D_RECT_F,
        glyph: u16,
        label: Option<&str>,
        dim: bool,
        brushes: &Brushes,
    ) {
        let s = self.scale;
        let glyph_rect = D2D_RECT_F { right: slot.left + GLYPH_WIDTH * s, ..*slot };
        unsafe {
            brushes.white.SetOpacity(if dim { 0.5 } else { 1.0 });
            draw_text(target, &[glyph], &self.formats.glyph, &glyph_rect, &brushes.white);
            brushes.white.SetOpacity(1.0);
        }
        if let Some(label) = label {
            let wide: Vec<u16> = label.encode_utf16().collect();
            let area = D2D_RECT_F { left: glyph_rect.right + LABEL_GAP * s, ..*slot };
            draw_text(target, &wide, &self.formats.label, &area, &brushes.white);
        }
    }

    /// A centered message filling `rect` (may wrap on two lines).
    pub fn draw_info(&self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, text: &str, brush: &ID2D1SolidColorBrush) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        draw_text(target, &wide, &self.formats.info, rect, brush);
    }

    pub fn draw_lines(&self, target: &ID2D1RenderTarget, lines: &Lines, rect: &D2D_RECT_F, brushes: &Brushes) {
        let top = rect.top + (rect.bottom - rect.top - 2.0 * LINE_HEIGHT * self.scale) / 2.0;
        let first = Vector2 { X: rect.left, Y: top };
        let second = Vector2 { X: rect.left, Y: top + LINE_HEIGHT * self.scale };
        unsafe {
            target.DrawTextLayout(first, &lines.primary, &brushes.white, D2D1_DRAW_TEXT_OPTIONS_NONE);
            if let Some((offset, account)) = &lines.account {
                let at = Vector2 { X: rect.left + offset, Y: first.Y };
                target.DrawTextLayout(at, account, &brushes.secondary, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
            target.DrawTextLayout(first, &lines.aside, &brushes.secondary, D2D1_DRAW_TEXT_OPTIONS_NONE);
            target.DrawTextLayout(second, &lines.secondary, &brushes.secondary, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }
}

#[derive(Clone)]
pub struct Brushes {
    pub white: ID2D1SolidColorBrush,
    pub secondary: ID2D1SolidColorBrush,
    highlight: ID2D1SolidColorBrush,
}

impl Brushes {
    pub fn new(target: &ID2D1RenderTarget) -> Result<Self> {
        let color = |a: f32| D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a };
        unsafe {
            Ok(Self {
                white: target.CreateSolidColorBrush(&color(1.0), None)?,
                secondary: target.CreateSolidColorBrush(&color(0.65), None)?,
                highlight: target.CreateSolidColorBrush(&color(0.10), None)?,
            })
        }
    }
}

/// Clickable areas of the last frame, and the hovered one.
pub struct Targets<T: Copy> {
    items: Vec<(D2D_RECT_F, T)>,
    hovered: Option<usize>,
}

impl<T: Copy> Targets<T> {
    pub fn new() -> Self {
        Self { items: Vec::new(), hovered: None }
    }

    /// Called at the start of each frame.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Called when the content changes: the hovered row is no longer the same.
    pub fn reset_hover(&mut self) {
        self.hovered = None;
    }

    /// Adds a clickable area; draws its highlight when hovered.
    pub fn add(&mut self, target: &ID2D1RenderTarget, rect: D2D_RECT_F, kind: T, scale: f32, brushes: &Brushes) {
        if self.hovered == Some(self.items.len()) {
            let outset = HIGHLIGHT_OUTSET * scale;
            let radius = HIGHLIGHT_RADIUS * scale;
            let area = D2D_RECT_F { left: rect.left - outset, right: rect.right + outset, ..rect };
            let shape = D2D1_ROUNDED_RECT { rect: area, radiusX: radius, radiusY: radius };
            unsafe { target.FillRoundedRectangle(&shape, &brushes.highlight) };
        }
        self.items.push((rect, kind));
    }

    pub fn hit(&self, point: Point) -> Option<T> {
        self.items.iter().find(|(rect, _)| point.within(rect)).map(|(_, kind)| *kind)
    }

    /// Returns true when the hovered area changed.
    pub fn hover(&mut self, point: Option<Point>) -> bool {
        let hovered = point.and_then(|point| self.items.iter().position(|(rect, _)| point.within(rect)));
        let changed = hovered != self.hovered;
        self.hovered = hovered;
        changed
    }
}

fn draw_text(target: &ID2D1RenderTarget, text: &[u16], format: &IDWriteTextFormat, rect: &D2D_RECT_F, brush: &ID2D1SolidColorBrush) {
    unsafe {
        target.DrawText(text, format, rect, brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
    }
}

/// "Segoe Fluent Icons" (Windows 11), else "Segoe MDL2 Assets" (Windows 10).
pub(super) fn icon_family(factory: &IDWriteFactory) -> &'static str {
    let mut collection = None;
    let mut index = 0;
    let mut exists = windows::core::BOOL(0);
    let found = unsafe {
        factory.GetSystemFontCollection(&mut collection, false).is_ok()
            && collection
                .is_some_and(|c| c.FindFamilyName(w!("Segoe Fluent Icons"), &mut index, &mut exists).is_ok())
            && exists.as_bool()
    };
    if found { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" }
}
