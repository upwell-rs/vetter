//! Tests for the limit: slots, arrival order, dropped and woken waiters, a replaced waker, a
//! waker that panics when dropped, and real threads contending for a few slots.

use std::panic;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Wake;
use std::thread;

use super::*;
use crate::asynchronous::tests::executor::block_on;

/// A waker counting its wakeups.
#[derive(Default)]
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A queued permit request and the wakeups it got.
struct Waiting<F> {
    future: Pin<Box<F>>,
    count: Arc<Count>,
}

impl<F: Future> Waiting<F> {
    fn new(future: F) -> Self {
        Self {
            future: Box::pin(future),
            count: Arc::default(),
        }
    }

    fn poll(&mut self) -> Poll<F::Output> {
        let count = Arc::clone(&self.count);

        self.poll_with(&count)
    }

    /// Polls with a waker counting into `count` instead of its own.
    fn poll_with(&mut self, count: &Arc<Count>) -> Poll<F::Output> {
        let waker = Waker::from(Arc::clone(count));

        self.future.as_mut().poll(&mut Context::from_waker(&waker))
    }

    fn wakeups(&self) -> usize {
        self.count.0.load(Ordering::SeqCst)
    }
}

/// A waker that panics when its last handle is dropped, standing in for any waker code. The
/// tests replace or remove it before a slot frees up, so waking it is a bug too.
struct PanicsOnDrop;

impl Wake for PanicsOnDrop {
    fn wake(self: Arc<Self>) {
        panic!("a replaced or removed waiter was woken");
    }
}

impl Drop for PanicsOnDrop {
    fn drop(&mut self) {
        panic!("waker dropped");
    }
}

fn limit(slots: usize) -> Limit {
    Limit::new(NonZeroUsize::new(slots).expect("tests use a non-zero limit"))
}

fn available(limit: &Limit) -> (usize, usize) {
    let state = limit.lock();

    (state.available, state.waiting.len())
}

#[test]
fn never_hands_out_more_slots_than_it_has() {
    let limit = limit(2);
    let mut first = Waiting::new(limit.permit());
    let mut second = Waiting::new(limit.permit());
    let mut third = Waiting::new(limit.permit());

    let first = first.poll();
    let second = second.poll();

    assert!(first.is_ready() && second.is_ready());
    assert!(third.poll().is_pending());
    assert_eq!(available(&limit), (0, 1));

    drop(first);

    assert_eq!(third.wakeups(), 1);

    let third = third.poll();

    assert_eq!(available(&limit), (0, 0));
    assert!(third.is_ready());
}

#[test]
fn wakes_waiters_in_arrival_order() {
    let limit = limit(1);
    let mut held = Waiting::new(limit.permit());
    let mut early = Waiting::new(limit.permit());
    let mut late = Waiting::new(limit.permit());

    let held = held.poll();

    assert!(early.poll().is_pending() && late.poll().is_pending());

    drop(held);

    assert_eq!((early.wakeups(), late.wakeups()), (1, 0));
    assert!(late.poll().is_pending());

    let early = early.poll();

    assert!(early.is_ready());

    drop(early);

    assert_eq!(late.wakeups(), 1);
    assert!(late.poll().is_ready());
}

#[test]
fn a_newcomer_queues_behind_a_woken_waiter() {
    let limit = limit(1);
    let mut held = Waiting::new(limit.permit());
    let mut queued = Waiting::new(limit.permit());
    let mut newcomer = Waiting::new(limit.permit());

    let held = held.poll();

    assert!(queued.poll().is_pending());

    drop(held);

    assert!(newcomer.poll().is_pending());
    assert!(queued.poll().is_ready());
}

#[test]
fn a_waiter_dropped_before_its_turn_takes_no_slot() {
    let limit = limit(1);
    let mut held = Waiting::new(limit.permit());
    let mut dropped = Waiting::new(limit.permit());
    let mut next = Waiting::new(limit.permit());

    let held = held.poll();

    assert!(dropped.poll().is_pending() && next.poll().is_pending());

    drop(dropped);

    assert_eq!(available(&limit), (0, 1));

    drop(held);

    assert_eq!(next.wakeups(), 1);

    let next = next.poll();

    assert!(next.is_ready());
    assert_eq!(available(&limit), (0, 0));
}

#[test]
fn a_woken_waiter_dropped_unpolled_passes_the_wakeup_on() {
    let limit = limit(1);
    let mut held = Waiting::new(limit.permit());
    let mut woken = Waiting::new(limit.permit());
    let mut next = Waiting::new(limit.permit());

    let held = held.poll();

    assert!(woken.poll().is_pending() && next.poll().is_pending());

    drop(held);

    assert_eq!((woken.wakeups(), next.wakeups()), (1, 0));

    drop(woken);

    assert_eq!(next.wakeups(), 1);

    let next = next.poll();

    assert!(next.is_ready());

    drop(next);

    assert_eq!(available(&limit), (1, 0));
}

#[test]
fn unbounded_never_waits() {
    let mut permits: Vec<_> = (0..1000)
        .map(|_| Waiting::new(Unbounded.permit()))
        .collect();

    assert!(permits.iter_mut().all(|permit| permit.poll().is_ready()));
}

#[test]
fn the_default_limit_has_the_default_slots() {
    assert_eq!(available(&Limit::default()), (DEFAULT_ASYNC_LIMIT.get(), 0));
}

#[test]
fn a_waiter_polled_by_another_task_wakes_that_task() {
    let limit = limit(1);
    let mut held = Waiting::new(limit.permit());
    let mut moved = Waiting::new(limit.permit());
    let other = Arc::new(Count::default());

    let held = held.poll();

    assert!(moved.poll().is_pending());
    assert!(moved.poll_with(&other).is_pending());

    drop(held);

    assert_eq!((moved.wakeups(), other.0.load(Ordering::SeqCst)), (0, 1));
    assert!(moved.poll_with(&other).is_ready());
}

#[test]
fn threads_contending_for_a_few_slots_never_exceed_them() {
    const THREADS: usize = 8;
    const ROUNDS: usize = 200;

    let limit = limit(3);
    let in_flight = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);

    thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                for round in 0..ROUNDS {
                    if round % 3 == 0 {
                        let mut abandoned = Waiting::new(limit.permit());

                        drop(abandoned.poll());
                    }

                    block_on(async {
                        let _slot = limit.permit().await;
                        let now = in_flight.fetch_add(1, Ordering::SeqCst) + 1;

                        peak.fetch_max(now, Ordering::SeqCst);
                        thread::yield_now();
                        in_flight.fetch_sub(1, Ordering::SeqCst);
                    });
                    done.fetch_add(1, Ordering::SeqCst);
                }
            });
        }
    });

    assert_eq!(done.load(Ordering::SeqCst), THREADS * ROUNDS);
    assert!((1..=3).contains(&peak.load(Ordering::SeqCst)));
    assert_eq!(available(&limit), (3, 0));
}

#[test]
fn waker_code_never_runs_under_the_lock() {
    let limit = limit(1);
    let mut held = Waiting::new(limit.permit());
    let mut replaced = Waiting::new(limit.permit());
    let mut removed = Waiting::new(limit.permit());
    let mut next = Waiting::new(limit.permit());

    let held = held.poll();

    for waiting in [&mut replaced, &mut removed] {
        let waker = Waker::from(Arc::new(PanicsOnDrop));
        let polled = waiting
            .future
            .as_mut()
            .poll(&mut Context::from_waker(&waker));

        assert!(polled.is_pending());
    }

    assert!(next.poll().is_pending());

    let replacing = panic::catch_unwind(AssertUnwindSafe(|| replaced.poll()));
    let dropping = panic::catch_unwind(AssertUnwindSafe(|| drop(removed)));

    assert!(replacing.is_err() && dropping.is_err());
    assert!(!limit.state.is_poisoned());
    assert_eq!(available(&limit), (0, 2));

    drop(held);

    assert_eq!(replaced.wakeups(), 1);

    let replaced = replaced.poll();

    assert!(replaced.is_ready());
    assert_eq!(available(&limit), (0, 1));
}
