//! Simulated new mail notification, debug builds only (spec SKL, AC23 to
//! AC25): tests the notification scenarios without a Microsoft 365 account.
//! Not a registered component: no settings entry, no option, no request.

use std::time::Duration;

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

use super::list::{self, Brushes, Lines, Text};
use super::outlook365::CARD_HEIGHT;

const SENDER: &str = "Notch (simulated)";
const SUBJECT: &str = "Simulated new mail";
/// Same duration as a real new mail notification (OTK AC8).
pub const PEEK: Duration = Duration::from_secs(5);

/// The card shown by one simulated notification; dropped when the island collapses.
pub struct Simulation {
    text: Text,
    brushes: Option<Brushes>,
    /// Layout of the card, built for `layout_width`.
    card: Option<Lines>,
    layout_width: f32,
}

impl Simulation {
    pub fn new(scale: f32) -> Result<Self> {
        Ok(Self { text: Text::new(scale)?, brushes: None, card: None, layout_width: 0.0 })
    }

    /// Body height in DIPs.
    pub fn height(&self) -> f32 {
        CARD_HEIGHT
    }

    /// Draws the card in `body`, the slice laid out for it.
    pub fn draw(&mut self, target: &ID2D1RenderTarget, body: &D2D_RECT_F, scale: f32) {
        if self.brushes.is_none() {
            self.brushes = Brushes::new(target).ok();
        }
        let Some(brushes) = &self.brushes else { return };
        let width = body.right - body.left;
        if self.card.is_none() || width != self.layout_width {
            self.layout_width = width;
            self.card = self.text.lines(SENDER, "", SUBJECT, width).ok();
        }
        if let Some(card) = &self.card {
            let rect = list::row(body, 0, CARD_HEIGHT, scale);
            self.text.draw_lines(target, card, &rect, brushes);
        }
    }
}
