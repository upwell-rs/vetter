//! The [`Rule`] trait.

use crate::error::{Code, Constraint, ErrorKind};

/// A pure, describable check with no context and no I/O.
///
/// Built-in rules are `const`-constructible, and its constraint is readable without a value, so
/// it can never fail to run. `check` returns only `bool`: the error comes from the rule's kind
/// and constraint. Tooling reads a derived type's rules from `RuleTable::RULES`, not from rule
/// instances.
pub trait Rule<T: ?Sized>: Copy + Send + Sync + 'static {
    /// The custom code a failure reports; [`NoCode`](crate::NoCode) for the built-in rules.
    type Code: Code;

    /// The kind a failure reports.
    fn kind(&self) -> ErrorKind<Self::Code>;

    /// What the rule requires, as schemas and OpenAPI show it.
    fn constraint(&self) -> Constraint;

    /// Whether `value` satisfies the rule.
    fn check(&self, value: &T) -> bool;
}
