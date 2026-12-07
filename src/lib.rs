//! Typed, declarative validation with static dispatch and no allocation on success.
//!
//! Rules are attributes on types (`#[derive(Validate)]`) that expand to direct comparisons.
//! Errors follow `std::io::Error`: a small [`ErrorKind`] to match on, plus a [`Path`] and a
//! [`Constraint`] to display. They never contain the offending value.

mod error;
mod forward;
mod measure;
mod resolve;
pub mod rule;
mod validate;
mod validator;

pub use error::{
    Builtin, Code, Constraint, ErrorKind, ErrorSet, Literals, NoCode, Number, Path, PathKey,
    RuleEntry, Segment, ValidationError, ValidationErrors,
};
pub use measure::{Compare, Len};
pub use resolve::{Cause, Resolve, ResolveError};
pub use rule::Rule;
pub use validate::{RuleTable, Validate, ValidateExt};
pub use validator::{Outcome, Validator};
