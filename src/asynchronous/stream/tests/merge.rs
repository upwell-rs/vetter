//! Merging two streams: which side goes first and how often a waiting side is polled.

use super::*;

#[test]
fn merge_hands_out_each_side_as_it_finishes_and_polls_the_left_first() {
    let log = Started::default();
    let mut units = checks(&[(4, true), (1, true), (2, false)], &log).into_iter();
    let (left, middle, right) = (
        units.next().expect("left"),
        units.next().expect("middle"),
        units.next().expect("right"),
    );

    let (found, polls) = drain(Merge::new(left, Merge::new(middle, right)));

    assert_eq!(found, at(&[1, 0]));
    assert_eq!(polls, 4);
    assert_eq!(started(&log), [0, 1, 2]);
}

/// Ported from `all2_overlaps_and_keeps_argument_order`. Once the right side has handed out its
/// violation and ended, the merge polls the left side again in the same task poll, so it takes
/// one task poll fewer than the slower side's delay plus one.
#[test]
fn merge_overlaps_and_collects_in_argument_order() {
    let log = Started::default();
    let mut specs = checks(&[(5, true), (1, true)], &log).into_iter();
    let left = specs.next().expect("left");
    let right = specs.next().expect("right");

    let (result, polls) = executor::count_polls(sorted(Merge::new(left, right)));

    let errors = result.expect_err("both fail");
    let order: Vec<Vec<Segment>> = errors
        .iter()
        .map(|error| error.path().segments().cloned().collect())
        .collect();

    assert_eq!(order, [vec![Segment::Index(0)], vec![Segment::Index(1)]]);
    assert_eq!(polls, 5);
}

#[test]
fn a_run_of_ready_violations_does_not_repoll_the_units_still_waiting() {
    let (merge_polls, unordered_polls) = (Arc::default(), Arc::default());
    let mut merge = Box::pin(Merge::new(
        Finished::new(0, Waiting(Arc::clone(&merge_polls))),
        Errors::new(1, failing(&[1, 2, 3])),
    ));
    let mut unordered = Unordered::new([
        Gated::open(Finished::new(0, Waiting(Arc::clone(&unordered_polls)))),
        Gated::closed(1, failing(&[1, 2, 3])),
    ]);

    let merged: Vec<_> = (0..4).map(|_| poll_once(&mut merge)).collect();
    let unordered: Vec<_> = (0..4).map(|_| poll_once(&mut unordered)).collect();

    for handed in [merged, unordered] {
        let ready = handed
            .iter()
            .filter(|poll| matches!(poll, Poll::Ready(Some(_))));

        assert_eq!(ready.count(), 3);
        assert!(handed[3].is_pending());
    }

    assert_eq!(merge_polls.load(Ordering::SeqCst), 2);
    assert_eq!(unordered_polls.load(Ordering::SeqCst), 1);
}
