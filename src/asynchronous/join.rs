//! Runtime-free joins, written without `unsafe`.
//!
//! A collection joins its elements through [`Slots`]: each element's future is boxed and polled
//! with a waker of its own, so a wakeup re-polls only that future.

use std::convert::Infallible;
use std::future::Future;
use std::ops::ControlFlow;
use std::pin::Pin;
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

#[cfg(test)]
mod tests;
