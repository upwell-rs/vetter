//! The `pattern` rule.

use std::sync::LazyLock;

use regex::Regex;

use crate::error::{Constraint, ErrorKind, NoCode};
use crate::rule::Rule;

/// A string that must match a regular expression.
///
/// Built in a `const` from a `static` [`LazyLock`] that holds the compiled [`Regex`], so the
/// expression compiles once, on first use.
///
/// The rule passes when `regex` matches anywhere in the value. The derive's
/// `#[validate(pattern = "...")]` matches the whole value instead: it compiles the expression
/// anchored as `^(?:...)$`, so `pattern = "[a-z]+"` rejects `../../x`, while [`source`](Self::source)
/// and the error's constraint show the expression as written. Anchor the regex the same way when
/// building the rule by hand.
///
/// The derive checks a pattern's syntax at compile time but not the `regex` crate's size limit,
/// so a pattern that compiles past that limit panics on first use.
#[derive(Clone, Copy, Debug)]
pub struct Pattern {
    source: &'static str,
    regex: &'static LazyLock<Regex>,
}

impl Pattern {
    /// Creates the rule for `source`, the expression that `regex` compiles.
    pub const fn new(source: &'static str, regex: &'static LazyLock<Regex>) -> Self {
        Self { source, regex }
    }

    /// The regular expression as written.
    pub fn source(&self) -> &'static str {
        self.source
    }
}

impl<T: AsRef<str> + ?Sized> Rule<T> for Pattern {
    type Code = NoCode;

    fn kind(&self) -> ErrorKind<Self::Code> {
        ErrorKind::Pattern
    }

    fn constraint(&self) -> Constraint {
        Constraint::Pattern(self.source)
    }

    fn check(&self, value: &T) -> bool {
        self.regex.is_match(value.as_ref())
    }
}

#[cfg(test)]
mod tests;
