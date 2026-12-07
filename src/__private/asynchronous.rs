//! Async support for the derive: the join helpers and the `async_using` runner.

use crate::asynchronous::{AsyncValidator, Permits};
use crate::error::{ErrorSet, Segment, ValidationError};
use crate::resolve::{Cause, ResolveError};

use super::using::{failure, unresolved};

pub use crate::asynchronous::join::{all2, first2};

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
