//! The error set of a derived type: `Builtin`, a user code type, or generated enums.

mod items;
mod nested;
mod set;
mod variants;

pub(super) use set::{ErrorSet, Lift};
