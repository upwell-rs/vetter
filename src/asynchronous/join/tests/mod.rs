//! Tests for the joins, and for the collecting walk that replaced the collecting joins, driven by
//! futures that stay pending for a set number of polls or until a gate opens.

mod drops;
mod order;
mod wakeups;

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};

use super::*;
use crate::asynchronous::stream::{Finished, Unordered, collected};
use crate::asynchronous::tests::executor::count_polls;
use crate::error::{Builtin, ErrorKind, Segment, ValidationErrors};

type Error = ValidationError<Builtin>;
type Errors = ValidationErrors<Builtin>;

/// A check that stays pending for `delay` polls, then fails at `index` or passes; counts
/// itself in `dropped` when dropped.
struct Delayed {
    delay: usize,
    fails_at: Option<usize>,
    dropped: Arc<AtomicUsize>,
}

impl Drop for Delayed {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

impl Future for Delayed {
    type Output = Result<(), Error>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if self.delay > 0 {
            self.delay -= 1;
            cx.waker().wake_by_ref();

            return Poll::Pending;
        }

        Poll::Ready(match self.fails_at {
            Some(index) => Err(failure(index)),
            None => Ok(()),
        })
    }
}

fn failure(index: usize) -> Error {
    ValidationError::invalid(ErrorKind::Other, "delayed").at(Segment::Index(index))
}

/// One check per `(delay, fails)` pair, failing under its own index.
fn checks(specs: &[(usize, bool)], dropped: &Arc<AtomicUsize>) -> Vec<Delayed> {
    specs
        .iter()
        .enumerate()
        .map(|(index, &(delay, fails))| Delayed {
            delay,
            fails_at: fails.then_some(index),
            dropped: Arc::clone(dropped),
        })
        .collect()
}

fn index_of(error: &Error) -> Vec<Segment> {
    error.path().segments().cloned().collect()
}

/// A check that stays pending until its gate opens, keeping the waker of its last poll.
struct Gated(Arc<Gate>);

/// Opens a [`Gated`] check and counts its polls.
///
/// A poll stores its waker before it looks at the gate, and opening sets the gate before it
/// takes the waker, so a gate opened from another thread during a poll is never missed.
#[derive(Default)]
struct Gate {
    open: AtomicBool,
    polls: AtomicUsize,
    waker: Mutex<Option<Waker>>,
}

impl Gate {
    fn open(&self) {
        self.open.store(true, Ordering::SeqCst);

        let waker = self.waker.lock().expect("no test panics holding it").take();

        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn polls(&self) -> usize {
        self.polls.load(Ordering::SeqCst)
    }
}

impl Future for Gated {
    type Output = Result<(), Error>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let gate = &self.0;
        let waker = cx.waker().clone();

        gate.polls.fetch_add(1, Ordering::SeqCst);
        *gate.waker.lock().expect("no test panics holding it") = Some(waker);

        if gate.open.load(Ordering::SeqCst) {
            return Poll::Ready(Ok(()));
        }

        Poll::Pending
    }
}

async fn collecting_gated(check: Gated) -> Result<(), Errors> {
    check.await.map_err(Errors::from)
}

/// The collecting walk over `checks`, as a collection runs it: one unit per check at its own
/// position, merged and collected in completion order.
fn collect_all<F>(checks: impl IntoIterator<Item = F>) -> impl Future<Output = Result<(), Errors>>
where
    F: Future<Output = Result<(), Errors>>,
{
    let units = checks
        .into_iter()
        .enumerate()
        .map(|(position, check)| Finished::new(position, check));

    collected(Unordered::new(units))
}

/// A task's waker, counting its wakeups.
#[derive(Default)]
struct Task(AtomicUsize);

impl Task {
    fn wakeups(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Wake for Task {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}
