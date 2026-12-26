//! The tests of `specs/structural/update.md`.

mod bench;

use std::{fs, rc::Rc, time::Duration};

use bench::Bench;
use i_slint_backend_testing::mock_elapsed_time;
use notch::IslandWindow;
use slint::ComponentHandle;

/// A checksum that is not the one of the installer.
const OTHER_CHECKSUM: &str =
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  other.exe\n";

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

    mock_elapsed_time(Duration::from_secs(2 * 60 * 60));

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

    let _island = start_without_message(&bench);

    assert_eq!(bench.searches.get(), 1);
    assert!(started_installers(&bench).is_empty());
}

#[test]
fn l5_the_installer_cannot_be_downloaded() {
    let bench = bench_with("2026.12.12", "2026.12.13");
    bench.installer.set(None);

    let _island = start_without_message(&bench);

    assert_eq!(bench.searches.get(), 1);
    assert!(started_installers(&bench).is_empty());
}

#[test]
fn l6_the_checksum_cannot_be_downloaded() {
    let bench = bench_with("2026.12.12", "2026.12.13");
    bench.checksum.set(None);

    let _island = start_without_message(&bench);

    assert_eq!(bench.searches.get(), 1);
    assert!(started_installers(&bench).is_empty());
}

#[test]
fn l7_the_checksum_is_the_one_of_another_file() {
    let bench = bench_with("2026.12.12", "2026.12.13");
    bench.checksum.set(Some(OTHER_CHECKSUM));

    let _island = start_without_message(&bench);

    assert_eq!(bench.searches.get(), 1);
    assert!(started_installers(&bench).is_empty());
}
