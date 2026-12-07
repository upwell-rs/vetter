//! Rule checks and const constraints for the derive's rule table.

use crate::error::Constraint;
use crate::rule::{Length, NonEmpty, OneOf, Range, Rule};

/// Checks `value` against `rule`, inferring the value's type from the argument.
#[inline]
pub fn check<R: Rule<T>, T: ?Sized>(rule: &R, value: &T) -> bool {
    rule.check(value)
}

/// The constraint of a `range` rule, in const context.
pub const fn range_constraint<B: Copy>(rule: &Range<B>) -> Constraint {
    rule.const_constraint()
}

/// The constraint of a `length` rule, in const context.
pub const fn length_constraint(rule: &Length) -> Constraint {
    rule.const_constraint()
}

/// The constraint of a `one_of` rule, in const context.
pub const fn one_of_constraint<A>(rule: &OneOf<A>) -> Constraint {
    rule.const_constraint()
}

/// The constraint of a `non_empty` rule.
pub const NON_EMPTY: Constraint = NonEmpty::CONSTRAINT;
