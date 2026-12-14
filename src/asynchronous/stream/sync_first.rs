//! A whole walk's violations with the sync ones first.
//!
//! Every sync violation of a walk is known before it is first polled, and has been handed out by
//! the time the walk first waits or ends: a merge waits only once each of its streams waits or
//! has ended, and a sync unit never waits. Until then each is held with its key, and a check's
//! that finished before is held aside; then the sync ones are sorted into position order once, as
//! `validate_all_in` finds them, and the check's come right after the last of them.

use std::collections::VecDeque;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use pin_project_lite::pin_project;

use crate::asynchronous::stream::position::{in_position_order, is_check};
use crate::error::{ErrorSet, ValidationError};

pin_project! {
    /// A walk whose sync violations come first, in position order; otherwise in the order the
    /// walk hands them out.
    pub(crate) struct SyncFirst<S, E: ErrorSet> {
        #[pin]
        walk: S,
        sync: VecDeque<(usize, ValidationError<E>)>,
        held: VecDeque<(usize, ValidationError<E>)>,
        pass: Pass,
    }
}

/// How far a [`SyncFirst`] walk has got.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// Not yet waited: every violation is held back.
    First,
    /// Waited at least once: each violation passes as it comes, after the ones held back.
    Rest,
    /// Ended: only the violations held back are left.
    Ended,
}

impl<S, E> SyncFirst<S, E>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    /// The violations of `walk`, a whole walk, with the sync ones first.
    pub(crate) fn new(walk: S) -> Self {
        Self {
            walk,
            sync: VecDeque::new(),
            held: VecDeque::new(),
            pass: Pass::First,
        }
    }
}

impl<S, E> Stream for SyncFirst<S, E>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    type Item = (usize, ValidationError<E>);

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut this = self.project();

        if *this.pass == Pass::First {
            let waits = loop {
                match this.walk.as_mut().poll_next(cx) {
                    Poll::Ready(Some(found)) if is_check(found.0) => this.held.push_back(found),
                    Poll::Ready(Some(found)) => this.sync.push_back(found),
                    Poll::Ready(None) => break false,
                    Poll::Pending => break true,
                }
            };

            *this.pass = match waits {
                true => Pass::Rest,
                false => Pass::Ended,
            };
            in_position_order(this.sync.make_contiguous());

            if waits && this.sync.is_empty() && this.held.is_empty() {
                return Poll::Pending;
            }
        }

        if let Some(found) = this.sync.pop_front().or_else(|| this.held.pop_front()) {
            return Poll::Ready(Some(found));
        }

        match this.pass {
            Pass::Ended => Poll::Ready(None),
            _ => this.walk.poll_next(cx),
        }
    }
}
