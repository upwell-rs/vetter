//! Runs the validator of a `using` field.

use crate::error::{Code, ErrorKind, ErrorSet, Segment, ValidationError};
use crate::resolve::{Cause, ResolveError};
use crate::validator::{Outcome, Validator};

/// Runs the validator of a `using` field and reports its failure under the field's name.
///
/// `code` and `unavailable` lift the validator's code and cause into the type's error set.
pub fn validate_with<V, T, E>(
    validator: Result<V, ResolveError>,
    value: &T,
    rule: &'static str,
    field: &'static str,
    code: impl FnOnce(V::Code) -> E::Code,
    unavailable: impl FnOnce(Cause<V::Error>) -> E::Unavailable,
) -> Result<(), ValidationError<E>>
where
    V: Validator<T>,
    T: ?Sized,
    E: ErrorSet,
{
    let result = match validator {
        Ok(validator) => validator
            .validate(value)
            .map_err(|outcome| failure(outcome, rule, code, unavailable)),
        Err(error) => Err(unresolved(error, rule, unavailable)),
    };

    result.map_err(|error| error.at(Segment::Field(field)))
}

/// The error for a validator that ran and did not accept the value.
pub(super) fn failure<E: ErrorSet, C: Code, X>(
    outcome: Outcome<X, C>,
    rule: &'static str,
    code: impl FnOnce(C) -> E::Code,
    unavailable: impl FnOnce(Cause<X>) -> E::Unavailable,
) -> ValidationError<E> {
    match outcome {
        Outcome::Invalid(kind) => ValidationError::invalid(ErrorKind::map_code(kind, code), rule),
        Outcome::Unavailable(error) => {
            ValidationError::unavailable_because(unavailable(Cause::Failed(error)), rule)
        }
    }
}

/// The error for a validator the context could not produce.
pub(super) fn unresolved<E: ErrorSet, X>(
    error: ResolveError,
    rule: &'static str,
    unavailable: impl FnOnce(Cause<X>) -> E::Unavailable,
) -> ValidationError<E> {
    ValidationError::unavailable_because(unavailable(Cause::Unresolved(error)), rule)
}
