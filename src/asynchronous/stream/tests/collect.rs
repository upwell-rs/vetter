//! The collectors: sync violations first then completion order, or position order whatever
//! order the units finish in.

use super::*;

/// The path of each violation collected, in order.
fn paths(errors: &Found) -> Vec<Vec<Segment>> {
    errors
        .iter()
        .map(|error| error.path().segments().cloned().collect())
        .collect()
}

#[test]
fn sorted_sorts_by_position_and_keeps_each_units_order() {
    let log = Started::default();
    let mut both = Found::new();

    both.push(failure(7));
    both.push(failure(8));

    let mut units = checks(&[(3, true), (0, true), (1, false)], &log).into_iter();
    let (slow, fast, passing) = (
        units.next().expect("slow"),
        units.next().expect("fast"),
        units.next().expect("passing"),
    );
    let walk = Merge::new(
        Merge::new(slow, Errors::new(3, both)),
        Merge::new(passing, fast),
    );

    let (result, _) = executor::count_polls(sorted(walk));

    let errors = result.expect_err("three units fail");

    assert_eq!(
        paths(&errors),
        [
            vec![Segment::Index(0)],
            vec![Segment::Index(1)],
            vec![Segment::Index(7)],
            vec![Segment::Index(8)],
        ]
    );
}

#[test]
fn collected_hands_sync_violations_first_and_keeps_each_units_order() {
    let log = Started::default();
    let mut both = Found::new();

    both.push(failure(7));
    both.push(failure(8));

    let mut units = checks(&[(3, true), (0, true), (1, false)], &log).into_iter();
    let (slow, fast, passing) = (
        units.next().expect("slow"),
        units.next().expect("fast"),
        units.next().expect("passing"),
    );
    let walk = Merge::new(
        Merge::new(slow, Errors::new(3, both)),
        Merge::new(passing, fast),
    );

    let (result, _) = executor::count_polls(collected(walk));

    let errors = result.expect_err("three units fail");

    assert_eq!(
        paths(&errors),
        [
            vec![Segment::Index(7)],
            vec![Segment::Index(8)],
            vec![Segment::Index(1)],
            vec![Segment::Index(0)],
        ]
    );
}

#[test]
fn collected_passes_when_no_unit_fails() {
    let log = Started::default();
    let units = checks(&[(2, false), (0, false)], &log);

    let (result, polls) = executor::count_polls(collected(Unordered::new(units)));

    assert!(result.is_ok());
    assert_eq!(polls, 3);
}

/// Ported from `all_orders_failures_by_slot_not_by_finish`. The collector polls again after each
/// violation, re-polling the checks that woke themselves meanwhile, so it takes fewer task polls
/// than the slowest check's delay plus one.
#[test]
fn sorted_orders_failures_by_position_not_by_finish() {
    let log = Started::default();
    let units = checks(&[(6, true), (0, false), (1, true), (3, true)], &log);

    let (result, polls) = executor::count_polls(sorted(Unordered::new(units)));

    let errors = result.expect_err("three checks fail");

    assert_eq!(
        paths(&errors),
        [
            vec![Segment::Index(0)],
            vec![Segment::Index(2)],
            vec![Segment::Index(3)],
        ]
    );
    assert_eq!(polls, 5);
}

#[test]
fn collected_orders_failures_by_finish() {
    let log = Started::default();
    let units = checks(&[(6, true), (0, false), (1, true), (3, true)], &log);

    let (result, polls) = executor::count_polls(collected(Unordered::new(units)));

    let errors = result.expect_err("three checks fail");

    assert_eq!(
        paths(&errors),
        [
            vec![Segment::Index(2)],
            vec![Segment::Index(3)],
            vec![Segment::Index(0)],
        ]
    );
    assert_eq!(polls, 5);
}

#[test]
fn collected_puts_every_sync_violation_ahead_of_many_instant_checks_in_order() {
    let log = Started::default();
    let elements = checks(&[(0, true); 100], &log)
        .into_iter()
        .enumerate()
        .map(|(index, check)| Merge::new(check, Errors::new(100 + index, failing(&[100 + index]))));

    let (result, polls) = executor::count_polls(collected(Unordered::new(elements)));

    let errors = result.expect_err("every element fails twice");
    let expected: Vec<Vec<Segment>> = (100..200)
        .chain(0..100)
        .map(|index| vec![Segment::Index(index)])
        .collect();

    assert_eq!(paths(&errors), expected);
    assert_eq!(polls, 1);
}

/// A walk that sets `dropped` when dropped.
struct Watched {
    walk: Pin<Box<Finished<Delayed, Builtin>>>,
    dropped: Arc<AtomicBool>,
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

impl Stream for Watched {
    type Item = (usize, ValidationError<Builtin>);

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.walk.as_mut().poll_next(cx)
    }
}

/// One check failing after `delay` polls, as a [`Watched`] walk, and its drop flag.
fn watched(delay: usize) -> (Watched, Arc<AtomicBool>) {
    let log = Started::default();
    let dropped = Arc::new(AtomicBool::new(false));
    let check = checks(&[(delay, true)], &log).pop().expect("one check");
    let walk = Watched {
        walk: Box::pin(check),
        dropped: Arc::clone(&dropped),
    };

    (walk, dropped)
}

/// Polls `collector` until it is ready, by hand: whether the walk was dropped by the time it
/// returned its output, and that output.
fn dropped_when_ready<C>(collector: C, dropped: &AtomicBool) -> (bool, Result<(), Found>)
where
    C: Future<Output = Result<(), Found>>,
{
    let mut collector = Box::pin(collector);
    let mut cx = Context::from_waker(Waker::noop());

    loop {
        if let Poll::Ready(output) = collector.as_mut().poll(&mut cx) {
            return (dropped.load(Ordering::SeqCst), output);
        }
    }
}

#[test]
fn collectors_drop_the_walk_before_they_return() {
    let (collecting, collecting_dropped) = watched(2);
    let (sorting, sorting_dropped) = watched(2);

    let collected = dropped_when_ready(collected(collecting), &collecting_dropped);
    let sorted = dropped_when_ready(sorted(sorting), &sorting_dropped);

    assert!(collected.0 && sorted.0);
    assert!(collected.1.is_err() && sorted.1.is_err());
}

#[test]
fn collectors_dropped_while_waiting_drop_the_walk() {
    let (collecting, collecting_dropped) = watched(5);
    let (sorting, sorting_dropped) = watched(5);
    let mut cx = Context::from_waker(Waker::noop());
    let mut collected = Box::pin(collected(collecting));
    let mut sorted = Box::pin(sorted(sorting));

    assert!(collected.as_mut().poll(&mut cx).is_pending());
    assert!(sorted.as_mut().poll(&mut cx).is_pending());
    assert!(!collecting_dropped.load(Ordering::SeqCst));
    assert!(!sorting_dropped.load(Ordering::SeqCst));

    drop((collected, sorted));

    assert!(collecting_dropped.load(Ordering::SeqCst));
    assert!(sorting_dropped.load(Ordering::SeqCst));
}

#[test]
#[should_panic(expected = "`Collected` polled after it finished")]
fn collected_polled_after_it_finished_panics() {
    let (walk, _) = watched(0);
    let mut collected = Box::pin(collected(walk));
    let mut cx = Context::from_waker(Waker::noop());

    assert!(collected.as_mut().poll(&mut cx).is_ready());

    let _ = collected.as_mut().poll(&mut cx);
}

#[test]
#[should_panic(expected = "`Sorted` polled after it finished")]
fn sorted_polled_after_it_finished_panics() {
    let (walk, _) = watched(0);
    let mut sorted = Box::pin(sorted(walk));
    let mut cx = Context::from_waker(Waker::noop());

    assert!(sorted.as_mut().poll(&mut cx).is_ready());

    let _ = sorted.as_mut().poll(&mut cx);
}
