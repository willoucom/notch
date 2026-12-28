//! The tests of `specs/structural/update.md`.

mod bench;

use std::{fs, rc::Rc, time::Duration};

use bench::{Bench, group_boxes, labels, open_options, panel, point_outside};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use notch::IslandWindow;
use slint::{ComponentHandle, platform::PointerEventButton};

/// A checksum that is not the one of the installer.
const OTHER_CHECKSUM: &str =
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  other.exe\n";

/// The texts of the button of the update.
const READY: &str = "Check for updates";
const SEARCHING: &str = "Checking…";
const UP_TO_DATE: &str = "Up to date";
const FAILED: &str = "Update failed";

const SEARCH_INTERVAL: Duration = Duration::from_secs(2 * 60 * 60);

/// The version of the application and the latest version are these ones.
fn bench_with(application: &'static str, latest: &'static str) -> Rc<Bench> {
    let bench = Bench::new();
    bench.application_version.set(application);
    bench.latest_version.set(Some(latest));
    bench
}

/// Starts the application, without any message: neither the panel nor the
/// notification is displayed.
fn start_without_message(bench: &Rc<Bench>) -> IslandWindow {
    let island = bench.start().unwrap();
    assert!(bench::panel(&island).is_none());
    assert!(!bench.notification().window().is_visible());
    island
}

fn started_installers(bench: &Bench) -> Vec<String> {
    bench.started_installers.borrow().clone()
}

/// The only button of the last group box of the displayed options, which has the
/// title `Version` with a version.
fn button(island: &IslandWindow) -> ElementHandle {
    let group_boxes = group_boxes(island);
    let group_box = group_boxes.last().unwrap();
    let title = group_box.accessible_label().unwrap();
    assert!(title.starts_with("Version "), "{title}");
    let mut buttons = group_box
        .query_descendants()
        .match_accessible_role(AccessibleRole::Button)
        .find_all();
    assert_eq!(buttons.len(), 1);
    buttons.remove(0)
}

fn button_text(island: &IslandWindow) -> String {
    button(island).accessible_label().unwrap().into()
}

fn button_is_enabled(island: &IslandWindow) -> bool {
    button(island).accessible_enabled().unwrap()
}

fn click_button(island: &IslandWindow) {
    button(island).mock_single_click(PointerEventButton::Left);
}

/// Starts the version `2026.12.12`, which is the latest one, and displays its
/// options: the update is Ready.
fn start_ready() -> (Rc<Bench>, IslandWindow) {
    let bench = bench_with("2026.12.12", "2026.12.12");
    let island = bench.start().unwrap();
    open_options(&island);
    assert_eq!(button_text(&island), READY);
    (bench, island)
}

/// Starts the application as `start_ready`, then runs a manual search that
/// GitHub does not answer: the update is Failed.
fn start_failed() -> (Rc<Bench>, IslandWindow) {
    let (bench, island) = start_ready();
    bench.latest_version.set(None);
    click_button(&island);
    assert_eq!(button_text(&island), FAILED);
    (bench, island)
}

/// Clicks the button of the Ready update, and checks that the update fails
/// without starting an installer.
fn assert_manual_failure(bench: &Bench, island: &IslandWindow) {
    click_button(island);

    assert_eq!(bench.searches.get(), 2);
    assert!(started_installers(bench).is_empty());
    assert_eq!(button_text(island), FAILED);
}

#[test]
fn t1_the_start_of_the_application_installs_a_more_recent_version() {
    let bench = bench_with("2026.12.12", "2026.12.13");

    let _island = bench.start().unwrap();

    assert_eq!(started_installers(&bench), ["notch-setup-2026.12.13.exe"]);
}

#[test]
fn t2_a_search_runs_2_hours_after_the_last_one() {
    let bench = bench_with("2026.12.12", "2026.12.12");
    let _island = bench.start().unwrap();
    assert!(started_installers(&bench).is_empty());
    bench.latest_version.set(Some("2026.12.13"));

    mock_elapsed_time(SEARCH_INTERVAL);

    assert_eq!(started_installers(&bench), ["notch-setup-2026.12.13.exe"]);
}

#[test]
fn t3_a_version_that_is_not_published_runs_no_search() {
    let bench = bench_with("0.1.0", "2026.12.13");

    let _island = bench.start().unwrap();

    assert_eq!(bench.searches.get(), 0);
    assert!(bench.downloads.borrow().is_empty());
    assert!(started_installers(&bench).is_empty());
}

#[test]
fn t4_the_version_of_the_application_is_not_downloaded() {
    let bench = bench_with("2026.12.12", "2026.12.12");

    let _island = bench.start().unwrap();

    assert_eq!(bench.searches.get(), 1);
    assert!(bench.downloads.borrow().is_empty());
    assert!(started_installers(&bench).is_empty());
}

#[test]
fn t5_the_other_files_of_the_folder_are_deleted() {
    let bench = bench_with("2026.12.12", "2026.12.13");
    fs::create_dir_all(&bench.installer_folder).unwrap();
    for file in ["notch-setup-2026.12.11.exe", "notch-setup-2026.12.12.exe"] {
        fs::write(bench.installer_folder.join(file), "").unwrap();
    }

    let _island = bench.start().unwrap();

    let files: Vec<_> = fs::read_dir(&bench.installer_folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(files, ["notch-setup-2026.12.13.exe"]);
}

#[test]
fn t6_the_options_end_with_the_published_version_and_its_button() {
    let bench = bench_with("2026.12.12", "2026.12.12");

    let island = bench.start().unwrap();

    open_options(&island);
    assert_eq!(
        labels(&group_boxes(&island)).last().unwrap(),
        "Version 2026.12.12"
    );
    assert!(button_is_enabled(&island));
    assert_eq!(button_text(&island), READY);
}

#[test]
fn t7_the_button_of_a_version_that_is_not_published_is_disabled() {
    let bench = Bench::new();
    bench.application_version.set("0.1.0");

    let island = bench.start().unwrap();

    open_options(&island);
    assert_eq!(
        labels(&group_boxes(&island)).last().unwrap(),
        "Version 0.1.0"
    );
    assert!(!button_is_enabled(&island));
    assert_eq!(button_text(&island), READY);
}

#[test]
fn t8_the_button_is_disabled_during_the_search_of_the_start() {
    let bench = Bench::new();
    bench.application_version.set("2026.12.12");
    bench.github_answers.set(false);

    let island = bench.start().unwrap();

    open_options(&island);
    assert!(!button_is_enabled(&island));
    assert_eq!(button_text(&island), SEARCHING);
}

#[test]
fn t9_a_click_on_the_button_runs_a_search() {
    let (bench, island) = start_ready();
    bench.github_answers.set(false);
    let searches = bench.searches.get();

    click_button(&island);

    assert_eq!(bench.searches.get(), searches + 1);
    assert!(!button_is_enabled(&island));
    assert_eq!(button_text(&island), SEARCHING);
}

#[test]
fn t10_a_manual_search_finds_the_application_up_to_date() {
    let (bench, island) = start_ready();

    click_button(&island);

    assert!(started_installers(&bench).is_empty());
    assert!(button_is_enabled(&island));
    assert_eq!(button_text(&island), UP_TO_DATE);
}

#[test]
fn t11_a_manual_search_installs_a_more_recent_version() {
    let (bench, island) = start_ready();
    bench.latest_version.set(Some("2026.12.13"));

    click_button(&island);

    assert_eq!(started_installers(&bench), ["notch-setup-2026.12.13.exe"]);
    assert!(!button_is_enabled(&island));
    assert_eq!(button_text(&island), SEARCHING);
}

#[test]
fn t12_the_update_is_no_longer_up_to_date_once_the_panel_is_none() {
    let (_bench, island) = start_ready();
    click_button(&island);
    assert_eq!(button_text(&island), UP_TO_DATE);

    point_outside(&island);
    assert!(panel(&island).is_none());
    open_options(&island);

    assert_eq!(button_text(&island), READY);
}

#[test]
fn t13_a_manual_search_delays_the_next_automatic_one() {
    let (bench, island) = start_ready();
    mock_elapsed_time(Duration::from_secs(60 * 60));
    click_button(&island);
    let searches = bench.searches.get();
    assert_eq!(searches, 2);

    mock_elapsed_time(SEARCH_INTERVAL - Duration::from_millis(1));
    assert_eq!(bench.searches.get(), searches);
    mock_elapsed_time(Duration::from_millis(1));

    assert_eq!(bench.searches.get(), searches + 1);
}

#[test]
fn t14_a_manual_search_follows_a_failed_one() {
    let (bench, island) = start_failed();
    bench.latest_version.set(Some("2026.12.12"));

    click_button(&island);

    assert_eq!(button_text(&island), UP_TO_DATE);
}

#[test]
fn t15_the_update_is_no_longer_failed_once_the_panel_is_none() {
    let (_bench, island) = start_failed();

    point_outside(&island);
    assert!(panel(&island).is_none());
    open_options(&island);

    assert_eq!(button_text(&island), READY);
}

#[test]
fn t16_the_result_of_a_manual_search_waits_for_the_panel() {
    let (bench, island) = start_ready();
    bench.github_answers.set(false);
    click_button(&island);
    point_outside(&island);
    assert!(panel(&island).is_none());

    bench.latest_version.set(Some("2026.12.12"));
    bench.answer_search();
    open_options(&island);

    assert_eq!(button_text(&island), UP_TO_DATE);
}

#[test]
fn t17_the_update_is_ready_10_seconds_after_the_start_of_the_installer() {
    let (bench, island) = start_ready();
    bench.latest_version.set(Some("2026.12.13"));
    click_button(&island);
    assert_eq!(started_installers(&bench), ["notch-setup-2026.12.13.exe"]);
    assert_eq!(button_text(&island), SEARCHING);

    mock_elapsed_time(Duration::from_secs(10));

    assert!(button_is_enabled(&island));
    assert_eq!(button_text(&island), READY);
}

#[test]
fn l1_the_numbers_are_compared_as_integers() {
    let bench = bench_with("2026.12.9", "2026.12.10");

    let _island = bench.start().unwrap();

    assert_eq!(started_installers(&bench), ["notch-setup-2026.12.10.exe"]);
}

#[test]
fn l2_the_years_are_compared_first() {
    let bench = bench_with("2026.12.10", "2027.1.0");

    let _island = bench.start().unwrap();

    assert_eq!(started_installers(&bench), ["notch-setup-2027.1.0.exe"]);
}

#[test]
fn l3_the_months_are_compared_as_integers() {
    let bench = bench_with("2026.12.0", "2026.9.1");

    let _island = bench.start().unwrap();

    assert_eq!(bench.searches.get(), 1);
    assert!(bench.downloads.borrow().is_empty());
    assert!(started_installers(&bench).is_empty());
}

#[test]
fn l4_github_does_not_answer() {
    let bench = bench_with("2026.12.12", "2026.12.13");
    bench.latest_version.set(None);

    let island = start_without_message(&bench);

    assert_eq!(bench.searches.get(), 1);
    assert!(started_installers(&bench).is_empty());
    open_options(&island);
    assert_eq!(button_text(&island), READY);
}

#[test]
fn l5_the_installer_cannot_be_downloaded() {
    let bench = bench_with("2026.12.12", "2026.12.13");
    bench.installer.set(None);

    let island = start_without_message(&bench);

    assert_eq!(bench.searches.get(), 1);
    assert!(started_installers(&bench).is_empty());
    open_options(&island);
    assert_eq!(button_text(&island), READY);
}

#[test]
fn l6_the_checksum_cannot_be_downloaded() {
    let bench = bench_with("2026.12.12", "2026.12.13");
    bench.checksum.set(None);

    let island = start_without_message(&bench);

    assert_eq!(bench.searches.get(), 1);
    assert!(started_installers(&bench).is_empty());
    open_options(&island);
    assert_eq!(button_text(&island), READY);
}

#[test]
fn l7_the_checksum_is_the_one_of_another_file() {
    let bench = bench_with("2026.12.12", "2026.12.13");
    bench.checksum.set(Some(OTHER_CHECKSUM));

    let island = start_without_message(&bench);

    assert_eq!(bench.searches.get(), 1);
    assert!(started_installers(&bench).is_empty());
    open_options(&island);
    assert_eq!(button_text(&island), READY);
}

#[test]
fn l8_github_does_not_answer_a_manual_search() {
    let (bench, island) = start_ready();
    bench.latest_version.set(None);

    assert_manual_failure(&bench, &island);

    assert!(button_is_enabled(&island));
}

#[test]
fn l9_the_installer_of_a_manual_search_cannot_be_downloaded() {
    let (bench, island) = start_ready();
    bench.latest_version.set(Some("2026.12.13"));
    bench.installer.set(None);

    assert_manual_failure(&bench, &island);
}

#[test]
fn l10_the_checksum_of_a_manual_search_cannot_be_downloaded() {
    let (bench, island) = start_ready();
    bench.latest_version.set(Some("2026.12.13"));
    bench.checksum.set(None);

    assert_manual_failure(&bench, &island);
}

#[test]
fn l11_the_checksum_of_a_manual_search_is_the_one_of_another_file() {
    let (bench, island) = start_ready();
    bench.latest_version.set(Some("2026.12.13"));
    bench.checksum.set(Some(OTHER_CHECKSUM));

    assert_manual_failure(&bench, &island);
}

#[test]
fn l12_the_installer_of_a_manual_search_cannot_be_written() {
    let (bench, island) = start_ready();
    bench.latest_version.set(Some("2026.12.13"));
    // Windows does not write a file in the place of a folder.
    let file = bench.installer_folder.join("notch-setup-2026.12.13.exe");
    fs::create_dir_all(file).unwrap();

    assert_manual_failure(&bench, &island);
}

#[test]
fn l13_the_installer_of_a_manual_search_cannot_be_started() {
    let (bench, island) = start_ready();
    bench.latest_version.set(Some("2026.12.13"));
    bench.installer_starts.set(false);

    assert_manual_failure(&bench, &island);
}
