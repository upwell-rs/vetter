//! The `non_empty` rule.

use crate::error::{Constraint, ErrorKind, NoCode};
use crate::measure::Len;
use crate::rule::Rule;

/// Requires a length of at least one. Fails as [`ErrorKind::Length`] with `min: Some(1)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NonEmpty;

impl NonEmpty {
    /// What the rule requires, in const context.
    pub const CONSTRAINT: Constraint = Constraint::Length {
        min: Some(1),
        max: None,
    };

    /// The rule.
    pub const fn new() -> Self {
        Self
    }
}

impl Default for NonEmpty {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Len + ?Sized> Rule<T> for NonEmpty {
    type Code = NoCode;

    fn kind(&self) -> ErrorKind<NoCode> {
        ErrorKind::Length
    }

    fn constraint(&self) -> Constraint {
        Self::CONSTRAINT
    }

    fn check(&self, value: &T) -> bool {
        value.length() > 0
    }
}

#[cfg(test)]
mod tests;
