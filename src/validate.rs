//! The [`Validate`] trait and its context-free shorthand.

use crate::error::{ErrorSet, RuleEntry, ValidationError, ValidationErrors};

/// A type's static rule table and error set, independent of any validation context.
///
/// Separate from [`Validate`] so a parent type can name a nested type's error set without
/// naming the context it is validated in.
pub trait RuleTable {
    /// The custom codes and unavailable causes this type can report.
    type Errors: ErrorSet;

    /// One entry per rule, emitted at compile time; read by errors, schemas and OpenAPI.
    const RULES: &'static [RuleEntry<<Self::Errors as ErrorSet>::Code>];
}

/// A value that can check itself, resolving any validators it uses from the context `C`.
///
/// `C` is `()` when no validator is needed. A type that uses validators implements
/// `Validate<C>` only for contexts that can resolve them, so a missing validator is a compile
/// error.
pub trait Validate<C: ?Sized = ()>: RuleTable {
    /// Fails fast: the first violation wins.
    fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>>;

    /// Collects every violation, for config reloads and form-style APIs.
    fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>>;
}

/// Context-free shorthand for [`Validate<()>`], implemented for every such type.
pub trait ValidateExt: Validate<()> {
    /// Fails fast: the first violation wins.
    fn validate(&self) -> Result<(), ValidationError<Self::Errors>> {
        self.validate_in(&())
    }

    /// Collects every violation.
    fn validate_all(&self) -> Result<(), ValidationErrors<Self::Errors>> {
        self.validate_all_in(&())
    }
}

impl<T: Validate<()> + ?Sized> ValidateExt for T {}
