//! The tests of `specs/structural/app.md`.

mod bench;

use std::{fs, os::windows::fs::OpenOptionsExt, panic, time::Duration};

use bench::{Bench, FILE_SHARE_READ, context_menu, displayed_texts, right_click, time};
use slint::{ComponentHandle, platform::PointerEventButton};

#[test]
fn t1_a_second_instance_of_the_same_version_stops_without_displaying_anything() {
    let bench = Bench::new();
    bench.same_version_runs.set(true);

    let island = bench.start();

    assert!(island.is_none());
    assert!(bench.order.borrow().is_empty());
}

#[test]
fn t2_the_start_creates_the_log_file_with_its_folder() {
    let bench = Bench::new();
    bench.local_time.set(time(14, 5, 9));
    assert!(!bench.log_file.parent().unwrap().exists());

    let _island = bench.start().unwrap();

    assert_eq!(bench.log(), "2026-03-02 14:05:09 Start 0.1.0\n");
}

#[test]
fn t3_quit_adds_the_stop_to_the_log_file() {
    let bench = Bench::new();
    bench.local_time.set(time(9, 0, 0));
    let island = bench.start().unwrap();
    let before = bench.log();
    assert_eq!(
        before.lines().last(),
        Some("2026-03-02 09:00:00 Start 0.1.0")
    );
    bench.local_time.set(time(14, 5, 9));
    right_click(&island);

    context_menu(&island)[0].mock_single_click(PointerEventButton::Left);
    i_slint_backend_testing::mock_elapsed_time(Duration::ZERO);

    assert_eq!(bench.log(), before + "2026-03-02 14:05:09 Stop\n");
}

#[test]
fn t4_a_panic_is_added_to_the_log_file() {
    let bench = Bench::new();
    bench.local_time.set(time(14, 5, 9));
    let _island = bench.start().unwrap();

    let line = line!() + 1;
    let panicked = panic::catch_unwind(|| panic!("test"));

    assert!(panicked.is_err());
    let expected = format!("2026-03-02 14:05:09 Panic at {}:{line}: test", file!());
    assert_eq!(bench.log().lines().last(), Some(&*expected));
}

#[test]
fn t5_the_end_of_the_session_is_added_to_the_log_file() {
    let bench = Bench::new();
    bench.local_time.set(time(14, 5, 9));
    let _island = bench.start().unwrap();

    bench.end_session();

    assert_eq!(
        bench.log().lines().last(),
        Some("2026-03-02 14:05:09 Windows session end")
    );
}

#[test]
fn l1_the_island_is_displayed_when_the_log_file_cannot_be_written() {
    let bench = Bench::new();
    fs::create_dir_all(bench.log_file.parent().unwrap()).unwrap();
    fs::write(&bench.log_file, "").unwrap();
    // While this handle is open, Windows only lets the file be read.
    let _handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&bench.log_file)
        .unwrap();

    let island = bench.start().unwrap();

    assert_eq!(bench.log(), "");
    assert!(island.window().is_visible());
    // No message: the island displays only its clock.
    assert!(displayed_texts(&island).iter().all(|text| text == "09:05"));
    assert!(!bench.notification().window().is_visible());
}
