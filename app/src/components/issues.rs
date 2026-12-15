//! The issues display (spec ISS), shared by every source component: the
//! issues of the user in three columns, the counter of the action columns,
//! the notifications of the issues entering them and the board of the
//! source's tab. A source builds `Issue` values from its own answers;
//! everything here is a pure function of them (design D1), except the drawing
//! of the indicator (D3).

use std::collections::HashMap;

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{D2D1_ELLIPSE, ID2D1RenderTarget};
use windows_numerics::Vector2;

use super::OptionDescriptor;
use super::kanban_board::{self, Content, Lane, Part, ago};
use super::list::{Brushes, GLYPH_WIDTH, Text};

/// The options a source lists after its own "Notify" (design D4).
pub const MY_ISSUES: OptionDescriptor = OptionDescriptor { id: "issues_mine", name: "My issues", default: true };
pub const COMMENTED: OptionDescriptor = OptionDescriptor { id: "issues_commented", name: "Issues I commented on", default: true };
pub const MENTIONED: OptionDescriptor = OptionDescriptor { id: "issues_mentioned", name: "Issues I am mentioned in", default: true };

/// The sets of spec "Which issues": the ones an issue was found in, or the
/// ones checked in the settings panel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sets {
    pub mine: bool,
    pub commented: bool,
    pub mentioned: bool,
}

impl Sets {
    pub fn any(self) -> bool {
        self.mine || self.commented || self.mentioned
    }

    fn meets(self, checked: Self) -> bool {
        (self.mine && checked.mine) || (self.commented && checked.commented) || (self.mentioned && checked.mentioned)
    }
}

/// An open issue, as a source gives it. Times are ISO 8601 UTC, ordered as text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Issue {
    pub id: String,
    pub project_path: String,
    pub project_name: String,
    /// E.g. `#123`.
    pub reference: String,
    pub title: String,
    pub url: String,
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
    /// Assigned to the account's user.
    pub assigned: bool,
    pub sets: Sets,
    /// Its comments: author and time.
    pub comments: Vec<(String, String)>,
    /// The mentions of the account's user: who and when.
    pub mentions: Vec<(String, String)>,
}

/// The columns of spec "Columns", in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    ReplyExpected,
    Assigned,
    Waiting,
}

impl Column {
    pub const ALL: [Self; 3] = [Self::ReplyExpected, Self::Assigned, Self::Waiting];

    pub fn name(self) -> &'static str {
        match self {
            Self::ReplyExpected => "Reply expected",
            Self::Assigned => "Assigned to you",
            Self::Waiting => "Waiting",
        }
    }

    /// The action columns, counted and notified.
    pub fn action(self) -> bool {
        self != Self::Waiting
    }
}

fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && a.eq_ignore_ascii_case(b)
}

/// The user's last action: their latest comment, else the issue's opening
/// when they opened it (spec "Which issues").
pub fn last_action<'a>(issue: &'a Issue, me: &str) -> Option<&'a str> {
    let comment = issue.comments.iter().filter(|(by, _)| same(by, me)).map(|(_, at)| at.as_str()).max();
    comment.or_else(|| same(&issue.author, me).then_some(issue.created_at.as_str()))
}

/// What makes a reply expected (spec "Columns").
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// The latest of the new comments and the mention.
    pub at: String,
    /// The authors of the new comments, in order, once each, and their count.
    pub authors: Vec<String>,
    pub comments: usize,
    /// Who mentioned the user, when no comment is new.
    pub mentioned_by: Option<String>,
}

/// The reply expected from the user, if any: comments of someone else after
/// the last action, or a mention by someone else after the user's latest
/// comment; with no last action, only a mention (ISS AC5).
pub fn reply(issue: &Issue, me: &str) -> Option<Reply> {
    let action = last_action(issue, me);
    let mut new: Vec<&(String, String)> = issue.comments.iter().filter(|(by, at)| !same(by, me) && action.is_some_and(|action| at.as_str() > action)).collect();
    new.sort_by(|a, b| a.1.cmp(&b.1));
    let commented = issue.comments.iter().filter(|(by, _)| same(by, me)).map(|(_, at)| at.as_str()).max();
    let mention = issue.mentions.iter().filter(|(by, at)| !same(by, me) && commented.is_none_or(|last| at.as_str() > last)).max_by(|a, b| a.1.cmp(&b.1));
    let latest = new.last().map(|(_, at)| at.as_str()).into_iter().chain(mention.map(|(_, at)| at.as_str())).max()?;
    let mut authors: Vec<String> = Vec::new();
    for (by, _) in &new {
        if !authors.contains(by) {
            authors.push(by.clone());
        }
    }
    Some(Reply {
        at: latest.to_string(),
        comments: new.len(),
        mentioned_by: if new.is_empty() { mention.map(|(by, _)| by.clone()) } else { None },
        authors,
    })
}

/// The issues of one account of a source.
pub struct Source<'a> {
    /// As the source lists it in the settings panel.
    pub account: &'a str,
    /// The account's user, as the service names it.
    pub me: &'a str,
    pub issues: &'a [Issue],
}

/// An issue in its column.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed<'a> {
    pub account: &'a str,
    pub issue: &'a Issue,
    pub column: Column,
    pub reply: Option<Reply>,
}

/// The issues of every account that are in a checked set, each in its column
/// (spec "Columns", "Settings").
pub fn place<'a>(sources: &[Source<'a>], checked: Sets) -> Vec<Placed<'a>> {
    sources
        .iter()
        .flat_map(|source| {
            source.issues.iter().filter(move |issue| issue.sets.meets(checked)).map(move |issue| {
                let reply = reply(issue, source.me);
                let column = match (&reply, issue.assigned) {
                    (Some(_), _) => Column::ReplyExpected,
                    (None, true) => Column::Assigned,
                    (None, false) => Column::Waiting,
                };
                Placed { account: source.account, issue, column, reply }
            })
        })
        .collect()
}

/// The issues of a column in their order within a project: the most recent
/// reply first in "Reply expected", else the oldest first (spec "Issues tab").
pub fn ordered<'a, 'b>(placed: &'b [Placed<'a>], column: Column) -> Vec<&'b Placed<'a>> {
    let mut list: Vec<&Placed> = placed.iter().filter(|placed| placed.column == column).collect();
    match column {
        Column::ReplyExpected => list.sort_by(|a, b| b.reply.as_ref().map(|r| &r.at).cmp(&a.reply.as_ref().map(|r| &r.at))),
        _ => list.sort_by(|a, b| a.issue.created_at.cmp(&b.issue.created_at)),
    }
    list
}

/// The issues in the action columns (spec "Collapsed island").
pub fn count(placed: &[Placed]) -> usize {
    placed.iter().filter(|placed| placed.column.action()).count()
}

/// The counter's text: none at 0, `99+` above 99.
pub fn counter(count: usize) -> Option<String> {
    match count {
        0 => None,
        1..=99 => Some(count.to_string()),
        _ => Some("99+".into()),
    }
}

/// `(account, issue id)`.
pub type Key = (String, String);

/// The action column of each issue in one, to compare at the next round.
pub fn columns(placed: &[Placed]) -> HashMap<Key, Column> {
    placed.iter().filter(|placed| placed.column.action()).map(|placed| ((placed.account.to_string(), placed.issue.id.clone()), placed.column)).collect()
}

/// The issues in an action column where they were not at the previous round,
/// the most recently updated first; none for the accounts in `quiet`, whose
/// first round has just ended (spec "Notifications").
pub fn entered<'a, 'b>(previous: &HashMap<Key, Column>, placed: &'b [Placed<'a>], quiet: &[String]) -> Vec<&'b Placed<'a>> {
    let mut entered: Vec<&Placed> = placed
        .iter()
        .filter(|placed| placed.column.action() && !quiet.iter().any(|account| account == placed.account))
        .filter(|placed| previous.get(&(placed.account.to_string(), placed.issue.id.clone())) != Some(&placed.column))
        .collect();
    entered.sort_by(|a, b| b.issue.updated_at.cmp(&a.issue.updated_at));
    entered
}

/// The text of a notification and the issue a click opens.
#[derive(Debug, PartialEq)]
pub struct Notice {
    pub title: String,
    pub note: String,
    pub text: String,
    pub url: String,
}

/// The most recent issue that entered an action column, "and N more" for the
/// others; nothing when the source's "Notify" is unchecked.
pub fn notice(notify: bool, entered: &[&Placed]) -> Option<Notice> {
    let latest = entered.first().filter(|_| notify)?;
    let issue = latest.issue;
    let mut text = format!("{} {}", issue.reference, issue.title);
    if entered.len() > 1 {
        text = format!("{text} · and {} more", entered.len() - 1);
    }
    Some(Notice { title: latest.column.name().into(), note: issue.project_name.clone(), text, url: issue.url.clone() })
}

/// Each issue of the tab, by `Key`: its column and its project and reference
/// (`acme/app #5`), to log what changed at the next round (spec LOG, design D8).
pub type Seen = HashMap<Key, (Column, String)>;

/// `acme/app #5`: no title (LOG AC10).
fn named(issue: &Issue) -> String {
    format!("{}/{} {}", issue.project_path, issue.project_name, issue.reference)
}

/// One line per issue that entered the tab, moved to another column or left
/// the tab since `previous`, then what the tab holds now (LOG AC17).
pub fn changes(source: &str, previous: &Seen, placed: &[Placed]) -> (Vec<String>, Seen) {
    let seen: Seen = placed.iter().map(|placed| ((placed.account.to_string(), placed.issue.id.clone()), (placed.column, named(placed.issue)))).collect();
    let mut lines = Vec::new();
    for placed in placed {
        let name = named(placed.issue);
        match previous.get(&(placed.account.to_string(), placed.issue.id.clone())) {
            None => lines.push(format!("{source}, {}: {name} enters {}", placed.account, placed.column.name())),
            Some((before, _)) if *before != placed.column => {
                lines.push(format!("{source}, {}: {name} moves from {} to {}", placed.account, before.name(), placed.column.name()));
            }
            Some(_) => {}
        }
    }
    let mut gone: Vec<(&Key, &String)> = previous.iter().filter(|(key, _)| !seen.contains_key(*key)).map(|(key, (_, name))| (key, name)).collect();
    gone.sort();
    lines.extend(gone.into_iter().map(|((account, _), name)| format!("{source}, {account}: {name} leaves the tab")));
    (lines, seen)
}

/// The line of a notification: its column, project and reference, and "and
/// N more"; no title (LOG AC10, AC17).
pub fn notice_line(source: &str, entered: &[&Placed]) -> Option<String> {
    let latest = entered.first()?;
    let mut line = format!("{source}, {}: notification {}, {}", latest.account, latest.column.name(), named(latest.issue));
    if entered.len() > 1 {
        line = format!("{line}, and {} more", entered.len() - 1);
    }
    Some(line)
}

/// What the source's tab shows.
pub struct View<'a> {
    /// The accounts that need a sign-in; `None`: no account at all.
    pub errors: &'a [Option<String>],
    pub placed: &'a [Placed<'a>],
    /// Several accounts: project headers end with the account.
    pub several: bool,
    /// Now, in seconds since 1970 (UTC).
    pub now: i64,
}

/// The board's content: one lane "Issues" of three columns (spec "Issues tab").
pub fn content(view: &View) -> Content {
    let errors =
        view.errors.iter().map(|account| kanban_board::ErrorRow { text: "Sign in to see your issues".into(), account: account.clone() }).collect();
    let columns = Column::ALL
        .iter()
        .map(|&column| kanban_board::Column {
            name: column.name().into(),
            empty: "No issue".into(),
            items: ordered(view.placed, column).iter().map(|placed| item(placed, view.now)).collect(),
        })
        .collect();
    Content { errors, lanes: vec![Lane { title: "Issues".into(), columns }], several: view.several, copied: None }
}

/// An issue's row: its reference and title, then the reply expected, its
/// author and how long it has been open.
fn item(placed: &Placed, now: i64) -> kanban_board::Item {
    let issue = placed.issue;
    let mut second = Vec::new();
    if let Some(reply) = &placed.reply {
        let text = match &reply.mentioned_by {
            Some(by) => format!("mentioned by {by} · "),
            None if reply.comments == 1 => format!("1 new comment from {} · ", reply.authors.join(", ")),
            None => format!("{} new comments from {} · ", reply.comments, reply.authors.join(", ")),
        };
        second.push(Part { text, strong: false });
    }
    second.push(Part { text: format!("{} · {}", issue.author, ago(&issue.created_at, now)), strong: false });
    kanban_board::Item {
        project_path: issue.project_path.clone(),
        project_name: issue.project_name.clone(),
        account: placed.account.to_string(),
        reference: issue.reference.clone(),
        title: issue.title.clone(),
        second,
        open: issue.url.clone(),
        copy: None,
    }
}

/// The source's indicator: its glyph with a ring at its bottom right, the
/// issue mark, then the counter (design D3).
#[allow(clippy::too_many_arguments)]
pub fn draw_indicator(text: &Text, target: &ID2D1RenderTarget, slot: &D2D_RECT_F, glyph: u16, label: Option<&str>, dim: bool, brushes: &Brushes, scale: f32) {
    text.draw_indicator(target, slot, glyph, label, dim, brushes);
    let s = scale;
    let ring = D2D1_ELLIPSE {
        point: Vector2 { X: slot.left + (GLYPH_WIDTH - 2.0) * s, Y: (slot.top + slot.bottom) / 2.0 + 5.0 * s },
        radiusX: 2.0 * s,
        radiusY: 2.0 * s,
    };
    unsafe {
        brushes.white.SetOpacity(if dim { 0.5 } else { 1.0 });
        target.DrawEllipse(&ring, &brushes.white, 1.2 * s, None);
        brushes.white.SetOpacity(1.0);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const ME: &str = "me";
    const ALL: Sets = Sets { mine: true, commented: true, mentioned: true };

    pub fn issue(id: &str, author: &str, created: &str) -> Issue {
        Issue {
            id: id.into(),
            project_path: "acme".into(),
            project_name: "app".into(),
            reference: format!("#{id}"),
            title: format!("Issue {id}"),
            url: format!("https://github.com/acme/app/issues/{id}"),
            author: author.into(),
            created_at: created.into(),
            updated_at: created.into(),
            sets: Sets { mine: same(author, ME), ..Sets::default() },
            ..Issue::default()
        }
    }

    fn comment(by: &str, at: &str) -> (String, String) {
        (by.into(), at.into())
    }

    fn column_of(issue: &Issue) -> Column {
        place(&[Source { account: ME, me: ME, issues: std::slice::from_ref(issue) }], ALL)[0].column
    }

    #[test]
    fn a_comment_on_my_issue_expects_a_reply_until_i_comment() {
        // ISS AC3: someone else comments on an issue I opened: "Reply expected"...
        let mut mine = issue("1", ME, "2026-12-01T10:00:00Z");
        assert_eq!(column_of(&mine), Column::Waiting);
        mine.comments.push(comment("bob", "2026-12-02T10:00:00Z"));
        assert_eq!(column_of(&mine), Column::ReplyExpected);
        // ... I comment: it leaves that column.
        mine.comments.push(comment(ME, "2026-12-03T10:00:00Z"));
        assert_eq!(column_of(&mine), Column::Waiting);
    }

    #[test]
    fn a_mention_expects_a_reply_until_i_comment() {
        // ISS AC4: mentioned in someone else's issue, not commented since.
        let mut other = issue("2", "bob", "2026-12-01T10:00:00Z");
        other.sets = Sets { mentioned: true, ..Sets::default() };
        other.mentions.push(comment("bob", "2026-12-01T10:00:00Z"));
        assert_eq!(column_of(&other), Column::ReplyExpected);
        assert_eq!(reply(&other, ME).unwrap().mentioned_by.as_deref(), Some("bob"));
        other.comments.push(comment(ME, "2026-12-02T10:00:00Z"));
        assert_eq!(column_of(&other), Column::Waiting);
    }

    #[test]
    fn assigned_or_waiting() {
        // ISS AC5: assigned to me, no reply expected: "Assigned to you"; mine,
        // not assigned, no reply expected: "Waiting".
        let mut assigned = issue("3", "bob", "2026-12-01T10:00:00Z");
        assigned.assigned = true;
        assigned.sets.mine = true;
        assert_eq!(column_of(&assigned), Column::Assigned);
        // ... and it stays there when someone else comments while I have not acted on it.
        assigned.comments.push(comment("bob", "2026-12-02T10:00:00Z"));
        assert_eq!(column_of(&assigned), Column::Assigned);
        assert_eq!(column_of(&issue("4", ME, "2026-12-01T10:00:00Z")), Column::Waiting);
        // A reply expected comes first.
        assigned.mentions.push(comment("bob", "2026-12-02T10:00:00Z"));
        assert_eq!(column_of(&assigned), Column::ReplyExpected);
    }

    #[test]
    fn an_issue_in_several_sets_is_shown_once() {
        // ISS AC6: mine and commented on, one issue, counted once.
        let mut both = issue("5", ME, "2026-12-01T10:00:00Z");
        both.sets.commented = true;
        both.comments.push(comment("bob", "2026-12-02T10:00:00Z"));
        let issues = [both];
        let placed = place(&[Source { account: ME, me: ME, issues: &issues }], ALL);
        assert_eq!((placed.len(), count(&placed)), (1, 1));
    }

    #[test]
    fn order_within_a_project() {
        // ISS AC9: the most recent reply first in "Reply expected"; the oldest
        // first elsewhere.
        let mut older = issue("6", ME, "2026-12-01T10:00:00Z");
        older.comments.push(comment("bob", "2026-12-05T10:00:00Z"));
        let mut newer = issue("7", ME, "2026-12-02T10:00:00Z");
        newer.comments.push(comment("bob", "2026-12-04T10:00:00Z"));
        let issues = [newer, older, issue("8", ME, "2026-12-03T10:00:00Z"), issue("9", ME, "2026-11-03T10:00:00Z")];
        let placed = place(&[Source { account: ME, me: ME, issues: &issues }], ALL);
        let ids = |column| ordered(&placed, column).iter().map(|placed| placed.issue.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids(Column::ReplyExpected), ["6", "7"]);
        assert_eq!(ids(Column::Waiting), ["9", "8"]);
    }

    #[test]
    fn second_line_and_address() {
        // ISS AC10: author, age, new comments and who wrote them; a click opens the issue.
        let mut mine = issue("10", ME, "2026-12-01T10:00:00Z");
        mine.comments = vec![comment("bob", "2026-12-02T10:00:00Z"), comment("ann", "2026-12-02T11:00:00Z"), comment("bob", "2026-12-02T12:00:00Z")];
        let issues = [mine];
        let placed = place(&[Source { account: ME, me: ME, issues: &issues }], ALL);
        let now = 1_796_212_800; // 2026-12-02T12:00:00Z
        let row = item(&placed[0], now);
        let text: String = row.second.iter().map(|part| part.text.as_str()).collect();
        assert_eq!(text, "3 new comments from bob, ann · me · 1d");
        assert_eq!(row.open, "https://github.com/acme/app/issues/10");
        assert_eq!((row.reference.as_str(), row.copy), ("#10", None));
    }

    #[test]
    fn one_lane_of_three_columns() {
        // ISS AC2, AC11: the lane "Issues", its columns, "No issue" when empty.
        let content = content(&View { errors: &[], placed: &[], several: false, now: 0 });
        assert_eq!(content.lanes.len(), 1);
        assert_eq!(content.lanes[0].title, "Issues");
        let names: Vec<&str> = content.lanes[0].columns.iter().map(|column| column.name.as_str()).collect();
        assert_eq!(names, ["Reply expected", "Assigned to you", "Waiting"]);
        assert!(content.lanes[0].columns.iter().all(|column| column.empty == "No issue" && column.items.is_empty()));
    }

    #[test]
    fn counter_of_the_action_columns() {
        // ISS AC12, AC13: "Reply expected" and "Assigned to you" counted; `99+`.
        let mut issues: Vec<Issue> = (0..2)
            .map(|i| {
                let mut issue = issue(&i.to_string(), ME, "2026-12-01T10:00:00Z");
                issue.comments.push(comment("bob", "2026-12-02T10:00:00Z"));
                issue
            })
            .collect();
        let mut assigned = issue("a", "bob", "2026-12-01T10:00:00Z");
        assigned.assigned = true;
        assigned.sets.mine = true;
        issues.push(assigned);
        issues.push(issue("w", ME, "2026-12-01T10:00:00Z"));
        let placed = place(&[Source { account: ME, me: ME, issues: &issues }], ALL);
        assert_eq!(count(&placed), 3);
        assert_eq!(counter(3).as_deref(), Some("3"));
        assert_eq!(counter(0), None);
        assert_eq!(counter(120).as_deref(), Some("99+"));
    }

    #[test]
    fn notification_of_issues_entering_an_action_column() {
        let mut first = issue("11", ME, "2026-12-01T10:00:00Z");
        first.comments.push(comment("bob", "2026-12-02T10:00:00Z"));
        first.updated_at = "2026-12-02T10:00:00Z".into();
        let mut second = issue("12", ME, "2026-12-01T10:00:00Z");
        second.comments.push(comment("bob", "2026-12-02T11:00:00Z"));
        second.updated_at = "2026-12-02T11:00:00Z".into();
        let issues = [first, second];
        let placed = place(&[Source { account: ME, me: ME, issues: &issues }], ALL);
        // ISS AC14, AC15: the column, the project, the reference and title; the
        // most recent, and "and 1 more".
        let entered = entered(&HashMap::new(), &placed, &[]);
        let notice = notice(true, &entered).unwrap();
        assert_eq!((notice.title.as_str(), notice.note.as_str()), ("Reply expected", "app"));
        assert_eq!(notice.text, "#12 Issue 12 · and 1 more");
        assert_eq!(notice.url, "https://github.com/acme/app/issues/12");
        // Already there at the previous round: nothing.
        assert!(super::entered(&columns(&placed), &placed, &[]).is_empty());
        // ISS AC16: the first round of an account notifies nothing.
        assert!(super::entered(&HashMap::new(), &placed, &[ME.to_string()]).is_empty());
        // ISS AC17: "Notify" unchecked.
        assert_eq!(super::notice(false, &entered), None);
        // LOG AC10, AC17: the notification's line, without the title.
        assert_eq!(notice_line("GitHub issues", &entered).as_deref(), Some("GitHub issues, me: notification Reply expected, acme/app #12, and 1 more"));
    }

    #[test]
    fn changes_are_one_line_each() {
        // LOG AC17, AC10: an issue enters, moves, then leaves the tab; no title.
        let mut mine = issue("5", ME, "2026-12-01T10:00:00Z");
        let lines = |previous: &Seen, issues: &[Issue]| changes("GitHub issues", previous, &place(&[Source { account: ME, me: ME, issues }], ALL));
        let (entered, seen) = lines(&Seen::new(), std::slice::from_ref(&mine));
        assert_eq!(entered, ["GitHub issues, me: acme/app #5 enters Waiting"]);
        assert!(lines(&seen, std::slice::from_ref(&mine)).0.is_empty());
        mine.comments.push(comment("bob", "2026-12-02T10:00:00Z"));
        let (moved, seen) = lines(&seen, std::slice::from_ref(&mine));
        assert_eq!(moved, ["GitHub issues, me: acme/app #5 moves from Waiting to Reply expected"]);
        let (left, seen) = lines(&seen, &[]);
        assert_eq!(left, ["GitHub issues, me: acme/app #5 leaves the tab"]);
        assert!(seen.is_empty());
    }

    #[test]
    fn unchecked_sets_leave_at_once() {
        // ISS AC18: "Issues I commented on" unchecked: an issue only commented
        // on leaves; one I opened and commented on stays.
        let mut commented = issue("13", "bob", "2026-12-01T10:00:00Z");
        commented.sets = Sets { commented: true, ..Sets::default() };
        let mut mine = issue("14", ME, "2026-12-01T10:00:00Z");
        mine.sets.commented = true;
        let issues = [commented, mine];
        let checked = Sets { commented: false, ..ALL };
        let placed = place(&[Source { account: ME, me: ME, issues: &issues }], checked);
        let ids: Vec<&str> = placed.iter().map(|placed| placed.issue.id.as_str()).collect();
        assert_eq!(ids, ["14"]);
        // ISS AC19: no set checked.
        assert!(!Sets::default().any());
        assert!(place(&[Source { account: ME, me: ME, issues: &issues }], Sets::default()).is_empty());
    }

    #[test]
    fn two_accounts_and_their_errors() {
        // ISS AC20: the issues of both accounts, counted together.
        let mut one = issue("15", ME, "2026-12-01T10:00:00Z");
        one.comments.push(comment("bob", "2026-12-02T10:00:00Z"));
        let mut other = issue("16", "work", "2026-12-01T10:00:00Z");
        other.sets.mine = true;
        other.comments.push(comment("bob", "2026-12-02T10:00:00Z"));
        let (first, second) = ([one], [other]);
        let sources = [Source { account: ME, me: ME, issues: &first }, Source { account: "work", me: "work", issues: &second }];
        let placed = place(&sources, ALL);
        assert_eq!(count(&placed), 2);
        // ISS AC21: the row of the account that needs a sign-in.
        let errors = [Some("work".to_string())];
        let content = content(&View { errors: &errors, placed: &placed, several: true, now: 0 });
        assert_eq!(content.errors, [kanban_board::ErrorRow { text: "Sign in to see your issues".into(), account: Some("work".into()) }]);
        assert!(content.several);
    }
}
