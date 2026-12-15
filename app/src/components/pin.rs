//! The pin of the expanded island (spec SKL "Minimizing to a line", design
//! D3): pushed in while the island is in its normal state, released while it
//! is minimized. A click on it switches the state.
//!
//! The gear of the settings panel (spec CMP, design "Settings in the island",
//! D10) mirrors it left of the clock, with the same font and brush.
//!
//! The update icon (spec UPD, design D6) sits left of the gear, the same way.
//!
//! Their resources live as long as the tab headers' (CMP AC10).

use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{HSTRING, Result, w};

use super::Point;

/// "PinnedFill" glyph, a filled pin: pushed in.
const PUSHED: u16 = 0xE842;
/// "Pin" glyph, an outlined pin: released.
const RELEASED: u16 = 0xE718;
/// "Settings" glyph, a gear.
const GEAR: u16 = 0xE713;
/// "Download" glyph: a newer version to install.
const UPDATE: u16 = 0xE896;
const GLYPH_SIZE: f32 = 14.0;
/// Side of the click target, in DIPs.
const TARGET: f32 = 24.0;
/// From the island's center to the target's left edge, in DIPs: just right
/// of the clock, centered in the same row (spec CLK). The gear's right edge
/// is as far left of the center.
const OFFSET: f32 = 28.0;

pub struct Pin {
    factory: Rc<IDWriteFactory>,
    format: IDWriteTextFormat,
    scale: f32,
    brush: Option<ID2D1SolidColorBrush>,
    /// The gear's highlight, the tab headers' dark grey pill.
    highlight: Option<ID2D1SolidColorBrush>,
    /// The target of the last frame, for the clicks; `None` when not drawn.
    target: Option<D2D_RECT_F>,
    /// The gear's target of the last frame.
    gear: Option<D2D_RECT_F>,
    /// The update icon's target of the last frame.
    update: Option<D2D_RECT_F>,
}

impl Pin {
    pub fn new(scale: f32) -> Result<Self> {
        let factory = super::fonts::factory()?;
        let format = text_format(&factory, scale)?;
        Ok(Self { factory, format, scale, brush: None, highlight: None, target: None, gear: None, update: None })
    }

    /// Releases the brushes, made again at the next frame (SKL design D10).
    pub fn release_device_resources(&mut self) {
        self.brush = None;
        self.highlight = None;
    }

    /// Draws the pin in the island's top `row` (SKL AC45).
    pub fn draw(&mut self, target: &ID2D1RenderTarget, row: &D2D_RECT_F, pushed: bool, scale: f32) {
        if !self.prepare(target, scale) {
            return;
        }
        let left = (row.left + row.right) / 2.0 + OFFSET * scale;
        let rect = square(row, left, scale);
        self.glyph(target, &rect, if pushed { PUSHED } else { RELEASED });
        self.target = Some(rect);
    }

    /// Draws the gear in the island's top `row`, mirroring the pin left of
    /// the clock; on the headers' pill while the panel is shown (CMP AC23, AC24).
    pub fn draw_gear(&mut self, target: &ID2D1RenderTarget, row: &D2D_RECT_F, highlighted: bool, scale: f32) {
        if !self.prepare(target, scale) {
            return;
        }
        let left = (row.left + row.right) / 2.0 - (OFFSET + TARGET) * scale;
        let rect = square(row, left, scale);
        if highlighted && let Some(pill) = &self.highlight {
            let radius = TARGET * scale / 2.0;
            unsafe { target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }, pill) };
        }
        self.glyph(target, &rect, GEAR);
        self.gear = Some(rect);
    }

    /// Draws the update icon in the island's top `row`, one target left of
    /// the gear (UPD AC14).
    pub fn draw_update(&mut self, target: &ID2D1RenderTarget, row: &D2D_RECT_F, scale: f32) {
        if !self.prepare(target, scale) {
            return;
        }
        let left = (row.left + row.right) / 2.0 - (OFFSET + 2.0 * TARGET) * scale;
        let rect = square(row, left, scale);
        self.glyph(target, &rect, UPDATE);
        self.update = Some(rect);
    }

    /// Whether a point of the last frame is on the pin.
    pub fn hit(&self, point: Point) -> bool {
        self.target.is_some_and(|rect| point.within(&rect))
    }

    /// Whether a point of the last frame is on the gear.
    pub fn gear_hit(&self, point: Point) -> bool {
        self.gear.is_some_and(|rect| point.within(&rect))
    }

    /// Whether a point of the last frame is on the update icon.
    pub fn update_hit(&self, point: Point) -> bool {
        self.update.is_some_and(|rect| point.within(&rect))
    }

    /// The pin is no longer shown: no click reaches it.
    pub fn hide(&mut self) {
        self.target = None;
    }

    /// The gear is no longer shown: no click reaches it.
    pub fn hide_gear(&mut self) {
        self.gear = None;
    }

    /// The update icon is no longer shown: no click reaches it.
    pub fn hide_update(&mut self) {
        self.update = None;
    }

    /// The format for `scale` and the brushes: false when they cannot be made.
    fn prepare(&mut self, target: &ID2D1RenderTarget, scale: f32) -> bool {
        if scale != self.scale {
            let Ok(format) = text_format(&self.factory, scale) else { return false };
            self.format = format;
            self.scale = scale;
        }
        if self.brush.is_none() {
            let white = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
            self.brush = unsafe { target.CreateSolidColorBrush(&white, None) }.ok();
        }
        if self.highlight.is_none() {
            let grey = D2D1_COLOR_F { r: 0.25, g: 0.25, b: 0.25, a: 1.0 };
            self.highlight = unsafe { target.CreateSolidColorBrush(&grey, None) }.ok();
        }
        self.brush.is_some()
    }

    fn glyph(&self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, glyph: u16) {
        if let Some(brush) = &self.brush {
            unsafe {
                target.DrawText(&[glyph], &self.format, rect, brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            }
        }
    }
}

/// The square target whose left edge is `left`, centered in `row`.
fn square(row: &D2D_RECT_F, left: f32, s: f32) -> D2D_RECT_F {
    let top = row.top + (row.bottom - row.top - TARGET * s) / 2.0;
    D2D_RECT_F { left, top, right: left + TARGET * s, bottom: top + TARGET * s }
}

fn text_format(factory: &IDWriteFactory, scale: f32) -> Result<IDWriteTextFormat> {
    unsafe {
        let format = factory.CreateTextFormat(
            &HSTRING::from(super::list::icon_family(factory)),
            None,
            DWRITE_FONT_WEIGHT_REGULAR,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            GLYPH_SIZE * scale,
            w!("en-us"),
        )?;
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        Ok(format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_the_drawn_pin_hits_it() {
        // SKL AC45: drawn just right of the island's center; a click there hits it.
        let mut renderer = crate::render::Renderer::new().unwrap();
        renderer.resize(windows::Win32::Foundation::SIZE { cx: 420, cy: 32 }).unwrap();
        let mut pin = Pin::new(1.0).unwrap();
        let row = D2D_RECT_F { left: 0.0, top: 0.0, right: 420.0, bottom: 32.0 };
        renderer.draw(|target| pin.draw(target, &row, true, 1.0)).unwrap();
        assert!(pin.hit(Point { x: 250.0, y: 16.0 }));
        // The clock, centered, is not the pin.
        assert!(!pin.hit(Point { x: 210.0, y: 16.0 }));
        // SKL AC51: hidden, as during a notification, no click reaches it.
        pin.hide();
        assert!(!pin.hit(Point { x: 250.0, y: 16.0 }));
    }

    #[test]
    fn the_gear_mirrors_the_pin() {
        // CMP AC23: drawn just left of the island's center; a click there hits it, not the pin.
        let mut renderer = crate::render::Renderer::new().unwrap();
        renderer.resize(windows::Win32::Foundation::SIZE { cx: 420, cy: 32 }).unwrap();
        let mut pin = Pin::new(1.0).unwrap();
        let row = D2D_RECT_F { left: 0.0, top: 0.0, right: 420.0, bottom: 32.0 };
        renderer
            .draw(|target| {
                pin.draw(target, &row, true, 1.0);
                pin.draw_gear(target, &row, true, 1.0);
            })
            .unwrap();
        assert!(pin.gear_hit(Point { x: 170.0, y: 16.0 }));
        assert!(!pin.hit(Point { x: 170.0, y: 16.0 }));
        // Neither the clock nor the pin is the gear.
        assert!(!pin.gear_hit(Point { x: 210.0, y: 16.0 }));
        assert!(!pin.gear_hit(Point { x: 250.0, y: 16.0 }));
        // A notification shows no gear: hidden, no click reaches it.
        pin.hide_gear();
        assert!(!pin.gear_hit(Point { x: 170.0, y: 16.0 }));
    }

    #[test]
    fn the_update_icon_is_left_of_the_gear() {
        // UPD AC14: drawn just left of the gear; a click there hits it, not the gear.
        let mut renderer = crate::render::Renderer::new().unwrap();
        renderer.resize(windows::Win32::Foundation::SIZE { cx: 420, cy: 32 }).unwrap();
        let mut pin = Pin::new(1.0).unwrap();
        let row = D2D_RECT_F { left: 0.0, top: 0.0, right: 420.0, bottom: 32.0 };
        renderer
            .draw(|target| {
                pin.draw_gear(target, &row, false, 1.0);
                pin.draw_update(target, &row, 1.0);
            })
            .unwrap();
        assert!(pin.update_hit(Point { x: 146.0, y: 16.0 }));
        assert!(!pin.gear_hit(Point { x: 146.0, y: 16.0 }));
        // Neither the gear nor the clock is the update icon.
        assert!(!pin.update_hit(Point { x: 170.0, y: 16.0 }));
        assert!(!pin.update_hit(Point { x: 210.0, y: 16.0 }));
        // Hidden, as collapsed or during a notification, no click reaches it.
        pin.hide_update();
        assert!(!pin.update_hit(Point { x: 146.0, y: 16.0 }));
    }
}
