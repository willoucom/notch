//! The tests of `specs/structural/island.md`.

mod bench;

use std::time::Duration;

use bench::{Bench, Stacked, clock, context_menu, labels, right_click, time};
use slint::{ComponentHandle, platform::PointerEventButton};

#[test]
fn t1_the_island_displays_the_clock_when_the_application_starts() {
    let bench = Bench::new();

    let island = bench.start().unwrap();

    assert!(island.window().is_visible());
    assert_eq!(clock(&island), ["09:05"]);
}

#[test]
fn t2_the_clock_changes_with_the_minute() {
    let bench = Bench::new();
    bench.local_time.set(time(9, 5, 59));
    let island = bench.start().unwrap();
    assert_eq!(clock(&island), ["09:05"]);

    bench.local_time.set(time(9, 6, 0));
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));

    assert_eq!(clock(&island), ["09:06"]);
}

#[test]
fn t3_a_right_click_opens_the_context_menu() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    assert!(context_menu(&island).is_empty());

    right_click(&island);

    assert_eq!(labels(&context_menu(&island)), ["Quit"]);
}

#[test]
fn t4_quit_stops_the_application() {
    let bench = Bench::new();
    let island = bench.start().unwrap();
    right_click(&island);

    context_menu(&island)[0].mock_single_click(PointerEventButton::Left);
    i_slint_backend_testing::mock_elapsed_time(Duration::ZERO);

    assert!(!island.window().is_visible());
    assert!(bench.stopped.get());
}

#[test]
fn t5_the_island_stays_in_front_of_the_foreground_window() {
    let bench = Bench::new();
    let _island = bench.start().unwrap();
    bench
        .order
        .replace(vec![Stacked::Island, Stacked::Topmost("W")]);

    bench.bring_to_foreground("W");

    assert_eq!(
        *bench.order.borrow(),
        [Stacked::Island, Stacked::Topmost("W")]
    );
}
