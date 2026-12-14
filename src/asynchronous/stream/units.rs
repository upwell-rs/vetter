//! The units of a streaming walk: violations already found, an async check's once it finishes,
//! a nested value's stream or the violations found without it, and a stream rewritten as it
//! passes.
//!
//! Every violation travels with the key of the unit that found it: its position, marked as a sync
//! unit's or an async check's.

use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::vec::IntoIter;

use futures_core::Stream;
use pin_project_lite::pin_project;

use crate::asynchronous::stream::position::key;
use crate::error::{ErrorSet, ValidationError, ValidationErrors};

pin_project! {
    /// Violations already found, such as a sync check's, handed out in order without waiting,
    /// each with the unit's key.
    pub struct Errors<E: ErrorSet> {
        key: usize,
        errors: IntoIter<ValidationError<E>>,
    }
}

pin_project! {
    /// An async check's violations, in the order it found them, once its future finishes.
    #[project = FinishedProjection]
    pub enum Finished<F, E: ErrorSet> {
        /// The check is still running.
        Running {
            #[pin]
            future: F,
            key: usize,
        },
        /// The check finished; its violations are handed out.
        Done {
            errors: Errors<E>,
        },
    }
}

pin_project! {
    /// A nested value's stream, or the violations found without one: those of a value whose own
    /// checks failed, walked by its sync rules alone, or none for an absent value.
    #[project = GatedProjection]
    pub enum Gated<S, E: ErrorSet> {
        /// The value's stream.
        Open {
            #[pin]
            stream: S,
        },
        /// The violations found without a stream.
        Closed {
            errors: Errors<E>,
        },
    }
}

pin_project! {
    /// A stream whose items `lift` rewrites as they pass, as a nested value's violations are
    /// lifted into its parent's error set and prefixed with its segment.
    pub struct Lifted<S, F> {
        #[pin]
        stream: S,
        lift: F,
    }
}

impl<E: ErrorSet> Errors<E> {
    /// Hands out `errors` in order, as a sync unit's at `position`.
    pub fn new(position: usize, errors: ValidationErrors<E>) -> Self {
        Self::keyed(key(position, false), errors)
    }

    /// Hands out `errors` in order, under `key`.
    fn keyed(key: usize, errors: ValidationErrors<E>) -> Self {
        Self {
            key,
            errors: errors.into_iter(),
        }
    }
}

impl<E: ErrorSet> Stream for Errors<E> {
    type Item = (usize, ValidationError<E>);

    fn poll_next(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.project();
        let key = *this.key;

        Poll::Ready(this.errors.next().map(|error| (key, error)))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.errors.size_hint()
    }
}

impl<F, E> Finished<F, E>
where
    F: Future<Output = Result<(), ValidationErrors<E>>>,
    E: ErrorSet,
{
    /// The violations of `check` once it finishes, at `position`.
    pub fn new(position: usize, check: F) -> Self {
        Self::Running {
            future: check,
            key: key(position, true),
        }
    }
}

impl<F, E> Stream for Finished<F, E>
where
    F: Future<Output = Result<(), ValidationErrors<E>>>,
    E: ErrorSet,
{
    type Item = (usize, ValidationError<E>);

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        loop {
            match self.as_mut().project() {
                FinishedProjection::Running { future, key } => {
                    let key = *key;
                    let errors = ready!(future.poll(cx)).err().unwrap_or_default();

                    self.set(Self::Done {
                        errors: Errors::keyed(key, errors),
                    });
                }
                FinishedProjection::Done { errors } => return Pin::new(errors).poll_next(cx),
            }
        }
    }
}

impl<S, E> Gated<S, E>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    /// The value's stream.
    pub fn open(stream: S) -> Self {
        Self::Open { stream }
    }

    /// The violations found without a stream, at `position`.
    pub fn closed(position: usize, errors: ValidationErrors<E>) -> Self {
        Self::Closed {
            errors: Errors::new(position, errors),
        }
    }
}

impl<S, E> Stream for Gated<S, E>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    type Item = (usize, ValidationError<E>);

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.project() {
            GatedProjection::Open { stream } => stream.poll_next(cx),
            GatedProjection::Closed { errors } => Pin::new(errors).poll_next(cx),
        }
    }
}

impl<S, F> Lifted<S, F> {
    /// `stream`, each item rewritten by `lift`.
    pub fn new(stream: S, lift: F) -> Self {
        Self { stream, lift }
    }
}

impl<S, F, T> Stream for Lifted<S, F>
where
    S: Stream,
    F: FnMut(S::Item) -> T,
{
    type Item = T;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.project();

        this.stream.poll_next(cx).map(|found| found.map(this.lift))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.stream.size_hint()
    }
}
