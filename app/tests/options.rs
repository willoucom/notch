//! The tests of `specs/structural/options.md`.

mod bench;

use std::{fs, os::windows::fs::OpenOptionsExt};

use bench::{
    Bench, FILE_SHARE_READ, click_switch, combo_boxes, displayed_texts, labels, list_items,
    open_list, open_options, panel, select_item, selected_item, set_app_mode, switch_is_on,
    switches, theme,
};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::language::ColorScheme;

/// The texts of the switches.
const STARTUP: &str = "Start with Windows";
const REDUCED: &str = "Reduced island";

/// Starts the application on this settings file and this app mode, and checks
/// the selected item and the theme.
fn assert_start(
    settings: &str,
    app_mode: ColorScheme,
    item: &str,
    displayed: &str,
) -> notch::IslandWindow {
    let bench = Bench::new();
    bench.write_settings(settings);
    set_app_mode(app_mode);

    let island = bench.start().unwrap();

    assert_eq!(theme(&island), displayed);
    open_options(&island);
    assert_eq!(selected_item(&island), item);
    island
}

#[test]
fn t1_the_options_are_the_group_boxes_of_the_theme_of_the_startup_and_of_the_island() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "auto", "startup": true}"#);
    set_app_mode(ColorScheme::Dark);

    let island = bench.start().unwrap();

    assert_eq!(theme(&island), "dark");
    open_options(&island);
    let mut group_boxes = panel(&island)
        .unwrap()
        .query_descendants()
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all();
    // The order of the design system: alternately in the left column and in
    // the right one, each from top to bottom.
    let x = |group_box: &ElementHandle| group_box.absolute_position().x;
    let y = |group_box: &ElementHandle| group_box.absolute_position().y;
    group_boxes.sort_by(|a, b| y(a).total_cmp(&y(b)));
    let left_edge = group_boxes.iter().map(x).fold(f32::INFINITY, f32::min);
    let (left, right): (Vec<_>, Vec<_>) = group_boxes
        .into_iter()
        .partition(|group_box| x(group_box) == left_edge);
    let group_boxes: Vec<_> = left
        .into_iter()
        .zip(right)
        .flat_map(|(left, right)| [left, right])
        .collect();
    assert_eq!(labels(&group_boxes)[..3], ["Theme", "Startup", "Island"]);
    let in_group_box = group_boxes[0]
        .query_descendants()
        .match_accessible_role(AccessibleRole::Combobox)
        .find_all();
    assert_eq!(in_group_box.len(), 1);
    assert_eq!(combo_boxes(&island).len(), 1);
    for (group_box, text) in [(&group_boxes[1], STARTUP), (&group_boxes[2], REDUCED)] {
        let in_group_box = group_box
            .query_descendants()
            .match_accessible_role(AccessibleRole::Switch)
            .find_all();
        assert_eq!(labels(&in_group_box), [text]);
    }
    assert_eq!(switches(&island).len(), 2);
    assert_eq!(selected_item(&island), "Auto");
    open_list(&island);
    assert_eq!(
        labels(&list_items(&island)),
        ["Auto", "Light", "Dark", "Black"]
    );
}

#[test]
fn t2_the_light_theme_of_the_settings_file_is_displayed() {
    assert_start(r#"{"theme": "light"}"#, ColorScheme::Dark, "Light", "light");
}

#[test]
fn t3_the_dark_theme_of_the_settings_file_is_displayed() {
    assert_start(r#"{"theme": "dark"}"#, ColorScheme::Light, "Dark", "dark");
}

#[test]
fn t4_the_black_theme_of_the_settings_file_is_displayed() {
    assert_start(
        r#"{"theme": "black"}"#,
        ColorScheme::Light,
        "Black",
        "black",
    );
}

#[test]
fn t5_the_selected_theme_is_displayed_and_saved() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "auto", "startup": false}"#);
    let island = bench.start().unwrap();
    assert_eq!(theme(&island), "light");
    open_options(&island);

    select_item(&island, "Black");

    assert_eq!(selected_item(&island), "Black");
    assert_eq!(theme(&island), "black");
    let settings = bench.saved_settings();
    assert_eq!(settings["theme"], "black");
    assert_eq!(settings["startup"], false);
}

#[test]
fn t6_the_auto_theme_follows_the_app_mode() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "auto"}"#);
    let island = bench.start().unwrap();
    assert_eq!(theme(&island), "light");

    set_app_mode(ColorScheme::Dark);

    assert_eq!(theme(&island), "dark");
}

#[test]
fn t7_a_chosen_theme_does_not_follow_the_app_mode() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "light"}"#);
    let island = bench.start().unwrap();
    assert_eq!(theme(&island), "light");

    set_app_mode(ColorScheme::Dark);

    assert_eq!(theme(&island), "light");
}

#[test]
fn t8_the_automatic_start_of_the_settings_file_writes_the_startup_entry() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "auto", "startup": true}"#);
    assert!(!bench.startup_entry.get());

    let island = bench.start().unwrap();

    open_options(&island);
    assert!(switch_is_on(&island, STARTUP));
    assert!(bench.startup_entry.get());
}

#[test]
fn t9_no_automatic_start_in_the_settings_file_deletes_the_startup_entry() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "auto", "startup": false}"#);
    bench.startup_entry.set(true);

    let island = bench.start().unwrap();

    open_options(&island);
    assert!(!switch_is_on(&island, STARTUP));
    assert!(!bench.startup_entry.get());
}

#[test]
fn t10_the_switch_turned_off_is_saved_and_deletes_the_startup_entry() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "dark", "startup": true}"#);
    let island = bench.start().unwrap();
    assert!(bench.startup_entry.get());
    open_options(&island);

    click_switch(&island, STARTUP);

    assert!(!switch_is_on(&island, STARTUP));
    assert!(!bench.startup_entry.get());
    let settings = bench.saved_settings();
    assert_eq!(settings["theme"], "dark");
    assert_eq!(settings["startup"], false);
}

#[test]
fn t11_the_switch_turned_on_is_saved_and_writes_the_startup_entry() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "dark", "startup": false}"#);
    let island = bench.start().unwrap();
    assert!(!bench.startup_entry.get());
    open_options(&island);

    click_switch(&island, STARTUP);

    assert!(switch_is_on(&island, STARTUP));
    assert!(bench.startup_entry.get());
    let settings = bench.saved_settings();
    assert_eq!(settings["theme"], "dark");
    assert_eq!(settings["startup"], true);
}

#[test]
fn t12_the_permanent_reduction_of_the_settings_file_is_on() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "auto", "startup": false, "reduced": true}"#);

    let island = bench.start().unwrap();

    open_options(&island);
    assert!(switch_is_on(&island, REDUCED));
}

#[test]
fn t13_the_permanent_reduction_of_the_settings_file_is_off() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "auto", "startup": false, "reduced": false}"#);

    let island = bench.start().unwrap();

    open_options(&island);
    assert!(!switch_is_on(&island, REDUCED));
}

/// Starts the application on this permanent reduction, changes the switch, and
/// checks the switch and the settings file.
fn assert_reduction_changed(before: bool, after: bool) {
    let bench = Bench::new();
    bench.write_settings(&format!(
        r#"{{"theme": "dark", "startup": false, "reduced": {before}}}"#
    ));
    let island = bench.start().unwrap();
    open_options(&island);
    assert_eq!(switch_is_on(&island, REDUCED), before);

    click_switch(&island, REDUCED);

    assert_eq!(switch_is_on(&island, REDUCED), after);
    let settings = bench.saved_settings();
    assert_eq!(settings["theme"], "dark");
    assert_eq!(settings["startup"], false);
    assert_eq!(settings["reduced"], after);
}

#[test]
fn t14_the_permanent_reduction_turned_on_is_saved() {
    assert_reduction_changed(false, true);
}

#[test]
fn t15_the_permanent_reduction_turned_off_is_saved() {
    assert_reduction_changed(true, false);
}

#[test]
fn l1_an_absent_settings_file_gives_auto_and_the_automatic_start() {
    let bench = Bench::new();
    assert!(!bench.settings_file.exists());
    set_app_mode(ColorScheme::Dark);

    let island = bench.start().unwrap();

    assert_eq!(theme(&island), "dark");
    open_options(&island);
    assert_eq!(selected_item(&island), "Auto");
    assert!(switch_is_on(&island, STARTUP));
    assert!(!switch_is_on(&island, REDUCED));
}

#[test]
fn l2_a_settings_file_that_cannot_be_read_gives_auto_and_the_automatic_start() {
    let bench = Bench::new();
    // Its content gives other options than the ones expected.
    bench.write_settings(r#"{"theme": "light", "startup": false}"#);
    // While this handle is open, Windows refuses any other one.
    let _handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&bench.settings_file)
        .unwrap();
    assert!(fs::read(&bench.settings_file).is_err());
    set_app_mode(ColorScheme::Dark);

    let island = bench.start().unwrap();

    assert_eq!(theme(&island), "dark");
    open_options(&island);
    assert_eq!(selected_item(&island), "Auto");
    assert!(switch_is_on(&island, STARTUP));
    assert!(!switch_is_on(&island, REDUCED));
}

#[test]
fn l3_a_settings_file_that_is_not_json_gives_auto_and_the_automatic_start() {
    let island = assert_start(r#"{"theme":"#, ColorScheme::Dark, "Auto", "dark");
    assert!(switch_is_on(&island, STARTUP));
    assert!(!switch_is_on(&island, REDUCED));
}

#[test]
fn l4_an_unknown_theme_gives_auto() {
    assert_start(r#"{"theme": "blue"}"#, ColorScheme::Dark, "Auto", "dark");
}

#[test]
fn l5_the_settings_file_is_created_with_its_folder() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    assert!(!bench.settings_file.parent().unwrap().exists());
    open_options(&island);

    select_item(&island, "Dark");

    assert!(bench.settings_file.exists());
    assert_eq!(bench.saved_settings()["theme"], "dark");
}

#[test]
fn l6_the_theme_is_kept_when_the_settings_file_cannot_be_written() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "light"}"#);
    // While this handle is open, Windows only lets the file be read.
    let _handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&bench.settings_file)
        .unwrap();
    let island = bench.start().unwrap();
    assert_eq!(theme(&island), "light");
    open_options(&island);
    let texts = displayed_texts(&island);

    select_item(&island, "Dark");

    assert_eq!(bench.saved_settings()["theme"], "light");
    assert_eq!(selected_item(&island), "Dark");
    assert_eq!(theme(&island), "dark");
    // No message: the texts are the same as before.
    assert_eq!(displayed_texts(&island), texts);
}

#[test]
fn l7_an_automatic_start_that_is_not_a_boolean_gives_on() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "dark", "startup": "no"}"#);

    let island = bench.start().unwrap();

    open_options(&island);
    assert!(switch_is_on(&island, STARTUP));
}

#[test]
fn l8_the_automatic_start_is_kept_when_the_settings_file_cannot_be_written() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "light", "startup": true}"#);
    // While this handle is open, Windows only lets the file be read.
    let _handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&bench.settings_file)
        .unwrap();
    let island = bench.start().unwrap();
    open_options(&island);
    let texts = displayed_texts(&island);

    click_switch(&island, STARTUP);

    assert_eq!(bench.saved_settings()["startup"], true);
    assert!(!switch_is_on(&island, STARTUP));
    // No message: the texts are the same as before.
    assert_eq!(displayed_texts(&island), texts);
}

#[test]
fn l9_a_permanent_reduction_that_is_not_a_boolean_gives_off() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "dark", "startup": false, "reduced": "no"}"#);

    let island = bench.start().unwrap();

    open_options(&island);
    assert!(!switch_is_on(&island, REDUCED));
}

#[test]
fn l10_the_permanent_reduction_is_kept_when_the_settings_file_cannot_be_written() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "light", "startup": false, "reduced": false}"#);
    // While this handle is open, Windows only lets the file be read.
    let _handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&bench.settings_file)
        .unwrap();
    let island = bench.start().unwrap();
    open_options(&island);
    let texts = displayed_texts(&island);

    click_switch(&island, REDUCED);

    assert_eq!(bench.saved_settings()["reduced"], false);
    assert!(switch_is_on(&island, REDUCED));
    // No message: the texts are the same as before.
    assert_eq!(displayed_texts(&island), texts);
}
