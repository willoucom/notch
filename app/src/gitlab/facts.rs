//! What Notch keeps of a merge request (design D5): its light fields, and a
//! summary of its last 100 notes made for the account's user. The notes
//! themselves are not kept.

use super::graphql::{Light, Note, Person};

/// A comment of someone else, after the user's last action.
#[derive(Clone, Debug, PartialEq)]
pub struct Comment {
    pub author: Person,
    pub created_at: String,
    /// In a thread, as opposed to a plain comment.
    pub resolvable: bool,
    pub resolved: bool,
}

/// The notes of a merge request, as the board rules need them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// The user's last comment.
    pub my_last_comment: Option<String>,
    /// The last commit push, by anyone.
    pub last_push: Option<String>,
    /// The user's last action: their last comment or commit push.
    pub my_last_action: Option<String>,
    /// The comments of others after the user's last action (all of them when
    /// the user has done nothing yet), oldest first.
    pub others: Vec<Comment>,
}

/// Summarizes the notes of a merge request for the user `me`.
pub fn summarize(notes: &[Note], me: &str) -> Summary {
    let mine = |note: &&Note| note.author.username == me;
    let latest = |times: &mut dyn Iterator<Item = &String>| times.max().cloned();
    let my_last_comment = latest(&mut notes.iter().filter(mine).filter(|n| !n.system).map(|n| &n.created_at));
    let last_push = latest(&mut notes.iter().filter(|n| n.push).map(|n| &n.created_at));
    let my_last_push = latest(&mut notes.iter().filter(mine).filter(|n| n.push).map(|n| &n.created_at));
    let my_last_action = my_last_comment.clone().max(my_last_push);
    let mut others: Vec<Comment> = notes
        .iter()
        .filter(|n| !n.system && !n.author.username.is_empty() && n.author.username != me)
        .filter(|n| my_last_action.as_ref().is_none_or(|action| n.created_at > *action))
        .map(|n| Comment {
            author: n.author.clone(),
            created_at: n.created_at.clone(),
            resolvable: n.resolvable,
            resolved: n.resolved,
        })
        .collect();
    others.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Summary { my_last_comment, last_push, my_last_action, others }
}

/// An open merge request of an account, for the board.
#[derive(Clone, Debug, PartialEq)]
pub struct MergeRequest {
    pub light: Light,
    pub summary: Summary,
}

impl MergeRequest {
    pub fn mine(&self, me: &str) -> bool {
        self.light.author.username == me
    }

    pub fn approved_by(&self, me: &str) -> bool {
        self.light.approvers.iter().any(|person| person.username == me)
    }

    /// The feedback to address on one of the user's merge requests (spec
    /// "Columns"): comments of others since the user's last action, in a
    /// thread that is not resolved; a plain comment of someone who currently
    /// approves the merge request does not count.
    pub fn feedback(&self) -> Vec<&Comment> {
        self.summary
            .others
            .iter()
            .filter(|comment| !comment.resolved)
            .filter(|comment| {
                comment.resolvable || !self.light.approvers.iter().any(|p| p.username == comment.author.username)
            })
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn person(username: &str) -> Person {
        Person { username: username.into(), name: username.to_uppercase() }
    }

    pub fn comment(author: &str, at: &str, thread: bool, resolved: bool) -> Note {
        Note {
            system: false,
            push: false,
            created_at: at.into(),
            author: person(author),
            discussion: format!("d-{at}"),
            resolvable: thread,
            resolved,
        }
    }

    pub fn push(author: &str, at: &str) -> Note {
        Note {
            system: true,
            push: true,
            created_at: at.into(),
            author: person(author),
            discussion: String::new(),
            resolvable: false,
            resolved: false,
        }
    }

    #[test]
    fn last_action_is_the_later_of_comment_and_push() {
        let notes = [comment("me", "t1", false, false), push("me", "t3"), comment("bob", "t2", true, false)];
        let summary = summarize(&notes, "me");
        assert_eq!(summary.my_last_comment.as_deref(), Some("t1"));
        assert_eq!(summary.last_push.as_deref(), Some("t3"));
        assert_eq!(summary.my_last_action.as_deref(), Some("t3"));
        // Bob's comment came before the push: no longer after the last action.
        assert!(summary.others.is_empty());
    }

    #[test]
    fn comments_after_the_last_action_are_kept() {
        let notes = [push("me", "t1"), comment("bob", "t2", true, false), comment("me", "t0", false, false)];
        let summary = summarize(&notes, "me");
        assert_eq!(summary.others.len(), 1);
        assert_eq!(summary.others[0].author.username, "bob");
        // Someone else's push is not the user's action.
        let summary = summarize(&[push("bob", "t1"), comment("cy", "t0", true, false)], "me");
        assert_eq!(summary.my_last_action, None);
        assert_eq!(summary.last_push.as_deref(), Some("t1"));
        assert_eq!(summary.others.len(), 1);
    }

    #[test]
    fn feedback_rules() {
        // GLB AC7, AC8: unresolved threads count; resolved ones do not; a
        // plain comment of a current approver does not.
        let notes = [
            push("me", "t0"),
            comment("bob", "t1", true, false),
            comment("cy", "t2", true, true),
            comment("dan", "t3", false, false),
            comment("eve", "t4", false, false),
        ];
        let light = Light { approvers: vec![person("dan")], author: person("me"), ..Light::default() };
        let request = MergeRequest { light, summary: summarize(&notes, "me") };
        let authors: Vec<&str> = request.feedback().iter().map(|c| c.author.username.as_str()).collect();
        assert_eq!(authors, ["bob", "eve"]);
    }
}
