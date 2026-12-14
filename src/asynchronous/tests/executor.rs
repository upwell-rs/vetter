//! The unit tests' executor: runs a future on the current thread and re-polls it only when woken.
//!
//! A future that stays pending without arranging a wakeup fails the test instead of passing by
//! being polled again, so a lost wakeup shows.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use futures_core::Stream;

/// How long a pending future may go without a wakeup before the test fails.
const STALL: Duration = Duration::from_secs(10);

/// Wakes the thread running a future by unparking it.
struct Unpark {
    thread: Thread,
    woken: AtomicBool,
}

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.woken.store(true, Ordering::Release);
        self.thread.unpark();
    }
}

/// Runs `future` to completion; returns its output and how many polls that took.
///
/// # Panics
///
/// When the future stays pending and nothing wakes it for [`STALL`].
pub(crate) fn count_polls<F: Future>(future: F) -> (F::Output, usize) {
    let unpark = Arc::new(Unpark {
        thread: thread::current(),
        woken: AtomicBool::new(false),
    });
    let waker = Waker::from(Arc::clone(&unpark));
    let mut cx = Context::from_waker(&waker);
    let mut future = pin!(future);
    let mut polls = 0;

    loop {
        polls += 1;

        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return (output, polls);
        }

        park(&unpark);
    }
}

/// Runs `future` to completion and returns its output; see [`count_polls`].
pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    count_polls(future).0
}

/// Drives `stream` to its end on [`count_polls`]; returns its items in order and the polls of the
/// task that took.
///
/// The task polls the stream again after each item, within the same poll of the task, so a part
/// of the stream that woke itself can be polled more than once per poll of the task.
pub(crate) fn drain<S: Stream>(stream: S) -> (Vec<S::Item>, usize) {
    let mut stream = pin!(stream);
    let mut items = Vec::new();

    let ((), polls) = count_polls(poll_fn(|cx| {
        loop {
            match stream.as_mut().poll_next(cx) {
                Poll::Ready(Some(item)) => items.push(item),
                Poll::Ready(None) => return Poll::Ready(()),
                Poll::Pending => return Poll::Pending,
            }
        }
    }));

    (items, polls)
}

/// Fails to compile unless `T` is `Send`.
pub(crate) fn assert_send<T: Send>(_: &T) {}

/// Parks until `unpark` is woken, then clears the wakeup.
fn park(unpark: &Unpark) {
    let deadline = Instant::now() + STALL;

    while !unpark.woken.swap(false, Ordering::Acquire) {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            panic!("the future stayed pending and nothing woke it within {STALL:?}");
        };

        thread::park_timeout(left);
    }
}
