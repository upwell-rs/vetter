//! Runtime-free fail-fast joins, written without `unsafe`; the collecting walks merge streams
//! instead (`stream`).
//!
//! A collection joins its elements through [`Slots`]: each element's future is boxed and polled
//! with a waker of its own, so a wakeup re-polls only that future. Siblings of a struct join two
//! at a time through [`First2`], pinned in place, which allocates nothing and re-polls both sides
//! on each wake: a struct has a fixed few fields.

use std::future::Future;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::task::{Context, Poll};

use pin_project_lite::pin_project;

use crate::asynchronous::slots::Slots;
use crate::error::{ErrorSet, ValidationError};

/// Runs every future at once and returns the first failure to finish, dropping the rest.
pub(crate) struct First<F> {
    slots: Option<Slots<F>>,
}

impl<F: Future> First<F> {
    /// Joins `futures`; no futures pass at once.
    pub(crate) fn new(futures: impl IntoIterator<Item = F>) -> Self {
        Self {
            slots: Slots::new(futures),
        }
    }
}

impl<F, E> Future for First<F>
where
    F: Future<Output = Result<(), ValidationError<E>>>,
    E: ErrorSet,
{
    type Output = Result<(), ValidationError<E>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();

        if let Some(slots) = &mut this.slots {
            let flow = slots.poll_woken(cx, |future, cx| match future.poll(cx) {
                Poll::Pending => ControlFlow::Continue(Poll::Pending),
                Poll::Ready(Ok(())) => ControlFlow::Continue(Poll::Ready(())),
                Poll::Ready(Err(error)) => ControlFlow::Break(error),
            });

            if let ControlFlow::Break(error) = flow {
                this.slots = None;

                return Poll::Ready(Err(error));
            }

            if !slots.is_done() {
                return Poll::Pending;
            }
        }

        this.slots = None;

        Poll::Ready(Ok(()))
    }
}

pin_project! {
    /// Two checks at once; the first failure to finish wins and drops the other.
    ///
    /// Each poll polls the left check, then the right, skipping one that has passed. A plain
    /// struct rather than an `async fn`, so a chain of them is as large as its checks together:
    /// an `async fn` keeps its arguments beside the join it awaits, which keeps them again, so
    /// the size multiplies at every link of the chain.
    ///
    /// Both checks are dropped, the right one first, before it returns its output, or when it is
    /// dropped once polled; never polled, it drops them in order. That is the order of the
    /// `async fn` it replaced, which `polled` and the `PinnedDrop` keep, so validators whose drop
    /// does something, such as cancelling a call or returning a permit, see the same order;
    /// `join/tests/drops.rs` pins it.
    pub struct First2<A, B> {
        #[pin]
        left: Option<A>,
        #[pin]
        right: Option<B>,
        left_passed: bool,
        right_passed: bool,
        polled: bool,
    }

    impl<A, B> PinnedDrop for First2<A, B> {
        fn drop(this: Pin<&mut Self>) {
            let mut this = this.project();

            if *this.polled {
                this.right.set(None);
                this.left.set(None);
            }
        }
    }
}

/// Runs two checks at once; the first failure to finish wins and drops the other.
pub fn first2<A, B, E>(left: A, right: B) -> First2<A, B>
where
    A: Future<Output = Result<(), ValidationError<E>>>,
    B: Future<Output = Result<(), ValidationError<E>>>,
    E: ErrorSet,
{
    First2 {
        left: Some(left),
        right: Some(right),
        left_passed: false,
        right_passed: false,
        polled: false,
    }
}

impl<A, B, E> Future for First2<A, B>
where
    A: Future<Output = Result<(), ValidationError<E>>>,
    B: Future<Output = Result<(), ValidationError<E>>>,
    E: ErrorSet,
{
    type Output = Result<(), ValidationError<E>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut this = self.project();

        assert!(
            this.left.is_some() || this.right.is_some(),
            "`First2` polled after it finished"
        );

        *this.polled = true;

        let failed = match failure(this.left.as_mut(), this.left_passed, cx) {
            Some(error) => Some(error),
            None => failure(this.right.as_mut(), this.right_passed, cx),
        };

        if failed.is_none() && !(*this.left_passed && *this.right_passed) {
            return Poll::Pending;
        }

        this.right.set(None);
        this.left.set(None);

        Poll::Ready(failed.map_or(Ok(()), Err))
    }
}

/// Polls `check` unless it has `passed`: its failure if it fails now; marks it `passed` when it
/// passes.
fn failure<F, E>(
    check: Pin<&mut Option<F>>,
    passed: &mut bool,
    cx: &mut Context<'_>,
) -> Option<ValidationError<E>>
where
    F: Future<Output = Result<(), ValidationError<E>>>,
    E: ErrorSet,
{
    if *passed {
        return None;
    }

    let check = check
        .as_pin_mut()
        .expect("a running join holds both checks");

    match check.poll(cx) {
        Poll::Ready(Ok(())) => {
            *passed = true;

            None
        }
        Poll::Ready(Err(error)) => Some(error),
        Poll::Pending => None,
    }
}

#[cfg(test)]
mod tests;
