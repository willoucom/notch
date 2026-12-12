//! The GitLab tab's content for the kanban board (spec GLB "GitLab tab", spec
//! KBN): two lanes of three columns, merge request rows, error rows.

use super::columns::{Column, Placed, ordered};
use crate::components::kanban_board::{self, Content, Item, Lane, Part};
use crate::gitlab::graphql::Light;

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
    /// The review command, when set: others' merge requests have a Copy button.
    pub review_command: Option<&'a str>,
    /// The copy text whose button shows "Copied".
    pub copied: Option<&'a str>,
    /// Now, in seconds since 1970 (UTC).
    pub now: i64,
}

/// The board's content for `view`.
pub fn content(view: &View) -> Content {
    let errors = view
        .errors
        .iter()
        .map(|error| match error {
            ErrorRow::SignIn(account) => kanban_board::ErrorRow { text: "Sign in to see your merge requests".into(), account: account.clone() },
            ErrorRow::Token(account) => kanban_board::ErrorRow { text: "Your GitLab token has expired".into(), account: Some(account.clone()) },
        })
        .collect();
    let lane = |title: &str, columns: [Column; 3]| Lane {
        title: title.into(),
        columns: columns
            .iter()
            .map(|&column| kanban_board::Column {
                name: column.name().into(),
                empty: "No merge request".into(),
                items: ordered(view.board, column).iter().map(|placed| item(view, placed)).collect(),
            })
            .collect(),
    };
    Content {
        errors,
        lanes: vec![lane("My merge requests", Column::MINE), lane("Others' merge requests", Column::OTHERS)],
        several: view.several,
        copied: view.copied.map(str::to_string),
    }
}

/// A merge request's row (spec "GitLab tab").
fn item(view: &View, placed: &Placed) -> Item {
    let request = placed.request;
    let light = &request.light;
    let mine = Column::MINE.contains(&placed.column);
    let age = ago(&light.created_at, view.now);
    let mut second = Vec::new();
    let mut part = |text: String, strong: bool| second.push(Part { text, strong });
    if mine {
        if light.draft {
            part("draft · ".into(), true);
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
            part(format!("{} new {noun} from {} · ", feedback.len(), authors.join(", ")), false);
        }
        for (text, strong) in reviewers(light) {
            part(text, strong);
        }
        part(age, false);
    } else {
        part(format!("{} · {age}", light.author.name), false);
        if placed.column == Column::Updated
            && let Some(push) = &request.summary.last_push
        {
            part(format!(" · pushed {} ago", ago(push, view.now)), false);
        }
    }
    let copy = match view.review_command {
        Some(command) if !mine => Some(format!("{command} {}", light.web_url)),
        _ => None,
    };
    Item {
        project_path: light.project_path.clone(),
        project_name: light.project_name.clone(),
        account: placed.account.to_string(),
        reference: format!("!{}", light.iid),
        title: light.title.clone(),
        second,
        open: light.web_url.clone(),
        copy,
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

/// Initials of a name: `Ada Lovelace` → `AL`.
fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|word| word.chars().next()).flat_map(char::to_uppercase).collect()
}

/// The reviewers of my merge request by name, those who approve it
/// highlighted, then the approvers who are not reviewers by their initials
/// (spec AC18), followed by a separator when there is any; `true`: highlighted.
fn reviewers(light: &Light) -> Vec<(String, bool)> {
    let mut parts = Vec::new();
    let approves = |username: &str| light.approvers.iter().any(|person| person.username == username);
    for (index, reviewer) in light.reviewers.iter().enumerate() {
        let separator = if index == 0 { "" } else { ", " };
        parts.push((separator.into(), false));
        parts.push((reviewer.name.clone(), approves(&reviewer.username)));
    }
    let others: Vec<String> = light
        .approvers
        .iter()
        .filter(|person| !light.reviewers.iter().any(|reviewer| reviewer.username == person.username))
        .map(|person| initials(&person.name))
        .collect();
    if !others.is_empty() {
        parts.push((format!(" + {}", others.join(" ")), true));
    }
    if !light.reviewers.is_empty() || !others.is_empty() {
        parts.push((" · ".into(), false));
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
        let strong = |name: &str| parts.iter().find(|(text, _)| text == name).map(|(_, strong)| *strong);
        assert_eq!(strong("Ada Lovelace"), Some(false));
        assert_eq!(strong("Alan Turing"), Some(true));
        assert_eq!(strong(" + GH"), Some(true));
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
                    iid: i.to_string(),
                    created_at: format!("c{i:03}"),
                    project_path: "group/app".into(),
                    project_name: "app".into(),
                    web_url: format!("https://gitlab.com/group/app/-/merge_requests/{i}"),
                    author: crate::gitlab::facts::tests::person("bob"),
                    ..Light::default()
                },
                summary: Default::default(),
            })
            .collect()
    }

    /// Merge requests of bob's to review, and one of mine.
    fn mixed() -> Vec<MergeRequest> {
        let mut list = requests(3);
        let mut mine = requests(10).remove(9);
        mine.light.author = crate::gitlab::facts::tests::person("me");
        list.push(mine);
        list
    }

    fn view<'a>(errors: &'a [ErrorRow], board: &'a [Placed<'a>], review_command: Option<&'a str>) -> View<'a> {
        View { errors, board, several: false, review_command, copied: None, now: 0 }
    }

    #[test]
    fn two_lanes_of_three_columns() {
        // GLB AC14: the two lanes, their columns in the order of spec "Columns".
        let content = content(&view(&[], &[], None));
        let titles: Vec<&str> = content.lanes.iter().map(|lane| lane.title.as_str()).collect();
        assert_eq!(titles, ["My merge requests", "Others' merge requests"]);
        let names: Vec<Vec<&str>> = content.lanes.iter().map(|lane| lane.columns.iter().map(|c| c.name.as_str()).collect()).collect();
        assert_eq!(names, [["Feedback to address", "Approved, ready to merge", "Waiting"], ["Updated since your feedback", "To review", "Waiting for author"]]);
        assert!(content.lanes.iter().flat_map(|lane| &lane.columns).all(|column| column.empty == "No merge request"));
    }

    #[test]
    fn a_merge_request_opens_on_gitlab() {
        // GLB AC16: each merge request opens its address.
        let requests = mixed();
        let placed = super::super::columns::place("me@gitlab.com", "me", &requests);
        let content = content(&view(&[], &placed, None));
        let mut opened: Vec<&str> =
            content.lanes.iter().flat_map(|lane| &lane.columns).flat_map(|c| &c.items).map(|item| item.open.as_str()).collect();
        opened.sort();
        let mut links: Vec<&str> = requests.iter().map(|request| request.light.web_url.as_str()).collect();
        links.sort();
        assert_eq!(opened, links);
    }

    #[test]
    fn copy_follows_the_review_command() {
        // GLB AC17: with a review command, others' merge requests copy
        // `<review command> <address>`; none of mine; none without a command.
        let requests = mixed();
        let placed = super::super::columns::place("me@gitlab.com", "me", &requests);
        let copies = |command| -> Vec<Option<String>> {
            let content = content(&view(&[], &placed, command));
            content.lanes.iter().flat_map(|lane| &lane.columns).flat_map(|c| &c.items).map(|item| item.copy.clone()).collect()
        };
        let with = copies(Some("/review"));
        assert_eq!(with.iter().flatten().count(), 3);
        assert!(with.contains(&Some("/review https://gitlab.com/group/app/-/merge_requests/0".into())));
        assert!(!with.contains(&Some("/review https://gitlab.com/group/app/-/merge_requests/9".into())));
        assert!(copies(None).iter().all(Option::is_none));
    }

    #[test]
    fn error_rows_name_the_account() {
        // GLB AC25: "Sign in" with the account; AC35: "token expired" with the
        // account; AC32: no account left, "Sign in" alone.
        let errors = [ErrorRow::SignIn(Some("me@gitlab.com".into())), ErrorRow::Token("me@git.example.com".into()), ErrorRow::SignIn(None)];
        let rows = content(&view(&errors, &[], None)).errors;
        let rows: Vec<(&str, Option<&str>)> = rows.iter().map(|row| (row.text.as_str(), row.account.as_deref())).collect();
        assert_eq!(
            rows,
            [
                ("Sign in to see your merge requests", Some("me@gitlab.com")),
                ("Your GitLab token has expired", Some("me@git.example.com")),
                ("Sign in to see your merge requests", None),
            ]
        );
    }
}
