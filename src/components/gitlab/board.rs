//! The GitLab tab (spec GLB "GitLab tab", design "GitLab tab"): error rows,
//! then two lanes of three columns. The text layouts are built when the tab is
//! drawn and dropped with the `Board` when it closes: at rest, nothing of it
//! is left.

use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{HSTRING, Result, w};
use windows_numerics::Vector2;

use super::columns::{Column, MAX_ROWS, Placed, Shown, show};
use crate::components::list::{self, Targets};
use crate::components::{Point, fonts};
use crate::gitlab::graphql::Light;

// Sizes in DIPs (design "GitLab tab").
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

/// A row of spec "Errors", above the lanes.
#[derive(Clone, Debug, PartialEq)]
pub enum ErrorRow {
    /// An account that needs a sign-in; `None`: no account at all (spec AC32).
    SignIn(Option<String>),
    /// An account whose personal access token expired (spec AC35).
    Token(String),
}

/// What the tab shows.
pub struct View<'a> {
    pub errors: &'a [ErrorRow],
    pub board: &'a [Placed<'a>],
    /// Several accounts: project headers end with the account (spec AC24).
    pub several: bool,
    /// A review command is set: others' merge requests have a Copy button.
    pub copy: bool,
    /// The address of the merge request whose Copy button shows "Copied".
    pub copied: Option<&'a str>,
    /// Now, in seconds since 1970 (UTC).
    pub now: i64,
}

/// What a click on the tab asks the component to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Open(String),
    Copy(String),
    SignIn(Option<String>),
    Token(String),
}

/// The tab's width in DIPs, insets included.
pub fn width() -> f32 {
    3.0 * COLUMN_WIDTH + 2.0 * COLUMN_GAP + 2.0 * INSET
}

/// The height in DIPs of a column's content.
fn column_height(shown: &Shown) -> f32 {
    if shown.total == 0 {
        return EMPTY_ROW;
    }
    let rows: usize = shown.groups.iter().map(|group| group.requests.len()).sum();
    shown.groups.len() as f32 * PROJECT_HEADER + rows as f32 * ROW + if shown.more > 0 { MORE_ROW } else { 0.0 }
}

fn lanes<'a>(board: &[Placed<'a>], cap: usize) -> [[Shown<'a>; 3]; 2] {
    [Column::MINE.map(|column| show(board, column, cap)), Column::OTHERS.map(|column| show(board, column, cap))]
}

fn lane_height(lane: &[Shown; 3]) -> f32 {
    LANE_TITLE + COLUMN_HEADER + lane.iter().map(column_height).fold(0.0, f32::max)
}

/// The height in DIPs of the tab's content with at most `cap` rows per column.
fn height(view: &View, cap: usize) -> f32 {
    let [mine, others] = lanes(view.board, cap);
    view.errors.len() as f32 * ERROR_ROW + lane_height(&mine) + LANE_GAP + lane_height(&others)
}

/// The most rows per column that fit in `max` DIPs, from `MAX_ROWS` down to 1
/// (design "GitLab tab").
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

/// Initials of a name: `Ada Lovelace` → `AL`.
fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|word| word.chars().next()).flat_map(char::to_uppercase).collect()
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

enum Item {
    Text { x: f32, y: f32, layout: IDWriteTextLayout },
    Target { rect: D2D_RECT_F, action: usize },
    Button { rect: D2D_RECT_F },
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
                let grey = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.18 };
                Ok(Brushes { list: list::Brushes::new(target)?, button: unsafe { target.CreateSolidColorBrush(&grey, None)? } })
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
                Item::Button { rect: area } => unsafe {
                    let radius = BUTTON_HEIGHT * s / 2.0;
                    let shape = D2D1_ROUNDED_RECT { rect: shift(area), radiusX: radius, radiusY: radius };
                    target.FillRoundedRectangle(&shape, &brushes.button);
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
        let mut action = |items: &mut Vec<Item>, rect: D2D_RECT_F, value: Action| {
            items.push(Item::Target { rect, action: actions.len() });
            actions.push(value);
        };
        let mut y = 0.0;
        for error in view.errors {
            let (label, account, value) = match error {
                ErrorRow::SignIn(account) => ("Sign in to see your merge requests", account.as_deref(), Action::SignIn(account.clone())),
                ErrorRow::Token(account) => ("Your GitLab token has expired", Some(account.as_str()), Action::Token(account.clone())),
            };
            let rect = D2D_RECT_F { left: 0.0, top: y, right: width, bottom: y + ERROR_ROW * s };
            action(&mut items, rect, value);
            let mut parts = vec![(label, Tone::Normal)];
            if let Some(account) = account {
                parts.extend([(" · ", Tone::Dim), (account, Tone::Dim)]);
            }
            let layout = self.text(&parts, &self.formats.title, width, ERROR_ROW * s, brushes)?;
            items.push(Item::Text { x: 0.0, y, layout });
            y += ERROR_ROW * s;
        }
        let cap = cap(view, height / s);
        let column_width = ((width - 2.0 * COLUMN_GAP * s) / 3.0).max(0.0);
        let titles = ["My merge requests", "Others' merge requests"];
        for (lane, title) in lanes(view.board, cap).iter().zip(titles) {
            let layout = self.text(&[(title, Tone::Dim)], &self.formats.header, width, LANE_TITLE * s, brushes)?;
            items.push(Item::Text { x: 0.0, y, layout });
            let top = y + LANE_TITLE * s;
            let mut bottom = top;
            for (index, shown) in lane.iter().enumerate() {
                let x = index as f32 * (column_width + COLUMN_GAP * s);
                let count = shown.total.to_string();
                let parts = [(shown.column.name(), Tone::Normal), ("  ", Tone::Normal), (count.as_str(), Tone::Dim)];
                let layout = self.text(&parts, &self.formats.title, column_width, COLUMN_HEADER * s, brushes)?;
                items.push(Item::Text { x, y: top, layout });
                let mut row_y = top + COLUMN_HEADER * s;
                if shown.total == 0 {
                    let layout = self.text(&[("No merge request", Tone::Dim)], &self.formats.text, column_width, EMPTY_ROW * s, brushes)?;
                    items.push(Item::Text { x, y: row_y, layout });
                    row_y += EMPTY_ROW * s;
                }
                for group in &shown.groups {
                    let (path, name) = match group.project_path.rsplit_once('/') {
                        Some((path, _)) => (format!("{path}/"), group.project_name),
                        None => (String::new(), group.project_name),
                    };
                    let mut parts = vec![(path.as_str(), Tone::Dim), (name, Tone::Normal)];
                    if view.several {
                        parts.extend([(" · ", Tone::Dim), (group.account, Tone::Dim)]);
                    }
                    let layout = self.text(&parts, &self.formats.header, column_width, PROJECT_HEADER * s, brushes)?;
                    items.push(Item::Text { x, y: row_y, layout });
                    row_y += PROJECT_HEADER * s;
                    for placed in &group.requests {
                        self.row(&mut items, &mut action, view, placed, (x, row_y, column_width), brushes)?;
                        row_y += ROW * s;
                    }
                }
                if shown.more > 0 {
                    let more = format!("{} more", shown.more);
                    let layout = self.text(&[(more.as_str(), Tone::Dim)], &self.formats.text, column_width, MORE_ROW * s, brushes)?;
                    items.push(Item::Text { x, y: row_y, layout });
                    row_y += MORE_ROW * s;
                }
                bottom = f32::max(bottom, row_y);
            }
            y = bottom + LANE_GAP * s;
        }
        Ok(Cache { key, items, actions })
    }

    /// A merge request on one or two lines (spec "GitLab tab").
    fn row(
        &self,
        items: &mut Vec<Item>,
        action: &mut impl FnMut(&mut Vec<Item>, D2D_RECT_F, Action),
        view: &View,
        placed: &Placed,
        (x, y, width): (f32, f32, f32),
        brushes: &Brushes,
    ) -> Result<()> {
        let s = self.scale;
        let request = placed.request;
        let light = &request.light;
        let mine = Column::MINE.contains(&placed.column);
        let rect = D2D_RECT_F { left: x, top: y, right: x + width, bottom: y + ROW * s };
        let copy = view.copy && !mine;
        let mut text_width = width;
        if copy {
            let button = D2D_RECT_F {
                left: rect.right - BUTTON_WIDTH * s,
                top: y + (ROW - BUTTON_HEIGHT) * s / 2.0,
                right: rect.right,
                bottom: y + (ROW + BUTTON_HEIGHT) * s / 2.0,
            };
            // Before the row, so that it takes the clicks on it.
            action(items, button, Action::Copy(light.web_url.clone()));
            action(items, rect, Action::Open(light.web_url.clone()));
            items.push(Item::Button { rect: button });
            let label = if view.copied == Some(light.web_url.as_str()) { "Copied" } else { "Copy" };
            let layout = self.text(&[(label, Tone::Normal)], &self.formats.button, button.right - button.left, button.bottom - button.top, brushes)?;
            items.push(Item::Text { x: button.left, y: button.top, layout });
            text_width -= (BUTTON_WIDTH + BUTTON_GAP) * s;
        } else {
            action(items, rect, Action::Open(light.web_url.clone()));
        }
        let top = y + (ROW - 2.0 * LINE) * s / 2.0;
        let number = format!("!{} ", light.iid);
        let first = self.text(&[(number.as_str(), Tone::Dim), (light.title.as_str(), Tone::Normal)], &self.formats.title, text_width, LINE * s, brushes)?;
        items.push(Item::Text { x, y: top, layout: first });

        let age = ago(&light.created_at, view.now);
        let mut parts: Vec<(String, Tone)> = Vec::new();
        if mine {
            if light.draft {
                parts.push(("draft · ".into(), Tone::Strong));
            }
            if placed.column == Column::Feedback {
                let feedback = request.feedback();
                let mut authors: Vec<&str> = Vec::new();
                for comment in &feedback {
                    if !authors.contains(&comment.author.name.as_str()) {
                        authors.push(&comment.author.name);
                    }
                }
                let noun = if feedback.len() == 1 { "comment" } else { "comments" };
                parts.push((format!("{} new {noun} from {} · ", feedback.len(), authors.join(", ")), Tone::Normal));
            }
            parts.extend(reviewers(light));
            parts.push((age, Tone::Dim));
        } else {
            parts.push((format!("{} · {age}", light.author.name), Tone::Dim));
            if placed.column == Column::Updated
                && let Some(push) = &request.summary.last_push
            {
                parts.push((format!(" · pushed {} ago", ago(push, view.now)), Tone::Normal));
            }
        }
        let parts: Vec<(&str, Tone)> = parts.iter().map(|(text, tone)| (text.as_str(), *tone)).collect();
        // The second line is dim unless a part says otherwise.
        let parts: Vec<(&str, Tone)> =
            parts.into_iter().map(|(text, tone)| (text, if tone == Tone::Normal { Tone::Dim } else { tone })).collect();
        let second = self.text(&parts, &self.formats.text, text_width, LINE * s, brushes)?;
        items.push(Item::Text { x, y: top + LINE * s, layout: second });
        Ok(())
    }
}

/// The reviewers of my merge request by name, those who approve it
/// highlighted, then the approvers who are not reviewers by their initials
/// (spec AC18), followed by a separator when there is any.
fn reviewers(light: &Light) -> Vec<(String, Tone)> {
    let mut parts = Vec::new();
    let approves = |username: &str| light.approvers.iter().any(|person| person.username == username);
    for (index, reviewer) in light.reviewers.iter().enumerate() {
        let separator = if index == 0 { "" } else { ", " };
        parts.push((separator.into(), Tone::Dim));
        let tone = if approves(&reviewer.username) { Tone::Strong } else { Tone::Dim };
        parts.push((reviewer.name.clone(), tone));
    }
    let others: Vec<String> = light
        .approvers
        .iter()
        .filter(|person| !light.reviewers.iter().any(|reviewer| reviewer.username == person.username))
        .map(|person| initials(&person.name))
        .collect();
    if !others.is_empty() {
        parts.push((format!(" + {}", others.join(" ")), Tone::Strong));
    }
    if !light.reviewers.is_empty() || !others.is_empty() {
        parts.push((" · ".into(), Tone::Dim));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitlab::facts::MergeRequest;
    use crate::gitlab::graphql::Person;

    fn named(username: &str, name: &str) -> Person {
        Person { username: username.into(), name: name.into() }
    }

    #[test]
    fn reviewers_and_approvers_of_my_merge_request() {
        // GLB AC18: two reviewers, one approves; an approver who is not a
        // reviewer shows by initials.
        let light = Light {
            reviewers: vec![named("ada", "Ada Lovelace"), named("alan", "Alan Turing")],
            approvers: vec![named("alan", "Alan Turing"), named("grace", "Grace Hopper")],
            ..Light::default()
        };
        let parts = reviewers(&light);
        let text: String = parts.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(text, "Ada Lovelace, Alan Turing + GH · ");
        let tone = |name: &str| parts.iter().find(|(text, _)| text == name).map(|(_, tone)| *tone);
        assert!(tone("Ada Lovelace") == Some(Tone::Dim));
        assert!(tone("Alan Turing") == Some(Tone::Strong));
        assert!(tone(" + GH") == Some(Tone::Strong));
        // No reviewer and no approver: nothing, not even the separator.
        assert!(reviewers(&Light::default()).is_empty());
    }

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

    #[test]
    fn initials_of_names() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("bob"), "B");
    }

    fn requests(count: usize) -> Vec<MergeRequest> {
        (0..count)
            .map(|i| MergeRequest {
                light: Light {
                    id: i.to_string(),
                    created_at: format!("c{i:03}"),
                    project_path: "group/app".into(),
                    project_name: "app".into(),
                    author: crate::gitlab::facts::tests::person("bob"),
                    ..Light::default()
                },
                summary: Default::default(),
            })
            .collect()
    }

    #[test]
    fn rows_shrink_to_fit_a_short_monitor() {
        // Design "GitLab tab": 13 to review; 10 rows when there is room.
        let requests = requests(13);
        let board = super::super::columns::place("me@gitlab.com", "me", &requests);
        let view = View { errors: &[], board: &board, several: false, copy: false, copied: None, now: 0 };
        let full = height(&view, MAX_ROWS);
        // Mine: header + "No merge request"; others: header + project + 10 rows + "3 more".
        let expected = 2.0 * (LANE_TITLE + COLUMN_HEADER) + EMPTY_ROW + PROJECT_HEADER + 10.0 * ROW + MORE_ROW + LANE_GAP;
        assert_eq!(full, expected);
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

    /// What a click in the middle of each of the board's targets does.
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

    /// Merge requests of bob's to review, and one of mine.
    fn mixed() -> Vec<MergeRequest> {
        let mut list = requests(3);
        for request in &mut list {
            request.light.web_url = format!("https://gitlab.com/group/app/-/merge_requests/{}", request.light.id);
        }
        let mut mine = requests(1).remove(0);
        mine.light.id = "9".into();
        mine.light.author = crate::gitlab::facts::tests::person("me");
        mine.light.web_url = "https://gitlab.com/group/app/-/merge_requests/9".into();
        list.push(mine);
        list
    }

    #[test]
    fn a_click_opens_the_merge_request() {
        // GLB AC14: the board is built for the tab's size; AC16: each merge
        // request opens on GitLab.
        let requests = mixed();
        let placed = super::super::columns::place("me@gitlab.com", "me", &requests);
        let view = View { errors: &[], board: &placed, several: false, copy: false, copied: None, now: 0 };
        let mut opened: Vec<String> = clicks(&drawn(&view))
            .into_iter()
            .map(|action| match action {
                Action::Open(link) => link,
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        opened.sort();
        let mut links: Vec<String> = requests.iter().map(|request| request.light.web_url.clone()).collect();
        links.sort();
        assert_eq!(opened, links);
    }

    #[test]
    fn copy_buttons_follow_the_review_command() {
        // GLB AC17: a review command gives a Copy button on others' merge
        // requests only; none without a review command.
        let requests = mixed();
        let placed = super::super::columns::place("me@gitlab.com", "me", &requests);
        let with = View { errors: &[], board: &placed, several: false, copy: true, copied: None, now: 0 };
        let copies: Vec<Action> = clicks(&drawn(&with)).into_iter().filter(|action| matches!(action, Action::Copy(_))).collect();
        assert_eq!(copies.len(), 3);
        assert!(!copies.contains(&Action::Copy("https://gitlab.com/group/app/-/merge_requests/9".into())));
        let without = View { copy: false, ..with };
        assert!(!clicks(&drawn(&without)).iter().any(|action| matches!(action, Action::Copy(_))));
    }

    #[test]
    fn error_rows_lead_to_a_sign_in() {
        // GLB AC25: "Sign in" with the account; AC35: "token expired" with the
        // account; AC32: no account left, "Sign in" starts "Add account".
        let errors = [
            ErrorRow::SignIn(Some("me@gitlab.com".into())),
            ErrorRow::Token("me@git.example.com".into()),
            ErrorRow::SignIn(None),
        ];
        let view = View { errors: &errors, board: &[], several: true, copy: false, copied: None, now: 0 };
        assert_eq!(
            clicks(&drawn(&view)),
            [Action::SignIn(Some("me@gitlab.com".into())), Action::Token("me@git.example.com".into()), Action::SignIn(None)]
        );
    }
}
