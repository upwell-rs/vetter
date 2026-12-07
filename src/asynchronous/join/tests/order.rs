//! Which failure each join returns, in which order, and how many polls it takes.

use super::*;

#[test]
fn first_returns_the_failure_that_finishes_first_and_drops_the_rest() {
    let dropped = Arc::new(AtomicUsize::new(0));
    let slots = checks(&[(5, true), (2, true), (9, false)], &dropped);

    let (result, polls) = count_polls(First::new(slots));

    let error = result.expect_err("two checks fail");

    assert_eq!(index_of(&error), [Segment::Index(1)]);
    assert_eq!(polls, 3);
    assert_eq!(dropped.load(Ordering::SeqCst), 3);
}

#[test]
fn first_waits_for_the_slowest_when_all_pass() {
    let dropped = Arc::new(AtomicUsize::new(0));
    let slots = checks(&[(3, false), (7, false), (1, false)], &dropped);

    let (result, polls) = count_polls(First::new(slots));

    assert!(result.is_ok());
    assert_eq!(polls, 8);
    assert!(count_polls(First::<Delayed>::new([])).0.is_ok());
}

#[test]
fn all_orders_failures_by_slot_not_by_finish() {
    let dropped = Arc::new(AtomicUsize::new(0));
    let slots = checks(&[(6, true), (0, false), (1, true), (3, true)], &dropped)
        .into_iter()
        .map(collecting);

    let (result, polls) = count_polls(All::new(slots));

    let errors = result.expect_err("three checks fail");
    let order: Vec<_> = errors.iter().map(index_of).collect();

    assert_eq!(
        order,
        [
            vec![Segment::Index(0)],
            vec![Segment::Index(2)],
            vec![Segment::Index(3)],
        ]
    );
    assert_eq!(polls, 7);
}

#[test]
fn first2_overlaps_and_returns_the_earlier_failure() {
    let dropped = Arc::new(AtomicUsize::new(0));
    let mut failing = checks(&[(4, true), (1, true)], &dropped).into_iter();
    let mut passing = checks(&[(4, false), (6, false)], &dropped).into_iter();

    let (failed, failed_polls) = count_polls(first2(
        failing.next().expect("slow"),
        failing.next().expect("fast"),
    ));
    let (passed, passed_polls) = count_polls(first2(
        passing.next().expect("left"),
        passing.next().expect("right"),
    ));

    assert_eq!(
        index_of(&failed.expect_err("both fail")),
        [Segment::Index(1)]
    );
    assert_eq!(failed_polls, 2);
    assert!(passed.is_ok());
    assert_eq!(passed_polls, 7);
}

#[test]
fn all2_overlaps_and_keeps_argument_order() {
    let dropped = Arc::new(AtomicUsize::new(0));
    let mut specs = checks(&[(5, true), (1, true)], &dropped).into_iter();
    let left = collecting(specs.next().expect("left"));
    let right = collecting(specs.next().expect("right"));

    let (result, polls) = count_polls(all2(left, right));

    let errors = result.expect_err("both fail");
    let order: Vec<_> = errors.iter().map(index_of).collect();

    assert_eq!(order, [vec![Segment::Index(0)], vec![Segment::Index(1)]]);
    assert_eq!(polls, 6);
}
