//! Typed, declarative validation with static dispatch and no allocation on success.
//!
//! Rules are attributes on types (`#[derive(Validate)]`) that expand to direct comparisons.
//! Errors follow `std::io::Error`: a small [`ErrorKind`] to match on, plus a [`Constraint`] to
//! display. They never contain the offending value.

mod error;

pub use error::{
    Builtin, Code, Constraint, ErrorKind, ErrorSet, Literals, NoCode, Number, RuleEntry,
};
