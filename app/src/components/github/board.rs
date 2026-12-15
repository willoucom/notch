//! The GitHub tab (spec "GitHub tab", design D9): sign-in rows, then three
//! columns. The text layouts are built when the tab is drawn and dropped with
//! the `Board` when it closes: at rest, nothing of it is left.

use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{HSTRING, Result, w};
use windows_numerics::Vector2;

use super::columns::{Column, Listed, MAX_ROWS, show};
use crate::components::list::{self, Targets};
use crate::components::{Point, fonts};
use crate::github::graphql::Kind;
use crate::github::news::Shown;

// Sizes in DIPs.
const COLUMN_WIDTH: f32 = 300.0;
const COLUMN_GAP: f32 = 12.0;
/// The island's insets on each side of the tab (SKL design "Tabs").
const INSET: f32 = 20.0;
const ERROR_ROW: f32 = 32.0;
const COLUMN_HEADER: f32 = 36.0;
const ROW: f32 = 44.0;
const LINE: f32 = 18.0;
const MORE_ROW: f32 = 22.0;
const EMPTY_ROW: f32 = 40.0;

/// A row of spec "Errors", above the columns: an account that needs a
/// sign-in; `None`: no account at all (spec AC4).
#[derive(Clone, Debug, PartialEq)]
pub struct SignInRow(pub Option<String>);

/// What the tab shows.
pub struct View<'a, 'b> {
    pub errors: &'b [SignInRow],
    pub items: &'b [Shown<'a>],
    /// Several accounts: each row ends with its account (spec AC22).
    pub several: bool,
    /// Now, in Unix seconds.
    pub now: i64,
}

/// What a click on the tab asks the component to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// The row of an item: its account and node id, and the link to open.
    Open { account: String, id: String, link: String },
    SignIn(Option<String>),
}

/// The tab's width in DIPs, insets included.
pub fn width() -> f32 {
    3.0 * COLUMN_WIDTH + 2.0 * COLUMN_GAP + 2.0 * INSET
}

fn columns<'a, 'b>(items: &'b [Shown<'a>], cap: usize) -> [Listed<'a, 'b>; 3] {
    Column::ALL.map(|column| show(items, column, cap))
}

fn column_height(listed: &Listed) -> f32 {
    if listed.rows.is_empty() {
        return EMPTY_ROW;
    }
    listed.rows.len() as f32 * ROW + if listed.more > 0 { MORE_ROW } else { 0.0 }
}

/// The height in DIPs of the tab's content with at most `cap` rows per column.
fn height(view: &View, cap: usize) -> f32 {
    let tallest = columns(view.items, cap).iter().map(column_height).fold(0.0, f32::max);
    view.errors.len() as f32 * ERROR_ROW + COLUMN_HEADER + tallest
}

/// The most rows per column that fit in `max` DIPs, from `MAX_ROWS` down to 1.
fn cap(view: &View, max: f32) -> usize {
    (1..=MAX_ROWS).rev().find(|&cap| height(view, cap) <= max).unwrap_or(1)
}

/// The tab's size in DIPs: width, insets included, and content height, each
/// at most `max`.
pub fn size(view: &View, max: (f32, f32)) -> (f32, f32) {
    (width().min(max.0), height(view, cap(view, max.1)).min(max.1))
}

/// How long ago an ISO 8601 time was: `5m`, `3h`, `2d`, `3w`, `1y`.
pub fn ago(iso: &str, now: i64) -> String {
    let then = crate::github::unix(iso);
    if then == 0 {
        return String::new();
    }
    let minutes = (now - then).max(0) / 60;
    match minutes {
        0..60 => format!("{}m", minutes.max(1)),
        60..1_440 => format!("{}h", minutes / 60),
        1_440..20_160 => format!("{}d", minutes / 1_440),
        20_160..525_600 => format!("{}w", minutes / 10_080),
        _ => format!("{}y", minutes / 525_600),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Normal,
    Dim,
    Strong,
}

struct Formats {
    title: IDWriteTextFormat,
    text: IDWriteTextFormat,
}

impl Formats {
    fn new(factory: &IDWriteFactory, scale: f32) -> Result<Self> {
        let format = |weight, size: f32| -> Result<IDWriteTextFormat> {
            unsafe {
                let format = factory.CreateTextFormat(
                    &HSTRING::from("Segoe UI Variable Text"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size * scale,
                    w!("en-us"),
                )?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let sign = factory.CreateEllipsisTrimmingSign(&format)?;
                let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
                format.SetTrimming(&trimming, &sign)?;
                Ok(format)
            }
        };
        Ok(Self { title: format(DWRITE_FONT_WEIGHT_NORMAL, 13.0)?, text: format(DWRITE_FONT_WEIGHT_NORMAL, 12.0)? })
    }
}

struct Brushes {
    list: list::Brushes,
    /// The mark of a new item.
    accent: ID2D1SolidColorBrush,
}

enum Item {
    Text { x: f32, y: f32, layout: IDWriteTextLayout },
    Target { rect: D2D_RECT_F, action: usize },
    Mark { x: f32, y: f32 },
}

/// The layouts for one size and one state of the content.
struct Cache {
    key: (f32, f32, u64),
    items: Vec<Item>,
    actions: Vec<Action>,
}

pub struct Board {
    factory: Rc<IDWriteFactory>,
    formats: Formats,
    pub scale: f32,
    brushes: Option<Brushes>,
    cache: Option<Cache>,
    targets: Targets<usize>,
}

impl Board {
    pub fn new(scale: f32) -> Result<Self> {
        let factory = fonts::factory()?;
        let formats = Formats::new(&factory, scale)?;
        Ok(Self { factory, formats, scale, brushes: None, cache: None, targets: Targets::new() })
    }

    /// Draws the tab in `rect`. `generation` changes whenever `view` does.
    pub fn draw(&mut self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, view: &View, generation: u64) {
        if self.brushes.is_none() {
            self.brushes = (|| -> Result<Brushes> {
                let blue = D2D1_COLOR_F { r: 0.33, g: 0.62, b: 1.0, a: 1.0 };
                Ok(Brushes { list: list::Brushes::new(target)?, accent: unsafe { target.CreateSolidColorBrush(&blue, None)? } })
            })()
            .ok();
        }
        let Some(brushes) = &self.brushes else { return };
        let key = (rect.right - rect.left, rect.bottom - rect.top, generation);
        if self.cache.as_ref().is_none_or(|cache| cache.key != key) {
            self.cache = self.build(view, key, brushes).ok();
            self.targets.reset_hover();
        }
        let Some(cache) = &self.cache else { return };
        let s = self.scale;
        self.targets.clear();
        let shift = |r: &D2D_RECT_F| D2D_RECT_F {
            left: r.left + rect.left,
            top: r.top + rect.top,
            right: r.right + rect.left,
            bottom: r.bottom + rect.top,
        };
        for item in &cache.items {
            match item {
                Item::Text { x, y, layout } => unsafe {
                    let at = Vector2 { X: rect.left + x, Y: rect.top + y };
                    target.DrawTextLayout(at, layout, &brushes.list.white, D2D1_DRAW_TEXT_OPTIONS_CLIP);
                },
                Item::Target { rect: area, action } => self.targets.add(target, shift(area), *action, s, &brushes.list),
                Item::Mark { x, y } => unsafe {
                    let dot = D2D1_ELLIPSE { point: Vector2 { X: rect.left + x, Y: rect.top + y }, radiusX: 3.0 * s, radiusY: 3.0 * s };
                    target.FillEllipse(&dot, &brushes.accent);
                },
            }
        }
    }

    pub fn click(&self, point: Point) -> Option<Action> {
        let cache = self.cache.as_ref()?;
        self.targets.hit(point).and_then(|index| cache.actions.get(index).cloned())
    }

    /// Returns true when the hovered area changed.
    pub fn hover(&mut self, point: Option<Point>) -> bool {
        self.targets.hover(point)
    }

    fn text(&self, parts: &[(&str, Tone)], format: &IDWriteTextFormat, width: f32, height: f32, brushes: &Brushes) -> Result<IDWriteTextLayout> {
        let text: String = parts.iter().map(|(part, _)| *part).collect();
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let layout = self.factory.CreateTextLayout(&wide, format, width.max(0.0), height)?;
            let mut start = 0u32;
            for (part, tone) in parts {
                let length = part.encode_utf16().count() as u32;
                let range = DWRITE_TEXT_RANGE { startPosition: start, length };
                match tone {
                    Tone::Dim => layout.SetDrawingEffect(&brushes.list.secondary, range)?,
                    Tone::Strong => layout.SetFontWeight(DWRITE_FONT_WEIGHT_SEMI_BOLD, range)?,
                    Tone::Normal => {}
                }
                start += length;
            }
            Ok(layout)
        }
    }

    fn build(&self, view: &View, key: (f32, f32, u64), brushes: &Brushes) -> Result<Cache> {
        let s = self.scale;
        let (width, height) = (key.0, key.1);
        let mut items = Vec::new();
        let mut actions = Vec::new();
        let mut y = 0.0;
        for SignInRow(account) in view.errors {
            let rect = D2D_RECT_F { left: 0.0, top: y, right: width, bottom: y + ERROR_ROW * s };
            items.push(Item::Target { rect, action: actions.len() });
            actions.push(Action::SignIn(account.clone()));
            let mut parts = vec![("Sign in to see your GitHub activity", Tone::Normal)];
            if let Some(account) = account {
                parts.extend([(" · ", Tone::Dim), (account.as_str(), Tone::Dim)]);
            }
            let layout = self.text(&parts, &self.formats.title, width, ERROR_ROW * s, brushes)?;
            items.push(Item::Text { x: 0.0, y, layout });
            y += ERROR_ROW * s;
        }
        let cap = cap(view, height / s);
        let column_width = ((width - 2.0 * COLUMN_GAP * s) / 3.0).max(0.0);
        for (index, listed) in columns(view.items, cap).iter().enumerate() {
            let x = index as f32 * (column_width + COLUMN_GAP * s);
            let count = if listed.new > 0 { listed.new.to_string() } else { String::new() };
            let parts = [(listed.column.name(), Tone::Strong), ("  ", Tone::Normal), (count.as_str(), Tone::Dim)];
            let layout = self.text(&parts, &self.formats.title, column_width, COLUMN_HEADER * s, brushes)?;
            items.push(Item::Text { x, y, layout });
            let mut row_y = y + COLUMN_HEADER * s;
            if listed.rows.is_empty() {
                let layout = self.text(&[("Nothing open", Tone::Dim)], &self.formats.text, column_width, EMPTY_ROW * s, brushes)?;
                items.push(Item::Text { x, y: row_y, layout });
            }
            for shown in &listed.rows {
                let rect = D2D_RECT_F { left: x, top: row_y, right: x + column_width, bottom: row_y + ROW * s };
                let light = &shown.item.light;
                let link = shown.new.as_ref().map_or(light.url.clone(), |trigger| trigger.link.clone());
                items.push(Item::Target { rect, action: actions.len() });
                actions.push(Action::Open { account: shown.account.to_string(), id: light.id.clone(), link });
                self.row(&mut items, view, shown, (x, row_y, column_width), brushes)?;
                row_y += ROW * s;
            }
            if listed.more > 0 {
                let more = format!("{} more", listed.more);
                let layout = self.text(&[(more.as_str(), Tone::Dim)], &self.formats.text, column_width, MORE_ROW * s, brushes)?;
                items.push(Item::Text { x, y: row_y, layout });
            }
        }
        Ok(Cache { key, items, actions })
    }

    /// An item on two lines (spec "GitHub tab").
    fn row(&self, items: &mut Vec<Item>, view: &View, shown: &Shown, (x, y, width): (f32, f32, f32), brushes: &Brushes) -> Result<()> {
        let s = self.scale;
        let light = &shown.item.light;
        let indent = 12.0 * s;
        let top = y + (ROW - 2.0 * LINE) * s / 2.0;
        if shown.new.is_some() {
            items.push(Item::Mark { x: x + 3.0 * s, y: top + LINE * s / 2.0 });
        }
        let number = format!("#{} ", light.number);
        let title_tone = if shown.new.is_some() { Tone::Strong } else { Tone::Normal };
        let first = self.text(&[(number.as_str(), Tone::Dim), (light.title.as_str(), title_tone)], &self.formats.title, width - indent, LINE * s, brushes)?;
        items.push(Item::Text { x: x + indent, y: top, layout: first });

        let mark = match light.kind {
            Kind::Issue => "Issue",
            Kind::PullRequest => "PR",
        };
        let mut parts: Vec<(String, Tone)> = Vec::new();
        match &shown.new {
            Some(trigger) => {
                parts.push((format!("{} {}", trigger.what.text(), ago(&trigger.at, view.now)), Tone::Normal));
                parts.push((format!(" · {mark} · {}", light.repo), Tone::Dim));
            }
            None => parts.push((format!("{mark} · {} · {}", light.repo, ago(&light.updated_at, view.now)), Tone::Dim)),
        }
        if view.several {
            parts.push((format!(" · {}", shown.account), Tone::Dim));
        }
        let parts: Vec<(&str, Tone)> = parts.iter().map(|(text, tone)| (text.as_str(), *tone)).collect();
        let second = self.text(&parts, &self.formats.text, width - indent, LINE * s, brushes)?;
        items.push(Item::Text { x: x + indent, y: top + LINE * s, layout: second });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::graphql::Roles;
    use crate::github::news::tests::light;
    use crate::github::news::{Item as Tracked, Trigger, What};

    #[test]
    fn ages() {
        let now = crate::github::unix("2026-12-08T12:00:00Z");
        assert_eq!(ago("2026-12-08T11:59:30Z", now), "1m");
        assert_eq!(ago("2026-12-08T09:00:00Z", now), "3h");
        assert_eq!(ago("2026-12-05T12:00:00Z", now), "3d");
        assert_eq!(ago("not a time", now), "");
    }

    fn tracked(count: usize, roles: Roles) -> Vec<Tracked> {
        (0..count)
            .map(|i| Tracked { light: light(&format!("I{i:02}"), Kind::Issue, "bob", "2026-12-02T10:00:00Z"), roles, ..Tracked::default() })
            .collect()
    }

    #[test]
    fn rows_shrink_to_fit_a_short_monitor() {
        // GHB AC15: 13 mine, 10 rows then "3 more" when there is room.
        let items = tracked(13, Roles { author: true, ..Roles::default() });
        let shown: Vec<Shown> = items.iter().map(|item| Shown { account: "me", item, new: None }).collect();
        let view = View { errors: &[], items: &shown, several: false, now: 0 };
        let full = height(&view, MAX_ROWS);
        assert_eq!(full, COLUMN_HEADER + 10.0 * ROW + MORE_ROW);
        assert_eq!(cap(&view, full), MAX_ROWS);
        assert_eq!(cap(&view, full - 1.0), 9);
        assert_eq!(size(&view, (800.0, 10_000.0)), (800.0, full));
    }

    /// The board drawn into an off-screen surface, as in the island.
    fn drawn(view: &View) -> Board {
        let (width, height) = (width(), 900.0);
        let mut renderer = crate::render::Renderer::new().unwrap();
        renderer.resize(windows::Win32::Foundation::SIZE { cx: width as i32, cy: height as i32 }).unwrap();
        let mut board = Board::new(1.0).unwrap();
        let rect = D2D_RECT_F { left: 0.0, top: 0.0, right: width, bottom: height };
        renderer.draw(|target| board.draw(target, &rect, view, 1)).unwrap();
        board
    }

    fn clicks(board: &Board) -> Vec<Action> {
        let cache = board.cache.as_ref().expect("the board was built");
        cache
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Target { rect, .. } => Some(Point { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }),
                _ => None,
            })
            .filter_map(|point| board.click(point))
            .collect()
    }

    #[test]
    fn a_click_opens_the_latest_new_comment() {
        // GHB AC16: a new item opens on its latest new comment; another on itself.
        let items = tracked(2, Roles { author: true, ..Roles::default() });
        let comment = "https://github.com/acme/app/issues/7#issuecomment-1".to_string();
        let shown = [
            Shown { account: "me", item: &items[0], new: Some(Trigger { at: "2026-12-03T10:00:00Z".into(), what: What::Comments(2), link: comment.clone() }) },
            Shown { account: "me", item: &items[1], new: None },
        ];
        let errors = [SignInRow(Some("other".into()))];
        let view = View { errors: &errors, items: &shown, several: true, now: 0 };
        assert_eq!(
            clicks(&drawn(&view)),
            [
                Action::SignIn(Some("other".into())),
                Action::Open { account: "me".into(), id: "I00".into(), link: comment },
                Action::Open { account: "me".into(), id: "I01".into(), link: items[1].light.url.clone() },
            ]
        );
    }
}
