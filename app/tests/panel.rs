//! The tests of `specs/structural/panel.md`.

mod bench;

use bench::{Bench, labels, panel, point_at_island, point_at_panel, point_outside};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::LogicalSize;

fn has_icon(tab: &ElementHandle) -> bool {
    tab.query_descendants()
        .match_id("TabItem::tab-icon")
        .find_first()
        .is_some()
}

#[test]
fn t1_the_panel_is_displayed_when_the_pointer_enters_the_island() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    assert!(panel(&island).is_none());

    point_at_island(&island);

    let panel = panel(&island).expect("the panel is Displayed");
    assert!(bench.panel_in_region.get());
    let with_role = |role| {
        panel
            .query_descendants()
            .match_accessible_role(role)
            .find_all()
    };
    assert!(with_role(AccessibleRole::Button).is_empty());
    assert_eq!(with_role(AccessibleRole::TabList).len(), 1);
    let tabs = with_role(AccessibleRole::Tab);
    assert_eq!(labels(&tabs), ["", "Home"]);
    assert!(has_icon(&tabs[0]) && !has_icon(&tabs[1]));
    assert_eq!(tabs[0].accessible_item_selected(), Some(false));
    assert_eq!(tabs[1].accessible_item_selected(), Some(true));
    let contents = with_role(AccessibleRole::TabPanel);
    assert_eq!(labels(&contents), ["Home"]);
    // Slint keeps an element without size in the place of the hidden options.
    let content = contents[0]
        .query_descendants()
        .match_predicate(|element| element.size() != LogicalSize::default())
        .find_all();
    assert!(content.is_empty());
}

#[test]
fn t2_the_panel_is_none_when_the_pointer_leaves_it() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    point_at_island(&island);
    point_at_panel(&island);
    assert!(panel(&island).is_some());

    point_outside(&island);

    assert!(panel(&island).is_none());
    assert!(!bench.panel_in_region.get());
}
