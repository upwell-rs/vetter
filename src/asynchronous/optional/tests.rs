//! Tests for the check of an `Option`'s value: its output, and when the check is dropped.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::Waker;

use super::*;

/// A check that stays pending for `delay` polls, waking itself, then returns `Err(delay)` or
/// passes; sets `dropped` when dropped.
struct Check {
    delay: usize,
    fails: bool,
    polls: Arc<AtomicUsize>,
    dropped: Arc<AtomicBool>,
}

impl Drop for Check {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

impl Future for Check {
    type Output = Result<(), &'static str>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.polls.fetch_add(1, Ordering::SeqCst);

        if self.delay > 0 {
            self.delay -= 1;
            cx.waker().wake_by_ref();

            return Poll::Pending;
        }

        match self.fails {
            true => Poll::Ready(Err("failed")),
            false => Poll::Ready(Ok(())),
        }
    }
}

/// A check as [`Check`] describes, its polls and whether it was dropped.
fn check(delay: usize, fails: bool) -> (Check, Arc<AtomicUsize>, Arc<AtomicBool>) {
    let polls = Arc::new(AtomicUsize::new(0));
    let dropped = Arc::new(AtomicBool::new(false));
    let check = Check {
        delay,
        fails,
        polls: Arc::clone(&polls),
        dropped: Arc::clone(&dropped),
    };

    (check, polls, dropped)
}

#[test]
fn an_absent_value_passes_on_the_first_poll() {
    let mut absent = Box::pin(Optional::<Check>::new(None));
    let mut cx = Context::from_waker(Waker::noop());

    assert_eq!(absent.as_mut().poll(&mut cx), Poll::Ready(Ok(())));
}

#[test]
fn the_check_is_dropped_as_it_finishes_and_its_output_returned() {
    let (failing, polls, dropped) = check(2, true);
    let mut optional = Box::pin(Optional::new(Some(failing)));
    let mut cx = Context::from_waker(Waker::noop());

    let waiting = [
        optional.as_mut().poll(&mut cx),
        optional.as_mut().poll(&mut cx),
    ];
    let dropped_while_waiting = dropped.load(Ordering::SeqCst);
    let finished = optional.as_mut().poll(&mut cx);

    assert_eq!(waiting, [Poll::Pending, Poll::Pending]);
    assert!(!dropped_while_waiting);
    assert_eq!(finished, Poll::Ready(Err("failed")));
    assert!(dropped.load(Ordering::SeqCst));
    assert_eq!(polls.load(Ordering::SeqCst), 3);
}

#[test]
fn dropping_it_drops_the_check_still_running() {
    let (passing, _, dropped) = check(5, false);
    let mut optional = Box::pin(Optional::new(Some(passing)));
    let mut cx = Context::from_waker(Waker::noop());

    assert!(optional.as_mut().poll(&mut cx).is_pending());

    drop(optional);

    assert!(dropped.load(Ordering::SeqCst));
}

#[test]
#[should_panic(expected = "`Optional` polled after it finished")]
fn polled_after_it_finished_panics() {
    let mut absent = Box::pin(Optional::<Check>::new(None));
    let mut cx = Context::from_waker(Waker::noop());

    assert!(absent.as_mut().poll(&mut cx).is_ready());

    let _ = absent.as_mut().poll(&mut cx);
}
