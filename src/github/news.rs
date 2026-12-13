//! The rules of "new" (spec "New items", design D4 and D5): pure functions of
//! the facts of an item, its timeline and the account's baseline.
//!
//! - The user's **action**: the latest event the user made (comment, review,
//!   commit, force push, assignment, review request), or the item's creation
//!   when the user opened it.
//! - The **trigger** of an item of "Mine" or "Review requested": the latest
//!   event of someone else that makes it new (a comment, a review, a review
//!   requested from the user or a team, an assignment to the user) after the
//!   later of the action and the baseline.
//! - An issue of a watched repository is new when it was opened by someone
//!   else after the later of the baseline and the time the repository was
//!   added, the user has not acted on it and has not opened it from Notch.

use std::collections::HashMap;

use super::graphql::{Event, EventKind, Light, Roles};

/// What made an item new, as the GitHub tab and the notification tell it.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Opened,
    Comments(u32),
    ReviewRequested,
    Reviewed,
    Assigned,
}

impl What {
    pub fn text(&self) -> String {
        match self {
            Self::Opened => "opened".into(),
            Self::Comments(1) => "1 comment".into(),
            Self::Comments(count) => format!("{count} comments"),
            Self::ReviewRequested => "review requested".into(),
            Self::Reviewed => "reviewed".into(),
            Self::Assigned => "assigned".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trigger {
    /// ISO 8601 UTC.
    pub at: String,
    pub what: What,
    /// The latest new comment's URL, else the review's, else the item's.
    pub link: String,
}

/// What the timeline tells, read again only when the item changed (design D3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// For "Mine" and "Review requested" only.
    pub trigger: Option<Trigger>,
    /// The time of the user's latest action, if any.
    pub action: Option<String>,
}

/// An item and what is known of it (design D5); the timeline is not kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub light: Light,
    pub roles: Roles,
    pub summary: Summary,
}

fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && a.eq_ignore_ascii_case(b)
}

/// Whether the user made the event.
fn by_user(event: &Event, me: &str) -> bool {
    event.by.iter().any(|login| same(login, me))
}

/// The summary of an item from its last events; `baseline`: ISO time the
/// account was added (spec AC12).
pub fn summarize(light: &Light, roles: Roles, events: &[Event], me: &str, baseline: &str) -> Summary {
    let mut action = same(&light.author, me).then(|| light.created_at.clone());
    for event in events.iter().filter(|event| by_user(event, me)) {
        if action.as_ref().is_none_or(|at| event.at > *at) {
            action = Some(event.at.clone());
        }
    }
    let floor = match &action {
        Some(at) if at.as_str() > baseline => at.clone(),
        _ => baseline.to_string(),
    };
    let mine = roles.author || roles.assignee || roles.review_requested;
    let triggers = events.iter().filter(|event| mine && event.at > floor && !by_user(event, me)).filter(|event| match event.kind {
        EventKind::Comment | EventKind::Review => true,
        EventKind::ReviewRequested => match &event.target {
            Some(login) => same(login, me),
            // A team's: GitHub's search says whether it is one of the user's.
            None => roles.review_requested,
        },
        EventKind::Assigned => event.target.as_deref().is_some_and(|login| same(login, me)),
        EventKind::Commit | EventKind::ForcePush => false,
    });
    let mut latest: Option<&Event> = None;
    let mut comments = 0;
    let mut latest_comment: Option<&Event> = None;
    for event in triggers {
        if event.kind == EventKind::Comment {
            comments += 1;
            if latest_comment.is_none_or(|c| event.at >= c.at) {
                latest_comment = Some(event);
            }
        }
        if latest.is_none_or(|l| event.at >= l.at) {
            latest = Some(event);
        }
    }
    let trigger = latest.map(|event| {
        let what = match event.kind {
            EventKind::Comment => What::Comments(comments),
            EventKind::Review => What::Reviewed,
            EventKind::ReviewRequested => What::ReviewRequested,
            _ => What::Assigned,
        };
        let link = latest_comment.map(|c| c.url.as_str()).filter(|url| !url.is_empty()).or_else(|| {
            (event.kind == EventKind::Review && !event.url.is_empty()).then_some(event.url.as_str())
        });
        Trigger { at: event.at.clone(), what, link: link.unwrap_or(&light.url).to_string() }
    });
    Summary { trigger, action }
}

/// What makes the item new now, if it is (design D4). `repo_added`: ISO time
/// its repository was watched, when it is; `opened`: opened from Notch
/// (spec AC29).
pub fn trigger(item: &Item, me: &str, baseline: &str, repo_added: Option<&str>, opened: bool) -> Option<Trigger> {
    if (item.roles.author || item.roles.assignee || item.roles.review_requested)
        && let Some(trigger) = &item.summary.trigger
    {
        return Some(trigger.clone());
    }
    let added = repo_added.filter(|_| item.roles.watched)?;
    let floor = if added > baseline { added } else { baseline };
    let light = &item.light;
    (light.created_at.as_str() > floor && !same(&light.author, me) && item.summary.action.is_none() && !opened)
        .then(|| Trigger { at: light.created_at.clone(), what: What::Opened, link: light.url.clone() })
}

/// An item of one account, and what makes it new.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown<'a> {
    pub account: &'a str,
    pub item: &'a Item,
    pub new: Option<Trigger>,
}

/// The counter's text: none at 0, `99+` above 99 (spec AC13, AC14).
pub fn counter(count: usize) -> Option<String> {
    match count {
        0 => None,
        1..=99 => Some(count.to_string()),
        _ => Some("99+".into()),
    }
}

pub fn count(shown: &[Shown]) -> usize {
    shown.iter().filter(|shown| shown.new.is_some()).count()
}

/// `(account, node id)`.
pub type Key = (String, String);

/// The new items and their trigger times, to compare at the next round.
pub fn news(shown: &[Shown]) -> HashMap<Key, String> {
    shown
        .iter()
        .filter_map(|shown| Some(((shown.account.to_string(), shown.item.light.id.clone()), shown.new.as_ref()?.at.clone())))
        .collect()
}

/// The items that became new, or new again, since the previous round, the
/// most recent first (spec AC17, AC18); none for the accounts in `quiet`,
/// whose first round has just ended (AC19).
pub fn entered<'a, 'b>(previous: &HashMap<Key, String>, shown: &'b [Shown<'a>], quiet: &[String]) -> Vec<&'b Shown<'a>> {
    let mut entered: Vec<&Shown> = shown
        .iter()
        .filter(|shown| !quiet.iter().any(|account| account == shown.account))
        .filter(|shown| {
            let Some(trigger) = &shown.new else { return false };
            previous.get(&(shown.account.to_string(), shown.item.light.id.clone())).is_none_or(|before| trigger.at > *before)
        })
        .collect();
    entered.sort_by(|a, b| b.new.as_ref().map(|t| &t.at).cmp(&a.new.as_ref().map(|t| &t.at)));
    entered
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::github::graphql::Kind;

    pub const ME: &str = "me";
    pub const BASELINE: &str = "2026-12-01T00:00:00Z";

    pub fn light(id: &str, kind: Kind, author: &str, created: &str) -> Light {
        Light {
            id: id.into(),
            kind,
            repo: "acme/app".into(),
            number: 7,
            title: "Fix the login".into(),
            url: format!("https://github.com/acme/app/pull/{id}"),
            author: author.into(),
            created_at: created.into(),
            updated_at: created.into(),
            assignees: Vec::new(),
        }
    }

    pub fn event(kind: EventKind, at: &str, by: &str) -> Event {
        Event { kind, at: at.into(), by: vec![by.into()], url: String::new(), target: None, body: String::new() }
    }

    fn comment(at: &str, by: &str) -> Event {
        Event { url: format!("https://github.com/acme/app/pull/1#issuecomment-{at}"), ..event(EventKind::Comment, at, by) }
    }

    fn targeted(kind: EventKind, at: &str, by: &str, target: Option<&str>) -> Event {
        Event { target: target.map(str::to_string), ..event(kind, at, by) }
    }

    fn roles(author: bool, assignee: bool, review: bool, watched: bool) -> Roles {
        Roles { author, assignee, review_requested: review, watched }
    }

    fn item(light: Light, roles: Roles, events: &[Event]) -> Item {
        let summary = summarize(&light, roles, events, ME, BASELINE);
        Item { light, roles, summary }
    }

    fn new(item: &Item, repo_added: Option<&str>, opened: bool) -> Option<What> {
        trigger(item, ME, BASELINE, repo_added, opened).map(|trigger| trigger.what)
    }

    #[test]
    fn watched_issue_opened_by_someone_else() {
        // GHB AC5: a new issue of a watched repository is new...
        let issue = light("I1", Kind::Issue, "bob", "2026-12-05T10:00:00Z");
        let watched = item(issue.clone(), roles(false, false, false, true), &[]);
        assert_eq!(new(&watched, Some("2026-11-01T00:00:00Z"), false), Some(What::Opened));
        // ... and a comment on it, neither mine nor a review request, changes nothing.
        let commented = item(issue.clone(), roles(false, false, false, true), &[comment("2026-12-06T10:00:00Z", "carol")]);
        assert_eq!(new(&commented, Some("2026-11-01T00:00:00Z"), false), Some(What::Opened));
        // Opened before the repository was watched, or by me: not new.
        assert_eq!(new(&watched, Some("2026-12-06T00:00:00Z"), false), None);
        let mine = item(light("I2", Kind::Issue, ME, "2026-12-05T10:00:00Z"), roles(false, false, false, true), &[]);
        assert_eq!(new(&mine, Some("2026-11-01T00:00:00Z"), false), None);
    }

    #[test]
    fn watched_issue_ends_with_an_action_or_opened_from_notch() {
        // GHB AC29: opened from Notch, no longer new (kept across restarts by the component).
        let issue = light("I1", Kind::Issue, "bob", "2026-12-05T10:00:00Z");
        let watched = item(issue.clone(), roles(false, false, false, true), &[]);
        assert_eq!(new(&watched, Some(BASELINE), true), None);
        // Spec "New items": or the user acts on it.
        let acted = item(issue, roles(false, false, false, true), &[comment("2026-12-06T10:00:00Z", ME)]);
        assert_eq!(new(&acted, Some(BASELINE), false), None);
    }

    #[test]
    fn comment_on_mine_until_i_comment() {
        // GHB AC6: someone else comments on an issue I opened: new...
        let issue = light("I1", Kind::Issue, ME, "2026-12-02T10:00:00Z");
        let mut events = vec![comment("2026-12-03T10:00:00Z", "bob")];
        let commented = item(issue.clone(), roles(true, false, false, false), &events);
        assert_eq!(new(&commented, None, false), Some(What::Comments(1)));
        assert_eq!(
            commented.summary.trigger.as_ref().unwrap().link,
            "https://github.com/acme/app/pull/1#issuecomment-2026-12-03T10:00:00Z"
        );
        // ... I comment: no longer new.
        events.push(comment("2026-12-03T11:00:00Z", ME));
        assert_eq!(new(&item(issue.clone(), roles(true, false, false, false), &events), None, false), None);
        // Assigned to me by someone else: new, "assigned".
        let other = light("I2", Kind::Issue, "bob", "2026-11-20T10:00:00Z");
        let assigned = [targeted(EventKind::Assigned, "2026-12-04T10:00:00Z", "bob", Some(ME))];
        assert_eq!(new(&item(other.clone(), roles(false, true, false, false), &assigned), None, false), Some(What::Assigned));
        // Assigned to myself: an action, not new.
        let myself = [targeted(EventKind::Assigned, "2026-12-04T10:00:00Z", ME, Some(ME))];
        assert_eq!(new(&item(other, roles(false, true, false, false), &myself), None, false), None);
    }

    #[test]
    fn review_requested_directly_or_through_a_team() {
        // GHB AC7.
        let pull = light("P1", Kind::PullRequest, "bob", "2026-12-02T10:00:00Z");
        let direct = [targeted(EventKind::ReviewRequested, "2026-12-02T10:01:00Z", "bob", Some(ME))];
        assert_eq!(new(&item(pull.clone(), roles(false, false, true, false), &direct), None, false), Some(What::ReviewRequested));
        let team = [targeted(EventKind::ReviewRequested, "2026-12-02T10:01:00Z", "bob", None)];
        assert_eq!(new(&item(pull.clone(), roles(false, false, true, false), &team), None, false), Some(What::ReviewRequested));
        // A review requested from someone else is not about me.
        let other = [targeted(EventKind::ReviewRequested, "2026-12-02T10:01:00Z", "bob", Some("carol"))];
        assert_eq!(new(&item(pull, roles(false, false, true, false), &other), None, false), None);
    }

    #[test]
    fn review_or_comment_on_my_pull_request() {
        // GHB AC8.
        let pull = light("P1", Kind::PullRequest, ME, "2026-12-02T10:00:00Z");
        let mut review = event(EventKind::Review, "2026-12-03T10:00:00Z", "bob");
        review.url = "https://github.com/acme/app/pull/P1#pullrequestreview-9".into();
        let reviewed = item(pull.clone(), roles(true, false, false, false), &[review]);
        assert_eq!(new(&reviewed, None, false), Some(What::Reviewed));
        assert_eq!(reviewed.summary.trigger.unwrap().link, "https://github.com/acme/app/pull/P1#pullrequestreview-9");
        let commented = item(pull, roles(true, false, false, false), &[comment("2026-12-03T10:00:00Z", "bob")]);
        assert_eq!(new(&commented, None, false), Some(What::Comments(1)));
    }

    #[test]
    fn only_an_action_ends_new() {
        // GHB AC9: reading changes nothing (no fact for it); a review does.
        let pull = light("P1", Kind::PullRequest, "bob", "2026-12-02T10:00:00Z");
        let mut events = vec![targeted(EventKind::ReviewRequested, "2026-12-02T10:01:00Z", "bob", Some(ME))];
        let requested = item(pull.clone(), roles(false, false, true, false), &events);
        assert_eq!(new(&requested, None, false), Some(What::ReviewRequested));
        events.push(event(EventKind::Review, "2026-12-03T10:00:00Z", ME));
        assert_eq!(new(&item(pull.clone(), roles(false, false, true, false), &events), None, false), None);
        // A commit pushed by me, as author or committer, is an action too.
        let mut commit = event(EventKind::Commit, "2026-12-03T10:00:00Z", "");
        commit.by = vec!["".into(), ME.into()];
        let pushed = [events[0].clone(), commit];
        assert_eq!(new(&item(pull.clone(), roles(false, false, true, false), &pushed), None, false), None);
        // A force push of mine after a rebase dates the push.
        let forced = [events[0].clone(), event(EventKind::ForcePush, "2026-12-03T10:00:00Z", ME)];
        assert_eq!(new(&item(pull, roles(false, false, true, false), &forced), None, false), None);
    }

    #[test]
    fn several_roles_one_item() {
        // GHB AC10: mine and in a watched repository: its roles merge into one item.
        let roles = roles(true, false, false, false).merge(roles(false, false, false, true));
        assert!(roles.author && roles.watched && !roles.assignee);
    }

    #[test]
    fn what_existed_before_the_account_is_not_new() {
        // GHB AC12: events before the baseline make nothing new.
        let pull = light("P1", Kind::PullRequest, "bob", "2026-11-02T10:00:00Z");
        let old = [targeted(EventKind::ReviewRequested, "2026-11-02T10:01:00Z", "bob", Some(ME)), comment("2026-11-20T10:00:00Z", "bob")];
        assert_eq!(new(&item(pull, roles(false, false, true, false), &old), None, false), None);
        let issue = item(light("I1", Kind::Issue, "bob", "2026-11-05T10:00:00Z"), roles(false, false, false, true), &[]);
        assert_eq!(new(&issue, Some("2026-10-01T00:00:00Z"), false), None);
    }

    #[test]
    fn counter_caps_at_99() {
        // GHB AC13, AC14.
        assert_eq!(counter(0), None);
        assert_eq!(counter(3).as_deref(), Some("3"));
        assert_eq!(counter(99).as_deref(), Some("99"));
        assert_eq!(counter(120).as_deref(), Some("99+"));
    }

    #[test]
    fn notifications_of_what_became_new() {
        // GHB AC18: two items new at the same round, the most recent first.
        let at = |time: &str| Some(Trigger { at: time.into(), what: What::Reviewed, link: String::new() });
        let items: Vec<Item> = ["P1", "P2", "P3"]
            .iter()
            .map(|id| Item { light: light(id, Kind::PullRequest, ME, BASELINE), ..Item::default() })
            .collect();
        let shown = [
            Shown { account: ME, item: &items[0], new: at("2026-12-03T10:00:00Z") },
            Shown { account: ME, item: &items[1], new: at("2026-12-03T11:00:00Z") },
            Shown { account: ME, item: &items[2], new: None },
        ];
        let entered = entered(&HashMap::new(), &shown, &[]);
        let ids: Vec<&str> = entered.iter().map(|shown| shown.item.light.id.as_str()).collect();
        assert_eq!(ids, ["P2", "P1"]);
        // Already new at the previous round: no notification; new again later: one.
        let previous = news(&shown);
        assert!(super::entered(&previous, &shown, &[]).is_empty());
        let later = [Shown { account: ME, item: &items[0], new: at("2026-12-04T10:00:00Z") }];
        assert_eq!(super::entered(&previous, &later, &[]).len(), 1);
        // GHB AC19: the first round of an account notifies nothing.
        assert!(super::entered(&HashMap::new(), &shown, &[ME.to_string()]).is_empty());
        assert_eq!(count(&shown), 2);
    }

    #[test]
    fn what_texts() {
        assert_eq!(What::Comments(1).text(), "1 comment");
        assert_eq!(What::Comments(3).text(), "3 comments");
        assert_eq!(What::ReviewRequested.text(), "review requested");
    }
}
