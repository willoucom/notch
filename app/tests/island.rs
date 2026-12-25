//! The tests of `specs/structural/island.md`.

mod bench;

use std::{rc::Rc, time::Duration};

use bench::{Bench, Stacked, clock, context_menu, is_reduced, labels, panel, right_click, time};
use notch::{IslandWindow, Screen};
use slint::{
    ComponentHandle,
    platform::{PointerEventButton, update_timers_and_animations},
};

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

/// The island Displayed and the panel none, on this permanent reduction and
/// this full-screen application.
fn start_with(
    bench: &Rc<Bench>,
    permanent_reduction: bool,
    full_screen_application: Option<Screen>,
) -> IslandWindow {
    bench.write_settings(&format!(r#"{{"reduced": {permanent_reduction}}}"#));
    bench.full_screen_application.set(full_screen_application);
    let island = bench.start().unwrap();
    assert!(panel(&island).is_none());
    assert_eq!(island.get_permanent_reduction(), permanent_reduction);
    island
}

#[test]
fn t6_a_full_screen_application_on_the_main_screen_reduces_the_island() {
    let bench = Bench::new();
    let island = start_with(&bench, false, None);
    assert!(!is_reduced(&island));

    bench.change_full_screen_application(Some(Screen::Main));

    assert!(is_reduced(&island));
}

#[test]
fn t7_the_island_is_not_reduced_once_the_full_screen_application_has_left() {
    let bench = Bench::new();
    let island = start_with(&bench, false, Some(Screen::Main));
    assert!(is_reduced(&island));

    bench.change_full_screen_application(None);

    assert!(!is_reduced(&island));
}

#[test]
fn t8_the_permanent_reduction_keeps_the_island_reduced() {
    let bench = Bench::new();
    let island = start_with(&bench, true, Some(Screen::Main));

    bench.change_full_screen_application(None);

    assert!(is_reduced(&island));
}

#[test]
fn t9_the_island_starts_reduced_in_front_of_a_full_screen_application() {
    let bench = Bench::new();

    let island = start_with(&bench, false, Some(Screen::Main));

    assert!(is_reduced(&island));
}

#[test]
fn t10_the_permanent_reduction_turned_on_reduces_the_island() {
    let bench = Bench::new();
    let island = start_with(&bench, false, None);
    assert!(!is_reduced(&island));

    island.set_permanent_reduction(true);
    update_timers_and_animations();

    assert!(is_reduced(&island));
}

#[test]
fn t11_the_island_is_not_reduced_once_the_permanent_reduction_is_off() {
    let bench = Bench::new();
    let island = start_with(&bench, true, None);
    assert!(is_reduced(&island));

    island.set_permanent_reduction(false);
    update_timers_and_animations();

    assert!(!is_reduced(&island));
}

#[test]
fn t12_a_full_screen_application_on_another_screen_does_not_reduce_the_island() {
    let bench = Bench::new();
    let island = start_with(&bench, false, None);

    bench.change_full_screen_application(Some(Screen::Other));

    assert!(!is_reduced(&island));
}
