//! Async support for the derive: the join helpers, the stream units and the `async_using`
//! runner.

use crate::asynchronous::stream::{Errors, Finished, Gated, Lifted, Merge};
use crate::asynchronous::{AsyncValidator, Permits};
use crate::error::{ErrorSet, Segment, ValidationError, ValidationErrors};
use crate::resolve::{Cause, ResolveError};

use super::using::{failure, unresolved};

pub use crate::asynchronous::join::first2;
pub use crate::asynchronous::stream::{Position, collected};
pub use futures_core::Stream;

/// A sync unit of a streaming walk, at the next position: violations already found.
pub fn errors<E: ErrorSet>(position: &mut Position, found: ValidationErrors<E>) -> Errors<E> {
    Errors::new(position.take(), found)
}

/// An async unit of a streaming walk, at the next position: the violations of `check` once it
/// finishes.
pub fn finished<F, E>(position: &mut Position, check: F) -> Finished<F, E>
where
    F: Future<Output = Result<(), ValidationErrors<E>>>,
    E: ErrorSet,
{
    Finished::new(position.take(), check)
}

/// A nested field of a streaming walk, each violation lifted into the parent's error set by
/// `lift`.
///
/// `walk` runs from the next position at once. With `Ok`, it returns the nested value's stream
/// and the position after its units, which this walk goes on from. With `Err`, the violations of
/// a value whose own checks failed, which take the next position.
pub fn nested<S, N, E, W, F>(
    position: &mut Position,
    walk: W,
    mut lift: F,
) -> impl Stream<Item = (usize, ValidationError<E>)> + use<S, N, E, W, F>
where
    S: Stream<Item = (usize, ValidationError<N>)>,
    N: ErrorSet,
    E: ErrorSet,
    W: FnOnce(Position) -> Result<(S, Position), ValidationErrors<N>>,
    F: FnMut(ValidationError<N>) -> ValidationError<E>,
{
    let walk = match position.try_walk(walk) {
        Ok(stream) => Gated::open(stream),
        Err(errors) => Gated::closed(position.take(), errors),
    };

    Lifted::new(walk, move |(at, error)| (at, lift(error)))
}

/// Two units of a streaming walk at once; see `Merge` for the order they are polled in.
pub fn merge2<A, B>(left: A, right: B) -> Merge<A, B>
where
    A: Stream,
    B: Stream<Item = A::Item>,
{
    Merge::new(left, right)
}

/// Runs the async validator of an `async_using` field; see `validate_with`.
///
/// The call holds a permit of `permits` while it runs.
pub async fn validate_async_with<V, T, E>(
    permits: &impl Permits,
    validator: Result<V, ResolveError>,
    value: &T,
    rule: &'static str,
    field: &'static str,
    code: impl FnOnce(V::Code) -> E::Code,
    unavailable: impl FnOnce(Cause<V::Error>) -> E::Unavailable,
) -> Result<(), ValidationError<E>>
where
    V: AsyncValidator<T>,
    T: ?Sized,
    E: ErrorSet,
{
    let result = match validator {
        Ok(validator) => {
            let _permit = permits.permit().await;

            validator
                .validate(value)
                .await
                .map_err(|outcome| failure(outcome, rule, code, unavailable))
        }
        Err(error) => Err(unresolved(error, rule, unavailable)),
    };

    result.map_err(|error| error.at(Segment::Field(field)))
}
