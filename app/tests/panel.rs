//! The tests of `specs/structural/panel.md`.

mod bench;

use bench::{
    Bench, combo_boxes, labels, list_items, move_pointer, open_list, open_options, panel,
    point_at_island, point_at_panel, point_outside, tabs,
};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{LogicalSize, platform::PointerEventButton};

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
    assert_eq!(labels(&tabs)[..2], ["", "Home"]);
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

#[test]
fn t3_the_tab_of_the_options_contains_the_options() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    point_at_island(&island);
    assert_eq!(tabs(&island)[1].accessible_item_selected(), Some(true));
    assert!(combo_boxes(&island).is_empty());

    tabs(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(tabs(&island)[0].accessible_item_selected(), Some(true));
    let content = panel(&island)
        .unwrap()
        .query_descendants()
        .match_accessible_role(AccessibleRole::TabPanel)
        .find_first()
        .unwrap();
    let options = content
        .query_descendants()
        .match_inherits("Options")
        .find_all();
    assert_eq!(options.len(), 1);
    assert_eq!(combo_boxes(&island).len(), 1);
}

#[test]
fn t4_the_panel_selects_home_each_time_it_is_displayed() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    open_options(&island);
    assert_eq!(tabs(&island)[0].accessible_item_selected(), Some(true));

    point_outside(&island);
    assert!(panel(&island).is_none());
    point_at_island(&island);

    assert!(panel(&island).is_some());
    assert_eq!(tabs(&island)[1].accessible_item_selected(), Some(true));
}

#[test]
fn t5_the_panel_stays_displayed_while_the_pointer_is_over_the_list() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    open_options(&island);
    let combo_box = &combo_boxes(&island)[0];
    let x = combo_box.absolute_position().x + combo_box.size().width / 2.;
    let y = combo_box.absolute_position().y + combo_box.size().height / 2.;
    open_list(&island);
    assert_eq!(list_items(&island).len(), 4);

    // The list is over the combo box.
    move_pointer(&island, x, y);

    assert!(panel(&island).is_some());
    assert!(bench.panel_in_region.get());
    assert_eq!(list_items(&island).len(), 4);
}

#[test]
fn t6_the_list_is_closed_when_the_panel_is_displayed_again() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    open_options(&island);
    let combo_box = &combo_boxes(&island)[0];
    let x = combo_box.absolute_position().x + combo_box.size().width / 2.;
    let y = combo_box.absolute_position().y + combo_box.size().height / 2.;
    open_list(&island);
    move_pointer(&island, x, y);
    assert_eq!(list_items(&island).len(), 4);

    point_outside(&island);
    assert!(panel(&island).is_none());
    open_options(&island);

    assert!(panel(&island).is_some());
    assert_eq!(combo_boxes(&island).len(), 1);
    assert!(list_items(&island).is_empty());
}
