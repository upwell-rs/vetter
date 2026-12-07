//! Validators: opaque checks that need state and are resolved from a context.

use std::error::Error;

use crate::error::{Code, ErrorKind, NoCode};

/// An opaque check that needs state.
///
/// Resolved from the context on each call through [`Resolve`](crate::Resolve). It may do I/O,
/// may fail to run, and shows no constraint in any schema.
pub trait Validator<T: ?Sized>: Send + Sync {
    /// Why the check could not run, such as a database error or a timeout.
    type Error: Error + Send + Sync + 'static;

    /// The custom codes it reports; [`NoCode`] when it reports built-in kinds only.
    type Code: Code;

    /// Checks `value`.
    fn validate(&self, value: &T) -> Result<(), Outcome<Self::Error, Self::Code>>;
}

/// Why a validator did not accept a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome<E, C = NoCode> {
    /// The value is wrong.
    ///
    /// [`ErrorKind::Unavailable`] here carries no cause, so it is reported as
    /// [`ErrorKind::Other`]; return [`Outcome::Unavailable`] for a check that could not run.
    Invalid(ErrorKind<C>),
    /// The check could not run, so nothing is known about the value.
    Unavailable(E),
}
