//! The row of tab headers of the expanded island (spec SKL "Tabs", design
//! "Tabs"): "Home", then the tabs of the enabled components.
//!
//! Its resources exist only while a component is enabled or the island is
//! expanded: with every component disabled, they are released at the
//! collapse, so that no DirectWrite factory is left (CMP AC10).

use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{Result, w};
use windows_numerics::Vector2;

use super::Point;

/// Height of the row, in DIPs.
pub const ROW_HEIGHT: f32 = 28.0;
const FONT_SIZE: f32 = 12.0;
/// Height of a header's pill, in DIPs.
const PILL_HEIGHT: f32 = 22.0;
/// Space between a header's text and its pill's edge, in DIPs.
const PILL_PADDING: f32 = 10.0;
/// Space between two headers, in DIPs.
const HEADER_GAP: f32 = 4.0;

/// A tab: `None` for "Home", otherwise the component's `REGISTRY` index.
pub type Tab = Option<usize>;

struct Brushes {
    shown: ID2D1SolidColorBrush,
    other: ID2D1SolidColorBrush,
    pill: ID2D1SolidColorBrush,
}

pub struct Headers {
    factory: Rc<IDWriteFactory>,
    format: IDWriteTextFormat,
    scale: f32,
    /// The titles of the last frame, their layouts and widths in pixels.
    layouts: Vec<(String, IDWriteTextLayout, f32)>,
    brushes: Option<Brushes>,
    /// The headers of the last frame, for the clicks.
    targets: Vec<(D2D_RECT_F, Tab)>,
}

impl Headers {
    pub fn new(scale: f32) -> Result<Self> {
        let factory = super::fonts::factory()?;
        let format = text_format(&factory, scale)?;
        Ok(Self { factory, format, scale, layouts: Vec::new(), brushes: None, targets: Vec::new() })
    }

    /// Releases the brushes, made again at the next frame (SKL design D10).
    pub fn release_device_resources(&mut self) {
        self.brushes = None;
    }

    /// Draws the headers in `row`, the `shown` one highlighted (SKL AC35,
    /// AC36); none while the settings panel is shown (`None`, CMP AC24).
    pub fn draw(&mut self, target: &ID2D1RenderTarget, row: &D2D_RECT_F, tabs: &[(Tab, String)], shown: Option<Tab>, scale: f32) {
        if scale != self.scale {
            let Ok(format) = text_format(&self.factory, scale) else { return };
            self.format = format;
            self.scale = scale;
            self.layouts.clear();
        }
        if self.layouts.len() != tabs.len() || self.layouts.iter().zip(tabs).any(|((old, ..), (_, new))| old != new) {
            self.layouts = tabs.iter().filter_map(|(_, title)| self.layout(title).ok()).collect();
        }
        if self.brushes.is_none() {
            let color = |v: f32, a: f32| D2D1_COLOR_F { r: v, g: v, b: v, a };
            self.brushes = unsafe {
                (|| -> Result<Brushes> {
                    Ok(Brushes {
                        shown: target.CreateSolidColorBrush(&color(1.0, 1.0), None)?,
                        other: target.CreateSolidColorBrush(&color(1.0, 0.55), None)?,
                        pill: target.CreateSolidColorBrush(&color(0.25, 1.0), None)?,
                    })
                })()
                .ok()
            };
        }
        let Some(brushes) = &self.brushes else { return };
        let s = scale;
        let top = row.top + (row.bottom - row.top - PILL_HEIGHT * s) / 2.0;
        // Centered: the island is centered too, so each header stays at the same
        // place on screen whatever the tab's width, and the mouse stays over the
        // header just clicked when the island shrinks (SKL AC37).
        let total: f32 = self.layouts.iter().map(|(_, _, width)| width + 2.0 * PILL_PADDING * s).sum::<f32>()
            + HEADER_GAP * s * self.layouts.len().saturating_sub(1) as f32;
        let mut left = row.left + ((row.right - row.left - total) / 2.0).max(0.0);
        self.targets.clear();
        for ((tab, _), (_, layout, width)) in tabs.iter().zip(&self.layouts) {
            let pill = D2D_RECT_F {
                left,
                top,
                right: (left + width + 2.0 * PILL_PADDING * s).min(row.right),
                bottom: top + PILL_HEIGHT * s,
            };
            if pill.right <= pill.left {
                break;
            }
            let is_shown = shown == Some(*tab);
            unsafe {
                if is_shown {
                    let rounded = D2D1_ROUNDED_RECT { rect: pill, radiusX: PILL_HEIGHT * s / 2.0, radiusY: PILL_HEIGHT * s / 2.0 };
                    target.FillRoundedRectangle(&rounded, &brushes.pill);
                }
                let _ = layout.SetMaxWidth((pill.right - pill.left - 2.0 * PILL_PADDING * s).max(0.0));
                let _ = layout.SetMaxHeight(pill.bottom - pill.top);
                target.DrawTextLayout(
                    Vector2 { X: pill.left + PILL_PADDING * s, Y: pill.top },
                    layout,
                    if is_shown { &brushes.shown } else { &brushes.other },
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
            self.targets.push((pill, *tab));
            left = pill.right + HEADER_GAP * s;
        }
    }

    /// The header under a point of the last frame.
    pub fn hit(&self, point: Point) -> Option<Tab> {
        self.targets.iter().find(|(rect, _)| point.within(rect)).map(|(_, tab)| *tab)
    }

    /// The headers are no longer shown: no click reaches them.
    pub fn hide(&mut self) {
        self.targets.clear();
    }

    fn layout(&self, title: &str) -> Result<(String, IDWriteTextLayout, f32)> {
        let wide: Vec<u16> = title.encode_utf16().collect();
        unsafe {
            let layout = self.factory.CreateTextLayout(&wide, &self.format, 10_000.0, PILL_HEIGHT * self.scale)?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            Ok((title.to_string(), layout, metrics.widthIncludingTrailingWhitespace))
        }
    }
}

fn text_format(factory: &IDWriteFactory, scale: f32) -> Result<IDWriteTextFormat> {
    unsafe {
        let format = factory.CreateTextFormat(
            w!("Segoe UI Variable Text"),
            None,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            FONT_SIZE * scale,
            w!("en-us"),
        )?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let ellipsis = factory.CreateEllipsisTrimmingSign(&format)?;
        let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
        format.SetTrimming(&trimming, &ellipsis)?;
        Ok(format)
    }
}

/// The tabs in header order: "Home", then the components' tabs in `REGISTRY`
/// order (SKL "Tabs").
pub fn order(titles: impl Iterator<Item = (usize, Option<String>)>) -> Vec<(Tab, String)> {
    std::iter::once((None, "Home".to_string()))
        .chain(titles.filter_map(|(index, title)| title.map(|title| (Some(index), title))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_comes_first_and_always() {
        // SKL AC35: no component tab, "Home" alone.
        assert_eq!(order(std::iter::empty()), [(None, "Home".to_string())]);
        // SKL AC36: then the components' tabs, in order.
        let titles = [(0, None), (5, Some("GitLab 3".to_string())), (2, Some("Other".to_string()))];
        let tabs: Vec<Tab> = order(titles.into_iter()).into_iter().map(|(tab, _)| tab).collect();
        assert_eq!(tabs, [None, Some(5), Some(2)]);
    }

    #[test]
    fn a_click_on_a_header_names_its_tab() {
        // SKL AC37: the headers drawn, a click on each gives its tab.
        let mut renderer = crate::render::Renderer::new().unwrap();
        renderer.resize(windows::Win32::Foundation::SIZE { cx: 400, cy: 28 }).unwrap();
        let mut headers = Headers::new(1.0).unwrap();
        let row = D2D_RECT_F { left: 0.0, top: 0.0, right: 400.0, bottom: 28.0 };
        let tabs = order([(5, Some("GitLab".to_string()))].into_iter());
        renderer.draw(|target| headers.draw(target, &row, &tabs, Some(None), 1.0)).unwrap();
        let mut hits: Vec<Tab> = Vec::new();
        for x in 0..400 {
            if let Some(tab) = headers.hit(Point { x: x as f32, y: 14.0 })
                && hits.last() != Some(&tab)
            {
                hits.push(tab);
            }
        }
        assert_eq!(hits, [None, Some(5)]);
    }
}
