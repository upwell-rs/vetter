//! The `custom` rule.

use std::fmt::{self, Debug, Formatter};

use crate::error::{Code, Constraint, ErrorKind};
use crate::rule::Rule;

/// A user function as a rule, for code that builds rules by hand. Its constraint is
/// [`Constraint::Opaque`]: nothing about it can be described.
///
/// `#[validate(with = f)]` does not build a `Custom`: the derive calls `f` directly and records
/// the rule in the type's `RuleTable::RULES` entry.
pub struct Custom<T: ?Sized + 'static, C: Code> {
    id: &'static str,
    check: fn(&T) -> bool,
    kind: ErrorKind<C>,
}

impl<T: ?Sized + 'static, C: Code> Custom<T, C> {
    /// A rule that passes when `check` returns `true`, and otherwise reports `kind`. `id` names
    /// the rule in the rule table, usually the function's name.
    pub const fn new(id: &'static str, check: fn(&T) -> bool, kind: ErrorKind<C>) -> Self {
        Self { id, check, kind }
    }

    /// The rule's identifier.
    pub const fn id(&self) -> &'static str {
        self.id
    }
}

impl<T: ?Sized + 'static, C: Code> Clone for Custom<T, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: ?Sized + 'static, C: Code> Copy for Custom<T, C> {}

impl<T: ?Sized + 'static, C: Code> Debug for Custom<T, C> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Custom")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl<T: ?Sized + 'static, C: Code> Rule<T> for Custom<T, C> {
    type Code = C;

    fn kind(&self) -> ErrorKind<C> {
        self.kind
    }

    fn constraint(&self) -> Constraint {
        Constraint::Opaque
    }

    fn check(&self, value: &T) -> bool {
        (self.check)(value)
    }
}

#[cfg(test)]
mod tests;
