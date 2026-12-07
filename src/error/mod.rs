//! The error model: kinds, codes, constraints, paths and the error types themselves.

mod collected;
mod constraint;
mod entry;
mod kind;
mod path;
mod path_key;
mod set;
mod validation;

pub use collected::ValidationErrors;
pub use constraint::{Constraint, Literals, Number};
pub use entry::RuleEntry;
pub use kind::{Code, ErrorKind, NoCode};
pub use path::{Path, Segment};
pub use path_key::PathKey;
pub use set::{Builtin, ErrorSet};
pub use validation::ValidationError;
