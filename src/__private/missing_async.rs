//! A stand-in for `AsyncValidator` without the `async` feature.

use std::convert::Infallible;

use crate::error::NoCode;

/// Names the codes and causes of an `async_using` validator in a derived error set without the
/// `async` feature, where the attribute is already a compile error: implemented for every type,
/// so that error stays the only one.
pub trait AsyncValidator<T: ?Sized> {
    /// Stands in for `AsyncValidator::Error`.
    type Error;

    /// Stands in for `AsyncValidator::Code`.
    type Code;
}

impl<V: ?Sized, T: ?Sized> AsyncValidator<T> for V {
    type Error = Infallible;
    type Code = NoCode;
}
