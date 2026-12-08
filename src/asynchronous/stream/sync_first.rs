//! A whole walk's violations with the sync ones first.
//!
//! Every sync violation of a walk is known before it is first polled, and has been handed out by
//! the time the walk first waits or ends: a merge waits only once each of its streams waits or
//! has ended, and a sync unit never waits. A check that finishes before the walk first waits is
//! held back until then, and comes right after the last sync violation.

use std::collections::VecDeque;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use pin_project_lite::pin_project;

use crate::asynchronous::stream::position::is_check;
use crate::error::{ErrorSet, ValidationError};

pin_project! {
    /// A walk whose sync violations come before any async check's; otherwise in the order the
    /// walk hands them out.
    pub(crate) struct SyncFirst<S, E: ErrorSet> {
        #[pin]
        walk: S,
        held: VecDeque<(usize, ValidationError<E>)>,
        pass: Pass,
    }
}

/// How far a [`SyncFirst`] walk has got.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// Not yet waited: an async check's violations are held back.
    First,
    /// Waited at least once: each violation passes as it comes.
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

        while *this.pass == Pass::First {
            match this.walk.as_mut().poll_next(cx) {
                Poll::Ready(Some(found)) if is_check(found.0) => this.held.push_back(found),
                Poll::Ready(Some(found)) => return Poll::Ready(Some(found)),
                Poll::Ready(None) => *this.pass = Pass::Ended,
                Poll::Pending if this.held.is_empty() => {
                    *this.pass = Pass::Rest;

                    return Poll::Pending;
                }
                Poll::Pending => *this.pass = Pass::Rest,
            }
        }

        if let Some(found) = this.held.pop_front() {
            return Poll::Ready(Some(found));
        }

        match this.pass {
            Pass::Ended => Poll::Ready(None),
            _ => this.walk.poll_next(cx),
        }
    }
}
