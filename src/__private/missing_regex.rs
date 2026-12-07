//! Stand-ins for the `pattern` rule without the `regex` feature.

use crate::error::{Constraint, ErrorKind, NoCode};
use crate::rule::Rule;

/// The rule type of a `pattern` attribute without the `regex` feature, where its initializer is
/// a compile error: standing in for `Pattern` keeps that error the only one.
pub type PatternRule = MissingRegex;

/// Uninhabited stand-in for `Pattern` without the `regex` feature.
#[derive(Clone, Copy, Debug)]
pub enum MissingRegex {}

impl<T: ?Sized> Rule<T> for MissingRegex {
    type Code = NoCode;

    fn kind(&self) -> ErrorKind<Self::Code> {
        match *self {}
    }

    fn constraint(&self) -> Constraint {
        match *self {}
    }

    fn check(&self, _value: &T) -> bool {
        match *self {}
    }
}

/// Without the `regex` feature, a `pattern` attribute is a compile error naming the feature.
#[doc(hidden)]
#[macro_export]
macro_rules! __vetter_pattern {
    ($source:literal, $anchored:literal) => {
        ::core::compile_error!("`pattern` needs the `regex` feature of `vetter`")
    };
}
