//! Collecting a streaming walk, sync violations first or all in position order.

use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::task::Poll;

use futures_core::Stream;

use crate::asynchronous::stream::position::is_check;
use crate::error::{ErrorSet, ValidationError, ValidationErrors};

/// Every violation of `walk`, a whole walk: the sync ones first, in position order, then each
/// async check's as it finishes. Nothing is allocated unless a violation is found.
///
/// Every sync violation is handed out by the time the walk first waits or ends, as for the
/// stream's `SyncFirst`. A check that finishes before then is held aside, and comes right after
/// the last sync violation.
pub async fn collected<S, E>(walk: S) -> Result<(), ValidationErrors<E>>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    let mut walk = pin!(walk);
    let mut errors = ValidationErrors::new();
    let mut held = Some(ValidationErrors::new());

    poll_fn(|cx| {
        loop {
            let waits = match walk.as_mut().poll_next(cx) {
                Poll::Ready(Some((key, error))) => {
                    match &mut held {
                        Some(held) if is_check(key) => held.push(error),
                        _ => errors.push(error),
                    }

                    continue;
                }
                Poll::Ready(None) => false,
                Poll::Pending => true,
            };

            if let Some(held) = held.take() {
                errors.append(held);
            }

            return match waits {
                true => Poll::Pending,
                false => Poll::Ready(()),
            };
        }
    })
    .await;

    errors.into_result()
}

/// Every violation of `walk`, in position order whatever order its checks finish in.
///
/// Each unit of a walk takes the next position when it is built, field by field and element by
/// element, so positions rise in declaration order, nested values included. The sort is stable,
/// so the violations of one unit keep the order it found them in. Nothing is allocated unless a
/// violation is found.
pub(crate) async fn sorted<S, E>(walk: S) -> Result<(), ValidationErrors<E>>
where
    S: Stream<Item = (usize, ValidationError<E>)>,
    E: ErrorSet,
{
    let mut found = Vec::new();
    let mut errors = ValidationErrors::new();

    drained(pin!(walk), |item| found.push(item)).await;
    found.sort_by_key(|(key, _)| *key);

    for (_, error) in found {
        errors.push(error);
    }

    errors.into_result()
}

/// Hands every item of `stream` to `found` until it ends; pinned by the caller, so the stream is
/// not moved into this future.
async fn drained<S: Stream>(mut stream: Pin<&mut S>, mut found: impl FnMut(S::Item)) {
    poll_fn(|cx| {
        loop {
            match stream.as_mut().poll_next(cx) {
                Poll::Ready(Some(item)) => found(item),
                Poll::Ready(None) => return Poll::Ready(()),
                Poll::Pending => return Poll::Pending,
            }
        }
    })
    .await;
}
