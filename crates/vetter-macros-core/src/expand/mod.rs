//! Expansion of the parsed model into `vetter` impls.

mod code;
mod context;
mod error_set;
mod names;
mod rules;

pub use code::expand_code;
