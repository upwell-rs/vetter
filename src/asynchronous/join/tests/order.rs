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
