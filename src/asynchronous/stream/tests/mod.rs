//! Tests for the stream units, the merges, the sync-first walk and the collectors, driven by
//! checks that stay pending for a set number of polls, until a gate opens, or for ever.

mod collect;
mod merge;
mod sync_first;
mod units;
mod unordered;

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use futures_core::Stream;

use super::*;
use crate::asynchronous::tests::executor;
use crate::error::{Builtin, ErrorKind, Segment, ValidationError, ValidationErrors};

type Found = ValidationErrors<Builtin>;

/// The positions of the checks that were polled, in the order of their first poll.
type Started = Arc<Mutex<Vec<usize>>>;

/// A check at `position` that stays pending for `delay` polls, waking itself, then fails or
/// passes; it notes its first poll in `started`.
struct Delayed {
    position: usize,
    delay: usize,
    fails: bool,
    polled: bool,
    started: Started,
}

impl Future for Delayed {
    type Output = Result<(), Found>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if !self.polled {
            self.polled = true;
            self.started
                .lock()
                .expect("no test panics holding it")
                .push(self.position);
        }

        if self.delay > 0 {
            self.delay -= 1;
            cx.waker().wake_by_ref();

            return Poll::Pending;
        }

        match self.fails {
            true => Err(failure(self.position).into()),
            false => Ok(()),
        }
        .into()
    }
}

fn failure(position: usize) -> ValidationError<Builtin> {
    ValidationError::invalid(ErrorKind::Other, "delayed").at(Segment::Index(position))
}

/// One check per `(delay, fails)` pair, each as a stream of its violations.
fn checks(specs: &[(usize, bool)], started: &Started) -> Vec<Finished<Delayed, Builtin>> {
    specs
        .iter()
        .enumerate()
        .map(|(position, &(delay, fails))| {
            Finished::new(
                position,
                Delayed {
                    position,
                    delay,
                    fails,
                    polled: false,
                    started: Arc::clone(started),
                },
            )
        })
        .collect()
}

/// The position and path of a violation handed out.
type Handed = (usize, Vec<Segment>);

/// Drives `stream` to its end: the position and path of each violation in the order handed out,
/// and the polls of the task that took; see [`drain`](executor::drain). A position is the key a
/// violation carries, halved; see [`key`](super::position::key).
fn drain<S>(stream: S) -> (Vec<Handed>, usize)
where
    S: Stream<Item = (usize, ValidationError<Builtin>)>,
{
    let (found, polls) = executor::drain(stream);
    let handed = found
        .iter()
        .map(|(key, error)| (key >> 1, error.path().segments().cloned().collect()))
        .collect();

    (handed, polls)
}

/// The violations of the checks at `positions`, each under its own index.
fn at(positions: &[usize]) -> Vec<Handed> {
    positions
        .iter()
        .map(|&position| (position, vec![Segment::Index(position)]))
        .collect()
}

fn started(started: &Started) -> Vec<usize> {
    started.lock().expect("no test panics holding it").clone()
}

/// A check that never finishes and never wakes its task, counting its polls.
struct Waiting(Arc<AtomicUsize>);

impl Future for Waiting {
    type Output = Result<(), Found>;

    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.0.fetch_add(1, Ordering::SeqCst);

        Poll::Pending
    }
}

/// A check that fails under `index` once its gate opens, waking the waker of its last poll.
struct Opened {
    index: usize,
    gate: Arc<Gate>,
}

/// Opens an [`Opened`] check.
#[derive(Default)]
struct Gate {
    open: AtomicBool,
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
}

impl Future for Opened {
    type Output = Result<(), Found>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        *self.gate.waker.lock().expect("no test panics holding it") = Some(cx.waker().clone());

        match self.gate.open.load(Ordering::SeqCst) {
            true => Poll::Ready(Err(failure(self.index).into())),
            false => Poll::Pending,
        }
    }
}

/// Polls `stream` once by hand, with a waker that does nothing.
fn poll_once<S: Stream + Unpin>(stream: &mut S) -> Poll<Option<S::Item>> {
    Pin::new(stream).poll_next(&mut Context::from_waker(Waker::noop()))
}

/// The violations of `failed`, each under its own index, as one unit's.
fn failing(failed: &[usize]) -> Found {
    let mut found = Found::new();

    for &index in failed {
        found.push(failure(index));
    }

    found
}

/// The position of the violation `poll` hands out, if any; see [`drain`].
fn position_of(poll: Poll<Option<(usize, ValidationError<Builtin>)>>) -> Poll<Option<usize>> {
    poll.map(|found| found.map(|(key, _)| key >> 1))
}
