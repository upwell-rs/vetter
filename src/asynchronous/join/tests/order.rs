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
fn first_returns_the_failure_woken_first_not_the_lowest_index() {
    let gates: Vec<Arc<Gate>> = (0..3).map(|_| Arc::default()).collect();
    let checks = gates.iter().enumerate().map(|(index, gate)| {
        let check = Gated(Arc::clone(gate));

        async move { check.await.and(Err(failure(index))) }
    });
    let mut first = Box::pin(First::new(checks));
    let mut cx = Context::from_waker(Waker::noop());

    let waiting = first.as_mut().poll(&mut cx);

    gates[2].open();
    gates[0].open();

    let finished = first.as_mut().poll(&mut cx);

    assert!(waiting.is_pending());
    assert!(matches!(
        finished,
        Poll::Ready(Err(error)) if index_of(&error) == [Segment::Index(2)]
    ));
}
