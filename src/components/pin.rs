//! The pin of the expanded island (spec SKL "Minimizing to a line", design
//! D3): pushed in while the island is in its normal state, released while it
//! is minimized. A click on it switches the state.
//!
//! Its resources live as long as the tab headers' (CMP AC10).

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
const GLYPH_SIZE: f32 = 14.0;
/// Side of the click target, in DIPs.
const TARGET: f32 = 24.0;
/// From the island's center to the target's left edge, in DIPs: just right
/// of the clock, centered in the same row (spec CLK).
const OFFSET: f32 = 28.0;

pub struct Pin {
    factory: Rc<IDWriteFactory>,
    format: IDWriteTextFormat,
    scale: f32,
    brush: Option<ID2D1SolidColorBrush>,
    /// The target of the last frame, for the clicks; `None` when not drawn.
    target: Option<D2D_RECT_F>,
}

impl Pin {
    pub fn new(scale: f32) -> Result<Self> {
        let factory = super::fonts::factory()?;
        let format = text_format(&factory, scale)?;
        Ok(Self { factory, format, scale, brush: None, target: None })
    }

    /// Releases the brush, made again at the next frame (SKL design D10).
    pub fn release_device_resources(&mut self) {
        self.brush = None;
    }

    /// Draws the pin in the island's top `row` (SKL AC45).
    pub fn draw(&mut self, target: &ID2D1RenderTarget, row: &D2D_RECT_F, pushed: bool, scale: f32) {
        if scale != self.scale {
            let Ok(format) = text_format(&self.factory, scale) else { return };
            self.format = format;
            self.scale = scale;
        }
        if self.brush.is_none() {
            let white = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
            self.brush = unsafe { target.CreateSolidColorBrush(&white, None) }.ok();
        }
        let Some(brush) = &self.brush else { return };
        let s = scale;
        let left = (row.left + row.right) / 2.0 + OFFSET * s;
        let top = row.top + (row.bottom - row.top - TARGET * s) / 2.0;
        let rect = D2D_RECT_F { left, top, right: left + TARGET * s, bottom: top + TARGET * s };
        let glyph = [if pushed { PUSHED } else { RELEASED }];
        unsafe {
            target.DrawText(&glyph, &self.format, &rect, brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
        self.target = Some(rect);
    }

    /// Whether a point of the last frame is on the pin.
    pub fn hit(&self, point: Point) -> bool {
        self.target.is_some_and(|rect| point.within(&rect))
    }

    /// The pin is no longer shown: no click reaches it.
    pub fn hide(&mut self) {
        self.target = None;
    }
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
}
