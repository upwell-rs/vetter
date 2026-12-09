//! Collecting a streaming walk, sync violations first or all in position order.
//!
//! Both collectors are plain futures rather than `async fn`s, which would hold the walk twice, as
//! their argument and pinned inside, and so double the size of every collecting walk. Each one
//! drops the walk as soon as it ends, before returning its output.

use std::future::Future;
use std::mem;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use pin_project_lite::pin_project;

use crate::asynchronous::stream::position::{in_position_order, is_check};
use crate::error::{ErrorSet, ValidationError, ValidationErrors};

pin_project! {
    /// Every violation of a walk, the sync ones first; see [`collected`].
    pub struct Collected<S, E: ErrorSet> {
        #[pin]
        walk: Option<S>,
        errors: ValidationErrors<E>,
        first: Option<FirstPass<E>>,
    }
}

/// What [`Collected`] holds until its walk first waits or ends: the sync violations with their
/// keys, and the violations of the checks that finished meanwhile.
type FirstPass<E> = (Vec<(usize, ValidationError<E>)>, ValidationErrors<E>);

pin_project! {
    /// Every violation of a walk, in position order; see [`sorted`].
    pub(crate) struct Sorted<S, E: ErrorSet> {
        #[pin]
        walk: Option<S>,
        found: Vec<(usize, ValidationError<E>)>,
    }
}

/// Every violation of `walk`, a whole walk: the sync ones first, in position order, then each
/// async check's as it finishes. Nothing is allocated unless a violation is found.
///
/// Every sync violation is handed out by the time the walk first waits or ends, as for the
/// stream's `SyncFirst`. Until then each is held with its key, and a check's that finished before
/// is held aside; then the sync ones are sorted into position order once, and the check's come
/// right after the last of them.
pub fn collected<S, E>(walk: S) -> Collected<S, E>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    Collected {
        walk: Some(walk),
        errors: ValidationErrors::new(),
        first: Some((Vec::new(), ValidationErrors::new())),
    }
}

impl<S, E> Future for Collected<S, E>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    type Output = Result<(), ValidationErrors<E>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut this = self.project();
        let mut walk = this
            .walk
            .as_mut()
            .as_pin_mut()
            .expect("`Collected` polled after it finished");

        let waits = loop {
            match walk.as_mut().poll_next(cx) {
                Poll::Ready(Some((key, error))) => match this.first {
                    Some((_, held)) if is_check(key) => held.push(error),
                    Some((sync, _)) => sync.push((key, error)),
                    None => this.errors.push(error),
                },
                Poll::Ready(None) => break false,
                Poll::Pending => break true,
            }
        };

        if let Some((mut sync, held)) = this.first.take() {
            in_position_order(&mut sync);

            for (_, error) in sync {
                this.errors.push(error);
            }

            this.errors.append(held);
        }

        if waits {
            return Poll::Pending;
        }

        this.walk.set(None);

        Poll::Ready(mem::take(this.errors).into_result())
    }
}

/// Every violation of `walk`, in position order whatever order its checks finish in.
///
/// Each unit of a walk takes the next position when it is built, field by field and element by
/// element, so positions rise in declaration order, nested values included. The sort is stable,
/// so the violations of one unit keep the order it found them in. Nothing is allocated unless a
/// violation is found.
pub(crate) fn sorted<S, E>(walk: S) -> Sorted<S, E>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    Sorted {
        walk: Some(walk),
        found: Vec::new(),
    }
}

impl<S, E> Future for Sorted<S, E>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    type Output = Result<(), ValidationErrors<E>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut this = self.project();
        let mut walk = this
            .walk
            .as_mut()
            .as_pin_mut()
            .expect("`Sorted` polled after it finished");
        let mut errors = ValidationErrors::new();

        loop {
            match walk.as_mut().poll_next(cx) {
                Poll::Ready(Some(item)) => this.found.push(item),
                Poll::Ready(None) => break,
                Poll::Pending => return Poll::Pending,
            }
        }

        this.walk.set(None);

        let mut found = mem::take(this.found);

        found.sort_by_key(|(key, _)| *key);

        for (_, error) in found {
            errors.push(error);
        }

        Poll::Ready(errors.into_result())
    }
}
