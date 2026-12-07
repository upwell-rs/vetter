//! The `length` rule.

use crate::error::{Constraint, ErrorKind, NoCode};
use crate::measure::Len;
use crate::rule::Rule;

/// Requires a length inside inclusive bounds; a string counts `char`s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    min: Option<usize>,
    max: Option<usize>,
}

impl Length {
    /// A length with optional inclusive bounds.
    ///
    /// # Panics
    ///
    /// When both bounds are given and `min` is above `max`: such a rule rejects everything. In a
    /// `const`, this is a compile error.
    pub const fn new(min: Option<usize>, max: Option<usize>) -> Self {
        if let (Some(low), Some(high)) = (min, max) {
            assert!(low <= high, "`min` must not be above `max`");
        }

        Self { min, max }
    }

    /// A length bounded on both sides, inclusive.
    pub const fn between(min: usize, max: usize) -> Self {
        Self::new(Some(min), Some(max))
    }

    /// A length with only a lower bound, inclusive.
    pub const fn at_least(min: usize) -> Self {
        Self::new(Some(min), None)
    }

    /// A length with only an upper bound, inclusive.
    pub const fn at_most(max: usize) -> Self {
        Self::new(None, Some(max))
    }

    /// Exactly `length`.
    pub const fn equal(length: usize) -> Self {
        Self::new(Some(length), Some(length))
    }

    /// The constraint, readable in const context for derived rule tables.
    pub(crate) const fn const_constraint(&self) -> Constraint {
        Constraint::Length {
            min: self.min,
            max: self.max,
        }
    }
}

impl<T: Len + ?Sized> Rule<T> for Length {
    type Code = NoCode;

    fn kind(&self) -> ErrorKind<NoCode> {
        ErrorKind::Length
    }

    fn constraint(&self) -> Constraint {
        self.const_constraint()
    }

    fn check(&self, value: &T) -> bool {
        let length = value.length();
        let above_min = match self.min {
            Some(min) => length >= min,
            None => true,
        };
        let below_max = match self.max {
            Some(max) => length <= max,
            None => true,
        };

        above_min && below_max
    }
}

#[cfg(test)]
mod tests;
