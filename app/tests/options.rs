//! The tests of `specs/structural/options.md`.

mod bench;

use std::{fs, os::windows::fs::OpenOptionsExt};

use bench::{
    Bench, combo_boxes, labels, list_items, open_list, open_options, panel, select_item,
    selected_item, set_app_mode, theme,
};
use i_slint_backend_testing::AccessibleRole;
use slint::language::ColorScheme;

/// The share mode of Windows that lets the other handles only read the file.
const FILE_SHARE_READ: u32 = 1;

/// Starts the application on this settings file and this app mode, and checks
/// the selected item and the theme.
fn assert_start(settings: &str, app_mode: ColorScheme, item: &str, displayed: &str) {
    let bench = Bench::new();
    bench.write_settings(settings);
    set_app_mode(app_mode);

    let island = bench.start().unwrap();

    assert_eq!(theme(&island), displayed);
    open_options(&island);
    assert_eq!(selected_item(&island), item);
}

#[test]
fn t1_the_options_are_a_combo_box_of_four_themes() {
    let bench = Bench::new();
    bench.write_settings(r#"{"theme": "auto"}"#);
    set_app_mode(ColorScheme::Dark);

    let island = bench.start().unwrap();

    assert_eq!(theme(&island), "dark");
    open_options(&island);
    let group_boxes = panel(&island)
        .unwrap()
        .query_descendants()
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all();
    assert_eq!(labels(&group_boxes), ["Theme"]);
    let in_group_box = group_boxes[0]
        .query_descendants()
        .match_accessible_role(AccessibleRole::Combobox)
        .find_all();
    assert_eq!(in_group_box.len(), 1);
    assert_eq!(combo_boxes(&island).len(), 1);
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
    bench.write_settings(r#"{"theme": "auto"}"#);
    let island = bench.start().unwrap();
    assert_eq!(theme(&island), "light");
    open_options(&island);

    select_item(&island, "Black");

    assert_eq!(selected_item(&island), "Black");
    assert_eq!(theme(&island), "black");
    assert_eq!(bench.saved_theme(), "black");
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
fn l1_an_absent_settings_file_gives_auto() {
    let bench = Bench::new();
    assert!(!bench.settings_file.exists());
    set_app_mode(ColorScheme::Dark);

    let island = bench.start().unwrap();

    assert_eq!(theme(&island), "dark");
    open_options(&island);
    assert_eq!(selected_item(&island), "Auto");
}

#[test]
fn l2_a_settings_file_that_cannot_be_read_gives_auto() {
    let bench = Bench::new();
    // Its content gives another theme than Auto.
    bench.write_settings(r#"{"theme": "light"}"#);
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
}

#[test]
fn l3_a_settings_file_that_is_not_json_gives_auto() {
    assert_start(r#"{"theme":"#, ColorScheme::Dark, "Auto", "dark");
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
    assert_eq!(bench.saved_theme(), "dark");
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

    assert_eq!(bench.saved_theme(), "light");
    assert_eq!(selected_item(&island), "Dark");
    assert_eq!(theme(&island), "dark");
    // No message: the texts are the same as before.
    assert_eq!(displayed_texts(&island), texts);
}

/// The texts that the window displays, outside the value of the combo box.
fn displayed_texts(island: &notch::IslandWindow) -> Vec<String> {
    let texts = i_slint_backend_testing::ElementQuery::from_root(island)
        .match_descendants()
        .match_predicate(|element| element.accessible_label().is_some())
        .find_all();
    labels(&texts)
}
