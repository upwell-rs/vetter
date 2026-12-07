//! One entry of a type's static rule table.

use crate::error::{Code, Constraint, ErrorKind, NoCode};

/// One rule on one field, as `#[derive(Validate)]` emits it into a type's static rule table.
///
/// Errors, schema constraints and OpenAPI all read the same table, so nothing about a rule is
/// computed at runtime.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuleEntry<C: Code = NoCode> {
    /// The field the rule is on, as written in the type; empty for a type-level rule.
    pub field: &'static str,
    /// The rule's identifier, such as `range` or the custom function's name.
    pub rule: &'static str,
    /// The kind a failure of this rule reports.
    pub kind: ErrorKind<C>,
    /// What the rule requires, never a value it was given.
    pub constraint: Constraint,
}

impl<C: Code> RuleEntry<C> {
    /// Builds an entry in a const context.
    pub const fn new(
        field: &'static str,
        rule: &'static str,
        kind: ErrorKind<C>,
        constraint: Constraint,
    ) -> Self {
        Self {
            field,
            rule,
            kind,
            constraint,
        }
    }
}
