//! The error model: kinds, codes, constraints, paths and the error types themselves.

mod constraint;
mod entry;
mod kind;
mod set;

pub use constraint::{Constraint, Literals, Number};
pub use entry::RuleEntry;
pub use kind::{Code, ErrorKind, NoCode};
pub use set::{Builtin, ErrorSet};
