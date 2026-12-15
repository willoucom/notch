//! The rules of the GitHub tab (spec "GitHub tab", design D9): the column of
//! each item, the order in a column and the cap of rows. Pure functions of the
//! facts, so that they are tested without drawing.

use crate::github::graphql::Roles;
use crate::github::news::Shown;

/// Rows shown in a column at most; the next ones are summed up in "N more".
pub const MAX_ROWS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    ReviewRequested,
    Mine,
    Watched,
}

impl Column {
    pub const ALL: [Column; 3] = [Column::ReviewRequested, Column::Mine, Column::Watched];

    pub fn name(self) -> &'static str {
        match self {
            Self::ReviewRequested => "Review requested",
            Self::Mine => "Mine",
            Self::Watched => "Watched repositories",
        }
    }
}

/// The one column of an item (spec AC10, AC15): "Review requested" first,
/// then "Mine" (opened or assigned), then "Watched repositories".
pub fn column(roles: &Roles) -> Column {
    if roles.review_requested {
        Column::ReviewRequested
    } else if roles.author || roles.assignee {
        Column::Mine
    } else {
        Column::Watched
    }
}

/// What a column shows.
pub struct Listed<'a, 'b> {
    pub column: Column,
    pub rows: Vec<&'b Shown<'a>>,
    /// Items of the column left out of `rows`.
    pub more: usize,
    /// New items in the column.
    pub new: usize,
}

/// A column's rows: the new items first, the most recently made new first,
/// then the others, the most recently updated first; at most `cap`.
pub fn show<'a, 'b>(shown: &'b [Shown<'a>], column: Column, cap: usize) -> Listed<'a, 'b> {
    let mut rows: Vec<&Shown> = shown.iter().filter(|shown| self::column(&shown.item.roles) == column).collect();
    rows.sort_by(|a, b| {
        let key = |s: &Shown| (s.new.as_ref().map(|t| t.at.clone()), s.item.light.updated_at.clone());
        let (a, b) = (key(a), key(b));
        // New before not new (Some > None), then the later first.
        b.0.is_some().cmp(&a.0.is_some()).then_with(|| b.0.cmp(&a.0)).then_with(|| b.1.cmp(&a.1))
    });
    let new = rows.iter().filter(|shown| shown.new.is_some()).count();
    let more = rows.len().saturating_sub(cap);
    rows.truncate(cap);
    Listed { column, rows, more, new }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::graphql::Kind;
    use crate::github::news::tests::light;
    use crate::github::news::{Item, Trigger, What};

    fn roles(author: bool, assignee: bool, review: bool, watched: bool) -> Roles {
        Roles { author, assignee, review_requested: review, watched }
    }

    #[test]
    fn one_column_per_item() {
        // GHB AC15: review requested and mine: "Review requested" only.
        assert_eq!(column(&roles(true, false, true, false)), Column::ReviewRequested);
        // GHB AC10: mine and watched: "Mine" only.
        assert_eq!(column(&roles(true, false, false, true)), Column::Mine);
        assert_eq!(column(&roles(false, true, false, false)), Column::Mine);
        assert_eq!(column(&roles(false, false, false, true)), Column::Watched);
    }

    #[test]
    fn new_first_then_updated_capped_at_ten() {
        // GHB AC15: 13 items, 10 shown then "3 more"; the new ones first.
        let items: Vec<Item> = (0..13)
            .map(|i| {
                let mut light = light(&format!("I{i:02}"), Kind::Issue, "bob", "2026-12-02T10:00:00Z");
                light.updated_at = format!("2026-12-03T10:{i:02}:00Z");
                Item { light, roles: roles(true, false, false, false), ..Item::default() }
            })
            .collect();
        let new = |at: &str| Some(Trigger { at: at.into(), what: What::Comments(1), link: String::new() });
        let shown: Vec<Shown> = items
            .iter()
            .enumerate()
            .map(|(i, item)| Shown {
                account: "me",
                item,
                new: match i {
                    2 => new("2026-12-04T09:00:00Z"),
                    5 => new("2026-12-04T10:00:00Z"),
                    _ => None,
                },
            })
            .collect();
        let mine = show(&shown, Column::Mine, MAX_ROWS);
        let ids: Vec<&str> = mine.rows.iter().map(|s| s.item.light.id.as_str()).collect();
        assert_eq!(&ids[..4], ["I05", "I02", "I12", "I11"]);
        assert_eq!((mine.rows.len(), mine.more, mine.new), (10, 3, 2));
        let empty = show(&shown, Column::Watched, MAX_ROWS);
        assert_eq!((empty.rows.len(), empty.more, empty.new), (0, 0, 0));
    }
}
