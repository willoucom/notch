//! The board's rules (spec GLB "Columns", design D4): pure functions of the
//! merge requests and the account's username, without window or network.

use std::collections::HashSet;

use crate::components::mailbox::count_text;
use crate::gitlab::facts::MergeRequest;

/// A column of the board, in the order of spec "Columns".
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Column {
    Feedback,
    Ready,
    Waiting,
    Updated,
    ToReview,
    WaitingForAuthor,
}

impl Column {
    /// The "My merge requests" lane, left to right.
    pub const MINE: [Column; 3] = [Column::Feedback, Column::Ready, Column::Waiting];
    /// The "Others' merge requests" lane, left to right.
    pub const OTHERS: [Column; 3] = [Column::Updated, Column::ToReview, Column::WaitingForAuthor];

    /// The columns whose merge requests are counted and notified.
    pub fn is_action(self) -> bool {
        matches!(self, Column::Feedback | Column::Updated | Column::ToReview)
    }

    pub fn name(self) -> &'static str {
        match self {
            Column::Waiting => "Waiting",
            Column::Feedback => "Feedback to address",
            Column::Ready => "Approved, ready to merge",
            Column::Updated => "Updated since your feedback",
            Column::ToReview => "To review",
            Column::WaitingForAuthor => "Waiting for author",
        }
    }
}

/// The column of a merge request for the user `me`, or none (spec "Which
/// merge requests", "Columns").
pub fn column(request: &MergeRequest, me: &str) -> Option<Column> {
    let light = &request.light;
    let summary = &request.summary;
    if request.mine(me) {
        return Some(if !request.feedback().is_empty() {
            Column::Feedback
        } else if !light.draft && light.approved {
            Column::Ready
        } else {
            Column::Waiting
        });
    }
    if light.draft || request.approved_by(me) {
        return None;
    }
    Some(match &summary.my_last_comment {
        None => Column::ToReview,
        Some(comment) if summary.last_push.as_ref().is_some_and(|push| push > comment) => Column::Updated,
        Some(_) => Column::WaitingForAuthor,
    })
}

/// A merge request on the board.
#[derive(Clone, Copy, Debug)]
pub struct Placed<'a> {
    /// `username@host`.
    pub account: &'a str,
    pub request: &'a MergeRequest,
    pub column: Column,
}

impl Placed<'_> {
    /// When it got where it is, to pick the most recent of several entering
    /// together (spec AC20) and to sort "Feedback to address" (spec "GitLab tab").
    pub fn moment(&self) -> &str {
        let request = self.request;
        let summary = &request.summary;
        let moment = match self.column {
            Column::Feedback => request.feedback().last().map(|comment| comment.created_at.as_str()),
            Column::Updated => summary.last_push.as_deref(),
            _ => None,
        };
        moment.unwrap_or(&request.light.signals.updated_at)
    }

    fn key(&self) -> Key {
        (self.account.to_string(), self.request.light.id.clone(), self.column)
    }
}

/// The merge requests of one account on the board, in no particular order.
pub fn place<'a>(account: &'a str, me: &str, requests: &'a [MergeRequest]) -> Vec<Placed<'a>> {
    requests
        .iter()
        .filter_map(|request| column(request, me).map(|column| Placed { account, request, column }))
        .collect()
}

/// The number of merge requests in the action columns (spec AC12).
pub fn count(board: &[Placed]) -> usize {
    board.iter().filter(|placed| placed.column.is_action()).count()
}

/// The counter's text for `count` merge requests in the action columns,
/// `None` when nothing is shown (spec AC12, AC13).
pub fn counter(count: usize) -> Option<String> {
    match count {
        0 => None,
        n => Some(count_text(u32::try_from(n).unwrap_or(u32::MAX))),
    }
}

/// A merge request in an action column: account, id, column.
pub type Key = (String, String, Column);

/// What the next round compares with to find the merge requests that entered
/// an action column.
pub fn actions(board: &[Placed]) -> HashSet<Key> {
    board.iter().filter(|placed| placed.column.is_action()).map(Placed::key).collect()
}

/// The merge requests in an action column where they were not at the previous
/// round (spec "Notifications"), most recent first; none for the accounts
/// whose first round this is (spec AC21).
pub fn entered<'a>(previous: &HashSet<Key>, board: &[Placed<'a>], first: &[String]) -> Vec<Placed<'a>> {
    let mut entered: Vec<Placed> = board
        .iter()
        .filter(|placed| placed.column.is_action())
        .filter(|placed| !first.iter().any(|account| account == placed.account))
        .filter(|placed| !previous.contains(&placed.key()))
        .copied()
        .collect();
    entered.sort_by(|a, b| b.moment().cmp(a.moment()));
    entered
}

/// The merge requests of a column in their order within a project: oldest
/// first, except in "Feedback to address" where the most recent feedback comes
/// first (spec "GitLab tab"). The kanban board groups them by project (spec KBN).
pub fn ordered<'a>(board: &[Placed<'a>], column: Column) -> Vec<Placed<'a>> {
    let mut requests: Vec<Placed> = board.iter().filter(|placed| placed.column == column).copied().collect();
    requests.sort_by(|a, b| match column {
        Column::Feedback => b.moment().cmp(a.moment()),
        _ => a.request.light.created_at.cmp(&b.request.light.created_at),
    });
    requests
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitlab::facts::summarize;
    use crate::gitlab::facts::tests::{comment, person, push};
    use crate::gitlab::graphql::{Light, Note};

    fn request(id: &str, author: &str, notes: &[Note]) -> MergeRequest {
        let light = Light {
            id: id.into(),
            iid: id.into(),
            author: person(author),
            project_path: "group/app".into(),
            project_name: "app".into(),
            created_at: format!("c{id:0>3}"),
            ..Light::default()
        };
        MergeRequest { light, summary: summarize(notes, "me") }
    }

    #[test]
    fn lanes_follow_the_order_of_the_spec() {
        // GLB AC14: the columns side by side in the order of spec "Columns".
        let names = |lane: [Column; 3]| lane.map(Column::name);
        assert_eq!(names(Column::MINE), ["Feedback to address", "Approved, ready to merge", "Waiting"]);
        assert_eq!(names(Column::OTHERS), ["Updated since your feedback", "To review", "Waiting for author"]);
    }

    #[test]
    fn feedback_leaves_with_a_push() {
        // GLB AC7.
        let mut notes = vec![push("me", "t1"), comment("bob", "t2", true, false)];
        assert_eq!(column(&request("1", "me", &notes), "me"), Some(Column::Feedback));
        notes.push(push("me", "t3"));
        assert_eq!(column(&request("1", "me", &notes), "me"), Some(Column::Waiting));
    }

    #[test]
    fn plain_comment_of_an_approver_is_no_feedback() {
        // GLB AC8.
        let mut request = request("1", "me", &[push("me", "t1"), comment("dan", "t2", false, false)]);
        request.light.approvers = vec![person("dan")];
        assert_eq!(column(&request, "me"), Some(Column::Waiting));
    }

    #[test]
    fn approved_and_not_a_draft_is_ready() {
        // GLB AC9.
        let mut request = request("1", "me", &[]);
        request.light.approved = true;
        assert_eq!(column(&request, "me"), Some(Column::Ready));
        request.light.draft = true;
        assert_eq!(column(&request, "me"), Some(Column::Waiting));
    }

    #[test]
    fn others_move_from_review_to_waiting_to_updated() {
        // GLB AC10.
        let mut notes = vec![push("bob", "t1")];
        assert_eq!(column(&request("1", "bob", &notes), "me"), Some(Column::ToReview));
        notes.push(comment("me", "t2", true, false));
        assert_eq!(column(&request("1", "bob", &notes), "me"), Some(Column::WaitingForAuthor));
        notes.push(push("bob", "t3"));
        assert_eq!(column(&request("1", "bob", &notes), "me"), Some(Column::Updated));
    }

    #[test]
    fn others_drafts_and_approved_ones_are_left_out() {
        // GLB AC11.
        let mut draft = request("1", "bob", &[]);
        draft.light.draft = true;
        assert_eq!(column(&draft, "me"), None);
        let mut approved = request("2", "bob", &[]);
        approved.light.approvers = vec![person("me")];
        assert_eq!(column(&approved, "me"), None);
    }

    #[test]
    fn counter_sums_the_action_columns() {
        // GLB AC12.
        let feedback = [push("me", "t1"), comment("bob", "t2", true, false)];
        let reviewed = [comment("me", "t1", true, false), push("bob", "t2")];
        let waiting = [comment("me", "t1", true, false)];
        let requests = vec![
            request("1", "me", &feedback),
            request("2", "me", &feedback),
            request("3", "bob", &reviewed),
            request("4", "bob", &[]),
            request("5", "cy", &[]),
            request("6", "dan", &[]),
            request("7", "me", &[]),
            request("8", "bob", &waiting),
        ];
        let board = place("me@gitlab.com", "me", &requests);
        assert_eq!(count(&board), 6);
        assert_eq!(counter(count(&board)).as_deref(), Some("6"));
        let quiet = vec![request("7", "me", &[]), request("8", "bob", &waiting)];
        assert_eq!(counter(count(&place("me@gitlab.com", "me", &quiet))), None);
    }

    #[test]
    fn counter_caps_at_99() {
        // GLB AC13.
        let requests: Vec<MergeRequest> = (0..120).map(|i| request(&i.to_string(), "bob", &[])).collect();
        assert_eq!(counter(count(&place("me@gitlab.com", "me", &requests))).as_deref(), Some("99+"));
    }

    #[test]
    fn order_within_a_project() {
        // Spec "GitLab tab": oldest first; in "Feedback to address", the most
        // recent feedback first.
        let requests = vec![request("2", "bob", &[]), request("1", "bob", &[]), request("3", "bob", &[])];
        let placed = place("me@gitlab.com", "me", &requests);
        let ids: Vec<&str> = ordered(&placed, Column::ToReview).iter().map(|p| p.request.light.id.as_str()).collect();
        assert_eq!(ids, ["1", "2", "3"]);

        let requests = vec![
            request("1", "me", &[push("me", "t1"), comment("bob", "t2", true, false)]),
            request("2", "me", &[push("me", "t1"), comment("bob", "t5", true, false)]),
        ];
        let placed = place("me@gitlab.com", "me", &requests);
        let ids: Vec<&str> = ordered(&placed, Column::Feedback).iter().map(|p| p.request.light.id.as_str()).collect();
        assert_eq!(ids, ["2", "1"]);
    }

    #[test]
    fn entering_an_action_column_is_notified_most_recent_first() {
        // GLB AC20: two merge requests enter "To review" at the same round.
        let before = vec![request("1", "bob", &[comment("me", "t1", true, false)])];
        let previous = actions(&place("me@gitlab.com", "me", &before));
        assert!(previous.is_empty());
        let mut older = request("2", "bob", &[]);
        older.light.signals.updated_at = "t2".into();
        let mut newer = request("3", "cy", &[]);
        newer.light.signals.updated_at = "t3".into();
        let after = vec![before[0].clone(), older, newer];
        let board = place("me@gitlab.com", "me", &after);
        let entered = entered(&previous, &board, &[]);
        let ids: Vec<&str> = entered.iter().map(|p| p.request.light.id.as_str()).collect();
        assert_eq!(ids, ["3", "2"]);
        // At the next round, nothing new.
        assert!(super::entered(&actions(&board), &board, &[]).is_empty());
    }

    #[test]
    fn first_round_notifies_nothing() {
        // GLB AC21.
        let requests = vec![request("1", "bob", &[]), request("2", "me", &[push("me", "t1"), comment("bob", "t2", true, false)])];
        let board = place("me@gitlab.com", "me", &requests);
        assert!(entered(&HashSet::new(), &board, &["me@gitlab.com".into()]).is_empty());
        assert_eq!(entered(&HashSet::new(), &board, &[]).len(), 2);
    }
}
