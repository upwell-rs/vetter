//! Runtime-free joins, written without `unsafe`.
//!
//! A collection joins its elements through [`Slots`]: each element's future is boxed and polled
//! with a waker of its own, so a wakeup re-polls only that future. Siblings of a struct join two
//! at a time with stack pinning, which allocates nothing and re-polls both sides on each wake: a
//! struct has a fixed few fields.

use std::convert::Infallible;
use std::future::{Future, poll_fn};
use std::ops::ControlFlow;
use std::pin::{Pin, pin};
use std::task::{Context, Poll};

use crate::asynchronous::slots::Slots;
use crate::error::{ErrorSet, ValidationError, ValidationErrors};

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
            let flow = slots.poll_woken(cx, |_, output| match output {
                Ok(()) => ControlFlow::Continue(()),
                Err(error) => ControlFlow::Break(error),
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

/// Runs every future at once and collects every failure, in slot order rather than the order
/// the futures finish in.
pub(crate) struct All<F, E: ErrorSet> {
    slots: Option<Slots<F>>,
    failed: Vec<(usize, ValidationErrors<E>)>,
}

impl<F: Future, E: ErrorSet> All<F, E> {
    /// Joins `futures`; no futures pass at once.
    pub(crate) fn new(futures: impl IntoIterator<Item = F>) -> Self {
        Self {
            slots: Slots::new(futures),
            failed: Vec::new(),
        }
    }
}

impl<F, E> Future for All<F, E>
where
    F: Future<Output = Result<(), ValidationErrors<E>>>,
    E: ErrorSet,
{
    type Output = Result<(), ValidationErrors<E>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();

        if let Some(slots) = &mut this.slots {
            let failed = &mut this.failed;
            let ControlFlow::Continue(()) = slots.poll_woken(cx, |position, result| {
                if let Err(errors) = result {
                    failed.push((position, errors));
                }

                ControlFlow::<Infallible>::Continue(())
            });

            if !slots.is_done() {
                return Poll::Pending;
            }
        }

        this.slots = None;
        this.failed.sort_unstable_by_key(|(position, _)| *position);

        let mut errors = ValidationErrors::new();

        for (_, found) in this.failed.drain(..) {
            errors.append(found);
        }

        Poll::Ready(errors.into_result())
    }
}

/// Runs two checks at once; the first failure to finish wins and drops the other.
pub async fn first2<A, B, E>(left: A, right: B) -> Result<(), ValidationError<E>>
where
    A: Future<Output = Result<(), ValidationError<E>>>,
    B: Future<Output = Result<(), ValidationError<E>>>,
    E: ErrorSet,
{
    let (left, right) = both(left, right, Result::is_err).await;

    match (left, right) {
        (Some(Err(error)), _) | (_, Some(Err(error))) => Err(error),
        _ => Ok(()),
    }
}

/// Runs two collecting checks at once; the left one's failures come first.
pub async fn all2<A, B, E>(left: A, right: B) -> Result<(), ValidationErrors<E>>
where
    A: Future<Output = Result<(), ValidationErrors<E>>>,
    B: Future<Output = Result<(), ValidationErrors<E>>>,
    E: ErrorSet,
{
    let (left, right) = both(left, right, |_| false).await;
    let mut errors = ValidationErrors::new();

    for found in [left, right].into_iter().flatten() {
        if let Err(found) = found {
            errors.append(found);
        }
    }

    errors.into_result()
}

/// Polls both futures until both are done, or until one's output satisfies `stop`.
async fn both<T>(
    left: impl Future<Output = T>,
    right: impl Future<Output = T>,
    stop: impl Fn(&T) -> bool,
) -> (Option<T>, Option<T>) {
    let mut left = pin!(left);
    let mut right = pin!(right);
    let mut outputs = (None, None);

    poll_fn(|cx| {
        if outputs.0.is_none()
            && let Poll::Ready(output) = left.as_mut().poll(cx)
        {
            let done = stop(&output);

            outputs.0 = Some(output);

            if done {
                return Poll::Ready(());
            }
        }

        if outputs.1.is_none()
            && let Poll::Ready(output) = right.as_mut().poll(cx)
        {
            let done = stop(&output);

            outputs.1 = Some(output);

            if done {
                return Poll::Ready(());
            }
        }

        if outputs.0.is_some() && outputs.1.is_some() {
            return Poll::Ready(());
        }

        Poll::Pending
    })
    .await;

    outputs
}

#[cfg(test)]
mod tests;
