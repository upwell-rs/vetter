//! The async check of an `Option`'s value, as a plain future.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use pin_project_lite::pin_project;

pin_project! {
    /// The check of an `Option`'s value, or a pass when there is none.
    ///
    /// A plain future rather than an `async move` block, which would hold the check twice, as the
    /// value it captured and as the future it awaits, and so double the size at every level of
    /// nested `Option`s. The check is dropped as soon as it finishes.
    #[project = OptionalProjection]
    pub(crate) enum Optional<F> {
        /// The value's check, still running.
        Running {
            #[pin]
            check: F,
        },
        /// No value, so nothing to check.
        Absent,
        /// The output has been returned.
        Finished,
    }
}

impl<F> Optional<F> {
    /// Runs `check`, or passes without one.
    pub(crate) fn new(check: Option<F>) -> Self {
        match check {
            Some(check) => Self::Running { check },
            None => Self::Absent,
        }
    }
}

impl<F, E> Future for Optional<F>
where
    F: Future<Output = Result<(), E>>,
{
    type Output = Result<(), E>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let output = match self.as_mut().project() {
            OptionalProjection::Running { check } => ready!(check.poll(cx)),
            OptionalProjection::Absent => Ok(()),
            OptionalProjection::Finished => panic!("`Optional` polled after it finished"),
        };

        self.set(Self::Finished);

        Poll::Ready(output)
    }
}

#[cfg(test)]
mod tests;
