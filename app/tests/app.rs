//! The tests of `specs/structural/app.md`.

mod bench;

use bench::Bench;

#[test]
fn t1_a_second_instance_of_the_same_version_stops_without_displaying_anything() {
    let bench = Bench::new();
    bench.same_version_runs.set(true);

    let island = bench.start();

    assert!(island.is_none());
    assert!(bench.order.borrow().is_empty());
}
