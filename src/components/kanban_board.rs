//! The kanban board shown in a component's tab (spec KBN): error rows, then
//! lanes of columns, items grouped by project. The component gives the
//! content; the board lays it out, draws it and tells what a click asks for.
//! The text layouts are built when the tab is drawn and dropped with the
//! `Board` when it closes: at rest, nothing of it is left.

use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{HSTRING, Result, w};
use windows_numerics::Vector2;

use crate::components::list::{self, Targets};
use crate::components::{Point, fonts};

// Sizes in DIPs (design "Layout").
const COLUMN_WIDTH: f32 = 300.0;
const COLUMN_GAP: f32 = 12.0;
/// The island's insets on each side of the tab (SKL design "Tabs").
const INSET: f32 = 20.0;
const ERROR_ROW: f32 = 32.0;
const LANE_TITLE: f32 = 24.0;
const COLUMN_HEADER: f32 = 40.0;
const PROJECT_HEADER: f32 = 22.0;
const ROW: f32 = 40.0;
const LINE: f32 = 18.0;
const MORE_ROW: f32 = 22.0;
const EMPTY_ROW: f32 = 40.0;
const LANE_GAP: f32 = 12.0;
const BUTTON_WIDTH: f32 = 56.0;
const BUTTON_HEIGHT: f32 = 22.0;
const BUTTON_GAP: f32 = 8.0;

/// The rows a column shows at most (spec AC4).
pub const MAX_ROWS: usize = 10;

/// A part of an item's second line: dimmed, or highlighted when `strong`.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub text: String,
    pub strong: bool,
}

/// An item of a column.
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub project_path: String,
    pub project_name: String,
    pub account: String,
    /// Shown dimmed before the title, e.g. `!123`.
    pub reference: String,
    pub title: String,
    pub second: Vec<Part>,
    /// The address a click opens.
    pub open: String,
    /// The text the Copy button copies; no button when `None`.
    pub copy: Option<String>,
}

/// A column: its items in the component's order within a project.
#[derive(Clone, Debug, Default)]
pub struct Column {
    pub name: String,
    /// Shown when the column holds no item.
    pub empty: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default)]
pub struct Lane {
    pub title: String,
    pub columns: Vec<Column>,
}

/// A row of an account in error, above the lanes.
#[derive(Clone, Debug, PartialEq)]
pub struct ErrorRow {
    pub text: String,
    pub account: Option<String>,
}

/// What the board shows.
#[derive(Clone, Debug, Default)]
pub struct Content {
    pub errors: Vec<ErrorRow>,
    pub lanes: Vec<Lane>,
    /// Several accounts: project headers end with the account (spec AC3).
    pub several: bool,
    /// The copy text whose button shows "Copied".
    pub copied: Option<String>,
}

/// What a click on the board asks the component to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Click {
    Open(String),
    Copy(String),
    /// An error row, by its account.
    Error(Option<String>),
}

/// The items of one project in a column.
struct Group<'a> {
    account: &'a str,
    project_path: &'a str,
    project_name: &'a str,
    items: Vec<&'a Item>,
}

/// A column as the board shows it.
struct Shown<'a> {
    column: &'a Column,
    groups: Vec<Group<'a>>,
    /// The items beyond the cap, summed up as "N more".
    more: usize,
}

/// A column grouped by project, projects in alphabetical order, the
/// component's order kept within a project; at most `cap` rows (spec
/// "Layout", design D2).
fn show(column: &Column, cap: usize) -> Shown<'_> {
    let mut items: Vec<&Item> = column.items.iter().collect();
    // A stable sort: the component's order stays within a project.
    items.sort_by(|a, b| {
        a.project_name
            .to_lowercase()
            .cmp(&b.project_name.to_lowercase())
            .then_with(|| a.project_path.cmp(&b.project_path))
            .then_with(|| a.account.cmp(&b.account))
    });
    let mut groups: Vec<Group> = Vec::new();
    for item in items.into_iter().take(cap) {
        match groups.last_mut() {
            Some(group) if group.account == item.account && group.project_path == item.project_path => group.items.push(item),
            _ => groups.push(Group {
                account: &item.account,
                project_path: &item.project_path,
                project_name: &item.project_name,
                items: vec![item],
            }),
        }
    }
    Shown { column, groups, more: column.items.len().saturating_sub(cap) }
}

/// The most columns of a lane.
fn columns(content: &Content) -> usize {
    content.lanes.iter().map(|lane| lane.columns.len()).max().unwrap_or(0).max(1)
}

/// The board's width in DIPs, insets included (design D4).
fn width(content: &Content) -> f32 {
    let n = columns(content) as f32;
    n * COLUMN_WIDTH + (n - 1.0) * COLUMN_GAP + 2.0 * INSET
}

/// The height in DIPs of a column's content.
fn column_height(shown: &Shown) -> f32 {
    if shown.column.items.is_empty() {
        return EMPTY_ROW;
    }
    let rows: usize = shown.groups.iter().map(|group| group.items.len()).sum();
    shown.groups.len() as f32 * PROJECT_HEADER + rows as f32 * ROW + if shown.more > 0 { MORE_ROW } else { 0.0 }
}

fn lane_height(lane: &Lane, cap: usize) -> f32 {
    LANE_TITLE + COLUMN_HEADER + lane.columns.iter().map(|column| column_height(&show(column, cap))).fold(0.0, f32::max)
}

/// The height in DIPs of the board with at most `cap` rows per column.
fn height(content: &Content, cap: usize) -> f32 {
    let lanes: f32 = content.lanes.iter().map(|lane| lane_height(lane, cap)).sum();
    let gaps = content.lanes.len().saturating_sub(1) as f32 * LANE_GAP;
    content.errors.len() as f32 * ERROR_ROW + lanes + gaps
}

/// The most rows per column that fit in `max` DIPs, from `MAX_ROWS` down to 1
/// (spec AC5).
fn cap(content: &Content, max: f32) -> usize {
    (1..=MAX_ROWS).rev().find(|&cap| height(content, cap) <= max).unwrap_or(1)
}

/// The board's size in DIPs: width, insets included, and content height, each
/// at most `max`.
pub fn size(content: &Content, max: (f32, f32)) -> (f32, f32) {
    (width(content).min(max.0), height(content, cap(content, max.1)).min(max.1))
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
    header: IDWriteTextFormat,
    button: IDWriteTextFormat,
}

impl Formats {
    fn new(factory: &IDWriteFactory, scale: f32) -> Result<Self> {
        let format = |weight, size: f32, center: bool| -> Result<IDWriteTextFormat> {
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
                let alignment = if center { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING };
                format.SetTextAlignment(alignment)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let sign = factory.CreateEllipsisTrimmingSign(&format)?;
                let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
                format.SetTrimming(&trimming, &sign)?;
                Ok(format)
            }
        };
        let (regular, semibold) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD);
        Ok(Self {
            title: format(semibold, 13.0, false)?,
            text: format(regular, 12.0, false)?,
            header: format(semibold, 12.5, false)?,
            button: format(semibold, 12.0, true)?,
        })
    }
}

struct Brushes {
    list: list::Brushes,
    button: ID2D1SolidColorBrush,
}

enum Drawn {
    Text {
        x: f32,
        y: f32,
        layout: IDWriteTextLayout,
        #[cfg(test)]
        text: String,
    },
    Target { rect: D2D_RECT_F, click: usize },
    Button { rect: D2D_RECT_F },
}

/// The layouts for one size and one state of the content.
struct Cache {
    key: (f32, f32, u64),
    drawn: Vec<Drawn>,
    clicks: Vec<Click>,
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

    /// Draws the board in `rect`. `generation` changes whenever `content` does.
    pub fn draw(&mut self, target: &ID2D1RenderTarget, rect: &D2D_RECT_F, content: &Content, generation: u64) {
        if self.brushes.is_none() {
            self.brushes = (|| -> Result<Brushes> {
                let grey = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.18 };
                Ok(Brushes { list: list::Brushes::new(target)?, button: unsafe { target.CreateSolidColorBrush(&grey, None)? } })
            })()
            .ok();
        }
        let Some(brushes) = &self.brushes else { return };
        let key = (rect.right - rect.left, rect.bottom - rect.top, generation);
        if self.cache.as_ref().is_none_or(|cache| cache.key != key) {
            self.cache = self.build(content, key, brushes).ok();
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
        for drawn in &cache.drawn {
            match drawn {
                Drawn::Text { x, y, layout, .. } => unsafe {
                    let at = Vector2 { X: rect.left + x, Y: rect.top + y };
                    target.DrawTextLayout(at, layout, &brushes.list.white, D2D1_DRAW_TEXT_OPTIONS_CLIP);
                },
                Drawn::Target { rect: area, click } => self.targets.add(target, shift(area), *click, s, &brushes.list),
                Drawn::Button { rect: area } => unsafe {
                    let radius = BUTTON_HEIGHT * s / 2.0;
                    let shape = D2D1_ROUNDED_RECT { rect: shift(area), radiusX: radius, radiusY: radius };
                    target.FillRoundedRectangle(&shape, &brushes.button);
                },
            }
        }
    }

    pub fn click(&self, point: Point) -> Option<Click> {
        let cache = self.cache.as_ref()?;
        self.targets.hit(point).and_then(|index| cache.clicks.get(index).cloned())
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

    /// A text at `(x, y)`, laid out in `width` × `height` pixels.
    fn label(&self, drawn: &mut Vec<Drawn>, (x, y, width, height): (f32, f32, f32, f32), parts: &[(&str, Tone)], format: &IDWriteTextFormat, brushes: &Brushes) -> Result<()> {
        let layout = self.text(parts, format, width, height, brushes)?;
        drawn.push(Drawn::Text {
            x,
            y,
            layout,
            #[cfg(test)]
            text: parts.iter().map(|(part, _)| *part).collect(),
        });
        Ok(())
    }

    fn build(&self, content: &Content, key: (f32, f32, u64), brushes: &Brushes) -> Result<Cache> {
        let s = self.scale;
        let (width, height) = (key.0, key.1);
        let mut drawn = Vec::new();
        let mut clicks = Vec::new();
        let mut target = |drawn: &mut Vec<Drawn>, rect: D2D_RECT_F, click: Click| {
            drawn.push(Drawn::Target { rect, click: clicks.len() });
            clicks.push(click);
        };
        let mut y = 0.0;
        for error in &content.errors {
            let rect = D2D_RECT_F { left: 0.0, top: y, right: width, bottom: y + ERROR_ROW * s };
            target(&mut drawn, rect, Click::Error(error.account.clone()));
            let mut parts = vec![(error.text.as_str(), Tone::Normal)];
            if let Some(account) = &error.account {
                parts.extend([(" · ", Tone::Dim), (account.as_str(), Tone::Dim)]);
            }
            self.label(&mut drawn, (0.0, y, width, ERROR_ROW * s), &parts, &self.formats.title, brushes)?;
            y += ERROR_ROW * s;
        }
        let cap = cap(content, height / s);
        let n = columns(content) as f32;
        let column_width = ((width - (n - 1.0) * COLUMN_GAP * s) / n).max(0.0);
        for lane in &content.lanes {
            self.label(&mut drawn, (0.0, y, width, LANE_TITLE * s), &[(lane.title.as_str(), Tone::Dim)], &self.formats.header, brushes)?;
            let top = y + LANE_TITLE * s;
            let mut bottom = top;
            for (index, column) in lane.columns.iter().enumerate() {
                let shown = show(column, cap);
                let x = index as f32 * (column_width + COLUMN_GAP * s);
                let count = column.items.len().to_string();
                let parts = [(column.name.as_str(), Tone::Normal), ("  ", Tone::Normal), (count.as_str(), Tone::Dim)];
                self.label(&mut drawn, (x, top, column_width, COLUMN_HEADER * s), &parts, &self.formats.title, brushes)?;
                let mut row_y = top + COLUMN_HEADER * s;
                if column.items.is_empty() {
                    let empty = [(column.empty.as_str(), Tone::Dim)];
                    self.label(&mut drawn, (x, row_y, column_width, EMPTY_ROW * s), &empty, &self.formats.text, brushes)?;
                    row_y += EMPTY_ROW * s;
                }
                for group in &shown.groups {
                    let path = match group.project_path.rsplit_once('/') {
                        Some((path, _)) => format!("{path}/"),
                        None => String::new(),
                    };
                    let mut parts = vec![(path.as_str(), Tone::Dim), (group.project_name, Tone::Normal)];
                    if content.several {
                        parts.extend([(" · ", Tone::Dim), (group.account, Tone::Dim)]);
                    }
                    self.label(&mut drawn, (x, row_y, column_width, PROJECT_HEADER * s), &parts, &self.formats.header, brushes)?;
                    row_y += PROJECT_HEADER * s;
                    for item in &group.items {
                        self.row(&mut drawn, &mut target, content, item, (x, row_y, column_width), brushes)?;
                        row_y += ROW * s;
                    }
                }
                if shown.more > 0 {
                    let more = format!("{} more", shown.more);
                    self.label(&mut drawn, (x, row_y, column_width, MORE_ROW * s), &[(more.as_str(), Tone::Dim)], &self.formats.text, brushes)?;
                    row_y += MORE_ROW * s;
                }
                bottom = f32::max(bottom, row_y);
            }
            y = bottom + LANE_GAP * s;
        }
        Ok(Cache { key, drawn, clicks })
    }

    /// An item on two lines, with its Copy button (spec "Items").
    fn row(
        &self,
        drawn: &mut Vec<Drawn>,
        target: &mut impl FnMut(&mut Vec<Drawn>, D2D_RECT_F, Click),
        content: &Content,
        item: &Item,
        (x, y, width): (f32, f32, f32),
        brushes: &Brushes,
    ) -> Result<()> {
        let s = self.scale;
        let rect = D2D_RECT_F { left: x, top: y, right: x + width, bottom: y + ROW * s };
        let mut text_width = width;
        if let Some(copy) = &item.copy {
            let button = D2D_RECT_F {
                left: rect.right - BUTTON_WIDTH * s,
                top: y + (ROW - BUTTON_HEIGHT) * s / 2.0,
                right: rect.right,
                bottom: y + (ROW + BUTTON_HEIGHT) * s / 2.0,
            };
            // Before the row, so that it takes the clicks on it.
            target(drawn, button, Click::Copy(copy.clone()));
            target(drawn, rect, Click::Open(item.open.clone()));
            drawn.push(Drawn::Button { rect: button });
            let label = if content.copied.as_ref() == Some(copy) { "Copied" } else { "Copy" };
            let area = (button.left, button.top, button.right - button.left, button.bottom - button.top);
            self.label(drawn, area, &[(label, Tone::Normal)], &self.formats.button, brushes)?;
            text_width -= (BUTTON_WIDTH + BUTTON_GAP) * s;
        } else {
            target(drawn, rect, Click::Open(item.open.clone()));
        }
        let top = y + (ROW - 2.0 * LINE) * s / 2.0;
        let reference = format!("{} ", item.reference);
        let first = [(reference.as_str(), Tone::Dim), (item.title.as_str(), Tone::Normal)];
        self.label(drawn, (x, top, text_width, LINE * s), &first, &self.formats.title, brushes)?;
        let parts: Vec<(&str, Tone)> =
            item.second.iter().map(|part| (part.text.as_str(), if part.strong { Tone::Strong } else { Tone::Dim })).collect();
        self.label(drawn, (x, top + LINE * s, text_width, LINE * s), &parts, &self.formats.text, brushes)?;
        Ok(())
    }
}

/// How long ago an ISO 8601 time was: `5m`, `3h`, `2d`, `3w`, `1y`.
pub fn ago(iso: &str, now: i64) -> String {
    let Some(then) = seconds(iso) else { return String::new() };
    let minutes = (now - then).max(0) / 60;
    match minutes {
        0..60 => format!("{}m", minutes.max(1)),
        60..1_440 => format!("{}h", minutes / 60),
        1_440..20_160 => format!("{}d", minutes / 1_440),
        20_160..525_600 => format!("{}w", minutes / 10_080),
        _ => format!("{}y", minutes / 525_600),
    }
}

/// Seconds since 1970 of an ISO 8601 time (`2026-12-01T10:00:00Z`, with
/// optional fraction and `±hh:mm` offset).
fn seconds(iso: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    let zone = iso.get(19..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone.as_bytes().first() {
        Some(b'+' | b'-') => {
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let hours = zone.get(1..3)?.parse::<i64>().ok()?;
            let minutes = zone.get(4..6).and_then(|m| m.parse::<i64>().ok()).unwrap_or(0);
            sign * (hours * 3600 + minutes * 60)
        }
        _ => 0,
    };
    // Days from civil (Howard Hinnant's algorithm).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages() {
        let now = seconds("2026-12-08T12:00:00Z").unwrap();
        assert_eq!(ago("2026-12-08T11:59:30Z", now), "1m");
        assert_eq!(ago("2026-12-08T11:15:00.123Z", now), "45m");
        assert_eq!(ago("2026-12-08T09:00:00Z", now), "3h");
        // An offset is taken into account: 11:00+01:00 is 10:00 UTC.
        assert_eq!(ago("2026-12-08T11:00:00+01:00", now), "2h");
        assert_eq!(ago("2026-12-05T12:00:00Z", now), "3d");
        assert_eq!(ago("2026-11-10T12:00:00Z", now), "4w");
        assert_eq!(ago("2024-12-08T12:00:00Z", now), "2y");
        assert_eq!(ago("not a time", now), "");
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
    }

    fn item(project_path: &str, account: &str, id: &str) -> Item {
        Item {
            project_path: project_path.into(),
            project_name: project_path.rsplit('/').next().unwrap_or_default().into(),
            account: account.into(),
            reference: format!("#{id}"),
            title: format!("Item {id}"),
            open: format!("https://example.com/{project_path}/{id}"),
            ..Item::default()
        }
    }

    fn column(name: &str, items: Vec<Item>) -> Column {
        Column { name: name.into(), empty: "Nothing".into(), items }
    }

    fn lanes(columns: Vec<Vec<Column>>) -> Vec<Lane> {
        columns.into_iter().enumerate().map(|(i, columns)| Lane { title: format!("Lane {i}"), columns }).collect()
    }

    /// The board drawn into an off-screen surface, as in the island.
    fn drawn(content: &Content) -> Board {
        let (width, height) = (width(content), 900.0);
        let mut renderer = crate::render::Renderer::new().unwrap();
        renderer.resize(windows::Win32::Foundation::SIZE { cx: width as i32, cy: height as i32 }).unwrap();
        let mut board = Board::new(1.0).unwrap();
        let rect = D2D_RECT_F { left: 0.0, top: 0.0, right: width, bottom: height };
        renderer.draw(|target| board.draw(target, &rect, content, 1)).unwrap();
        board
    }

    /// What a click in the middle of each of the board's targets does.
    fn clicks(board: &Board) -> Vec<Click> {
        let cache = board.cache.as_ref().expect("the board was built");
        cache
            .drawn
            .iter()
            .filter_map(|drawn| match drawn {
                Drawn::Target { rect, .. } => Some(Point { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }),
                _ => None,
            })
            .filter_map(|point| board.click(point))
            .collect()
    }

    /// The texts drawn, in drawing order.
    fn texts(board: &Board) -> Vec<String> {
        let cache = board.cache.as_ref().expect("the board was built");
        cache
            .drawn
            .iter()
            .filter_map(|drawn| match drawn {
                Drawn::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn lanes_and_columns_in_the_components_order() {
        // KBN AC1: two lanes of three columns, side by side in the given
        // order, each with its name and its number of items; D4: as wide as
        // three columns.
        let names = [["A", "B", "C"], ["D", "E", "F"]];
        let content = Content {
            lanes: lanes(names.iter().map(|lane| lane.iter().map(|name| column(name, vec![item("g/p", "a", name)])).collect()).collect()),
            ..Content::default()
        };
        assert_eq!(width(&content), 964.0);
        let texts = texts(&drawn(&content));
        let headers: Vec<&String> = texts.iter().filter(|text| text.ends_with("  1")).collect();
        assert_eq!(headers, ["A  1", "B  1", "C  1", "D  1", "E  1", "F  1"]);
        assert_eq!(texts.iter().filter(|text| text.starts_with("Lane ")).count(), 2);
    }

    #[test]
    fn grouped_by_project_in_alphabetical_order() {
        // KBN AC2: one header per project, projects in alphabetical order,
        // the component's order kept within a project.
        let items = vec![item("team/web", "a", "1"), item("other/Api", "a", "2"), item("team/web", "a", "3"), item("team/app", "a", "4")];
        let column = column("A", items);
        let shown = show(&column, MAX_ROWS);
        let groups: Vec<(&str, Vec<&str>)> =
            shown.groups.iter().map(|g| (g.project_name, g.items.iter().map(|i| i.title.as_str()).collect())).collect();
        assert_eq!(groups, [("Api", vec!["Item 2"]), ("app", vec!["Item 4"]), ("web", vec!["Item 1", "Item 3"])]);
        let content = Content { lanes: lanes(vec![vec![column]]), ..Content::default() };
        let texts = texts(&drawn(&content));
        assert!(texts.contains(&"other/Api".to_string()) && texts.contains(&"team/web".to_string()));
    }

    #[test]
    fn several_accounts_end_the_project_headers() {
        // KBN AC3.
        let one = Content { lanes: lanes(vec![vec![column("A", vec![item("team/web", "me@host", "1")])]]), ..Content::default() };
        assert!(texts(&drawn(&one)).contains(&"team/web".to_string()));
        let several = Content { several: true, ..one };
        assert!(texts(&drawn(&several)).contains(&"team/web · me@host".to_string()));
    }

    #[test]
    fn column_shows_ten_then_more() {
        // KBN AC4, GLB AC15: 13 items, 10 shown, then "3 more".
        let column = column("A", (0..13).map(|i| item("team/web", "a", &i.to_string())).collect());
        let shown = show(&column, MAX_ROWS);
        assert_eq!(shown.more, 3);
        assert_eq!(shown.groups.iter().map(|g| g.items.len()).sum::<usize>(), 10);
        let content = Content { lanes: lanes(vec![vec![column]]), ..Content::default() };
        assert!(texts(&drawn(&content)).contains(&"3 more".to_string()));
    }

    #[test]
    fn rows_shrink_to_fit_a_short_monitor() {
        // KBN AC5: 10 rows when there is room, fewer when not, at least one.
        let content = Content {
            lanes: lanes(vec![
                vec![column("A", vec![])],
                vec![column("B", (0..13).map(|i| item("team/web", "a", &i.to_string())).collect())],
            ]),
            ..Content::default()
        };
        let full = height(&content, MAX_ROWS);
        // Lane 0: header + empty text; lane 1: header + project + 10 rows + "3 more".
        let expected = 2.0 * (LANE_TITLE + COLUMN_HEADER) + EMPTY_ROW + PROJECT_HEADER + 10.0 * ROW + MORE_ROW + LANE_GAP;
        assert_eq!(full, expected);
        assert_eq!(cap(&content, full), MAX_ROWS);
        assert_eq!(cap(&content, full - 1.0), 9);
        assert_eq!(cap(&content, 10.0), 1);
    }

    #[test]
    fn never_wider_than_the_monitor() {
        // KBN AC6.
        let content = Content { lanes: lanes(vec![vec![column("A", vec![]), column("B", vec![]), column("C", vec![])]]), ..Content::default() };
        assert_eq!(size(&content, (800.0, 10_000.0)).0, 800.0);
    }

    #[test]
    fn empty_column_shows_the_components_text() {
        // KBN AC7.
        let content = Content { lanes: lanes(vec![vec![column("A", vec![])]]), ..Content::default() };
        assert!(texts(&drawn(&content)).contains(&"Nothing".to_string()));
    }

    #[test]
    fn an_item_shows_two_lines_and_opens() {
        // KBN AC8: reference and title, then the second line; a click opens.
        let mut one = item("team/web", "a", "7");
        one.second = vec![Part { text: "bob · ".into(), strong: false }, Part { text: "draft".into(), strong: true }];
        let content = Content { lanes: lanes(vec![vec![column("A", vec![one])]]), ..Content::default() };
        let board = drawn(&content);
        let texts = texts(&board);
        assert!(texts.contains(&"#7 Item 7".to_string()) && texts.contains(&"bob · draft".to_string()));
        assert_eq!(clicks(&board), [Click::Open("https://example.com/team/web/7".into())]);
    }

    #[test]
    fn copy_button_only_with_a_copy_text() {
        // KBN AC9: a Copy button for an item with a text to copy, "Copied"
        // for the one just copied, none without a text.
        let mut with = item("team/web", "a", "1");
        with.copy = Some("/review 1".into());
        let mut copied = item("team/web", "a", "2");
        copied.copy = Some("/review 2".into());
        let without = item("team/web", "a", "3");
        let content = Content {
            lanes: lanes(vec![vec![column("A", vec![with, copied, without])]]),
            copied: Some("/review 2".into()),
            ..Content::default()
        };
        let board = drawn(&content);
        let copies: Vec<Click> = clicks(&board).into_iter().filter(|click| matches!(click, Click::Copy(_))).collect();
        assert_eq!(copies, [Click::Copy("/review 1".into()), Click::Copy("/review 2".into())]);
        let texts = texts(&board);
        assert_eq!(texts.iter().filter(|text| *text == "Copy").count(), 1);
        assert_eq!(texts.iter().filter(|text| *text == "Copied").count(), 1);
    }

    #[test]
    fn error_rows_above_the_lanes() {
        // KBN AC10: a row per account in error, its text then its account; a
        // click gives its account.
        let errors = vec![
            ErrorRow { text: "Sign in".into(), account: Some("me@host".into()) },
            ErrorRow { text: "Sign in".into(), account: None },
        ];
        let content = Content { errors, lanes: lanes(vec![vec![column("A", vec![])]]), ..Content::default() };
        let board = drawn(&content);
        assert_eq!(clicks(&board), [Click::Error(Some("me@host".into())), Click::Error(None)]);
        assert_eq!(texts(&board)[..2], ["Sign in · me@host".to_string(), "Sign in".to_string()]);
    }
}
