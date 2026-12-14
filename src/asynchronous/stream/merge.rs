//! Merging streams in the order their items arrive: two siblings of a struct, or the elements of
//! a collection.
//!
//! [`Merge`] polls its left side first, and the side that handed out the last item first while
//! it has more, so a run of ready items does not re-poll a side still waiting. [`Unordered`]
//! first polls every stream in index order, and then only the streams woken since, in the order
//! they were woken; each poll drains a stream until it waits. Neither sorts anything: items come
//! in the order the streams hand them out.
//!
//! Either way a stream is first polled only once every stream before it has been polled, and was
//! waiting or done then, so the units of a walk start, and ask for permits, in position order.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use pin_project_lite::pin_project;

use crate::asynchronous::slots::Slots;

pin_project! {
    /// Two streams at once, each item handed out as soon as either side has one.
    ///
    /// Polled as the module describes. Pinned in place, it allocates nothing: a struct has a
    /// fixed few units, merged two at a time.
    pub struct Merge<A, B> {
        #[pin]
        left: A,
        #[pin]
        right: B,
        left_done: bool,
        right_done: bool,
        right_first: bool,
    }
}

/// The streams of a collection at once, each polled with a waker of its own, so a wakeup
/// re-polls only the stream it belongs to.
///
/// Polled as the module describes. The items a poll drains are queued, and handed out before the
/// next poll of the streams.
///
/// `Unpin` whatever the streams are: each one is boxed and pinned in its slot, and the queue is
/// never pinned, so moving an `Unordered` moves no pinned value.
pub(crate) struct Unordered<S: Stream> {
    slots: Option<Slots<S>>,
    found: VecDeque<S::Item>,
}

impl<S: Stream> Unpin for Unordered<S> {}

impl<A, B> Merge<A, B>
where
    A: Stream,
    B: Stream<Item = A::Item>,
{
    /// Merges `left` and `right`.
    pub fn new(left: A, right: B) -> Self {
        Self {
            left,
            right,
            left_done: false,
            right_done: false,
            right_first: false,
        }
    }
}

impl<A, B> Stream for Merge<A, B>
where
    A: Stream,
    B: Stream<Item = A::Item>,
{
    type Item = A::Item;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut this = self.project();

        if *this.right_first
            && let Some(item) = next(this.right.as_mut(), this.right_done, cx)
        {
            return Poll::Ready(Some(item));
        }

        if let Some(item) = next(this.left, this.left_done, cx) {
            *this.right_first = false;

            return Poll::Ready(Some(item));
        }

        if !*this.right_first
            && let Some(item) = next(this.right, this.right_done, cx)
        {
            *this.right_first = true;

            return Poll::Ready(Some(item));
        }

        *this.right_first = false;

        match *this.left_done && *this.right_done {
            true => Poll::Ready(None),
            false => Poll::Pending,
        }
    }
}

/// The next item of `stream` if it has one ready; marks it `done` when it ends.
fn next<S: Stream>(stream: Pin<&mut S>, done: &mut bool, cx: &mut Context<'_>) -> Option<S::Item> {
    if *done {
        return None;
    }

    match stream.poll_next(cx) {
        Poll::Ready(Some(item)) => Some(item),
        Poll::Ready(None) => {
            *done = true;

            None
        }
        Poll::Pending => None,
    }
}

impl<S: Stream> Unordered<S> {
    /// Merges `streams`; no streams end at once.
    pub(crate) fn new(streams: impl IntoIterator<Item = S>) -> Self {
        Self {
            slots: Slots::new(streams),
            found: VecDeque::new(),
        }
    }
}

impl<S: Stream> Stream for Unordered<S> {
    type Item = S::Item;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();

        if let Some(item) = this.found.pop_front() {
            return Poll::Ready(Some(item));
        }

        let Some(slots) = &mut this.slots else {
            return Poll::Ready(None);
        };
        let found = &mut this.found;
        let ControlFlow::<Infallible>::Continue(()) = slots.poll_woken(cx, |mut stream, cx| {
            loop {
                match stream.as_mut().poll_next(cx) {
                    Poll::Ready(Some(item)) => found.push_back(item),
                    Poll::Ready(None) => return ControlFlow::Continue(Poll::Ready(())),
                    Poll::Pending => return ControlFlow::Continue(Poll::Pending),
                }
            }
        });

        if let Some(item) = found.pop_front() {
            return Poll::Ready(Some(item));
        }

        if !slots.is_done() {
            return Poll::Pending;
        }

        this.slots = None;

        Poll::Ready(None)
    }
}
