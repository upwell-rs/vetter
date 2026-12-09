//! A whole walk with its sync violations first: an async check that finishes before the walk
//! first waits is held back until then, and nothing after.

use super::*;

#[test]
fn a_check_finished_on_its_first_poll_comes_after_the_later_sync_violations() {
    let log = Started::default();
    let mut units = checks(&[(0, true)], &log).into_iter();
    let instant = units.next().expect("instant");
    let walk = Merge::new(instant, Errors::new(1, failing(&[1, 2])));

    let (found, polls) = drain(SyncFirst::new(walk));

    assert_eq!(
        found,
        [
            (1, vec![Segment::Index(1)]),
            (1, vec![Segment::Index(2)]),
            (0, vec![Segment::Index(0)]),
        ]
    );
    assert_eq!(polls, 1);
}

#[test]
fn checks_held_back_come_once_the_walk_waits_then_the_rest_as_they_finish() {
    let log = Started::default();
    let mut units = checks(&[(0, true), (2, true), (1, true)], &log).into_iter();
    let (instant, slow, fast) = (
        units.next().expect("instant"),
        units.next().expect("slow"),
        units.next().expect("fast"),
    );
    let walk = Merge::new(
        Merge::new(instant, Errors::new(3, failing(&[3]))),
        Merge::new(slow, fast),
    );

    let (found, _) = drain(SyncFirst::new(walk));

    assert_eq!(found, at(&[3, 0, 2, 1]));
    assert_eq!(started(&log), [0, 1, 2]);
}
