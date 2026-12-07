//! Expansion of the parsed model into `vetter` impls.

mod asynchronous;
mod checks;
mod code;
mod context;
mod error_set;
mod names;
mod rules;
mod validate;

pub use code::expand_code;
pub use validate::expand_validate;

#[cfg(test)]
mod tests;
