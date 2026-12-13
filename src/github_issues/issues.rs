//! GitHub's issues for the issues display (spec GHI, design D5 and D6): an
//! issue's light fields and timeline become a service-neutral `Issue`; the
//! texts are only read for the mentions of the account's user.

use crate::components::issues::{Issue, Sets};
use crate::github::graphql::{EventKind, Light, Timeline};

/// Whether `text` mentions `login`: `@login`, neither preceded nor followed
/// by what would make it another login or a team (design D5).
pub fn mentions(text: &str, login: &str) -> bool {
    let needle = format!("@{}", login.to_ascii_lowercase());
    let lower = text.to_ascii_lowercase();
    lower.match_indices(&needle).any(|(index, _)| {
        let before = lower[..index].chars().next_back();
        let after = lower[index + needle.len()..].chars().next();
        before.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '/'))
            && after.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-'))
    })
}

/// The issue for the display: its project is its repository, its owner the
/// group path; its reference `#123`; the comments and mentions from its
/// timeline (`me`: the account's login).
pub fn issue(light: &Light, sets: Sets, timeline: &Timeline, me: &str) -> Issue {
    let (owner, name) = light.repo.split_once('/').unwrap_or(("", light.repo.as_str()));
    let comments: Vec<(String, String)> = timeline
        .events
        .iter()
        .filter(|event| event.kind == EventKind::Comment)
        .map(|event| (event.by.first().cloned().unwrap_or_default(), event.at.clone()))
        .collect();
    let mut found = Vec::new();
    if mentions(&timeline.body, me) {
        found.push((light.author.clone(), light.created_at.clone()));
    }
    for event in timeline.events.iter().filter(|event| event.kind == EventKind::Comment && mentions(&event.body, me)) {
        found.push((event.by.first().cloned().unwrap_or_default(), event.at.clone()));
    }
    Issue {
        id: light.id.clone(),
        project_path: owner.to_string(),
        project_name: name.to_string(),
        reference: format!("#{}", light.number),
        title: light.title.clone(),
        url: light.url.clone(),
        author: light.author.clone(),
        created_at: light.created_at.clone(),
        updated_at: light.updated_at.clone(),
        assigned: light.assignees.iter().any(|login| login.eq_ignore_ascii_case(me)),
        sets,
        comments,
        mentions: found,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::issues::{Column, Source, place};
    use crate::github::graphql::{Event, Kind};
    use crate::github::news::tests::light;

    fn comment(by: &str, at: &str, body: &str) -> Event {
        Event { kind: EventKind::Comment, at: at.into(), by: vec![by.into()], url: String::new(), target: None, body: body.into() }
    }

    #[test]
    fn a_mention_is_the_login_alone() {
        // GHI AC5, design D5.
        assert!(mentions("Could @octo look?", "octo"));
        assert!(mentions("@Octo, please", "octo"));
        assert!(mentions("cc @octo", "octo"));
        assert!(!mentions("Could @octopus look?", "octo"));
        assert!(!mentions("Could @octo-bot look?", "octo"));
        assert!(!mentions("mail octo@example.com", "octo"));
        assert!(!mentions("the team @acme/octo", "octo"));
        assert!(!mentions("no mention", "octo"));
    }

    #[test]
    fn mentioned_in_a_comment_expects_a_reply() {
        // ISS AC4: a mention in someone else's comment, not commented since.
        let light = light("I3", Kind::Issue, "bob", "2026-12-12T15:43:43Z");
        let timeline = Timeline { body: "No mention here.".into(), events: vec![comment("bob", "2026-12-12T15:44:04Z", "Pinging @me in a comment.")] };
        let issue = issue(&light, Sets { mentioned: true, ..Sets::default() }, &timeline, "me");
        assert_eq!(issue.mentions, [("bob".to_string(), "2026-12-12T15:44:04Z".to_string())]);
        assert_eq!((issue.reference.as_str(), issue.project_path.as_str(), issue.project_name.as_str()), ("#7", "acme", "app"));
        let all = Sets { mine: true, commented: true, mentioned: true };
        let issues = [issue];
        assert_eq!(place(&[Source { account: "me", me: "me", issues: &issues }], all)[0].column, Column::ReplyExpected);
    }

    #[test]
    fn mentioned_in_the_body_by_its_author() {
        let light = light("I2", Kind::Issue, "bob", "2026-12-12T15:43:30Z");
        let timeline = Timeline { body: "Could @me look at this?".into(), events: Vec::new() };
        let issue = issue(&light, Sets::default(), &timeline, "me");
        assert_eq!(issue.mentions, [("bob".to_string(), "2026-12-12T15:43:30Z".to_string())]);
    }

    #[test]
    fn assigned_by_its_assignees() {
        let mut light = light("I4", Kind::Issue, "bob", "2026-12-12T15:44:07Z");
        light.assignees = vec!["ME".into()];
        assert!(issue(&light, Sets::default(), &Timeline::default(), "me").assigned);
    }
}
