//! How rules measure values, so owned and borrowed forms behave identically.

mod compare;
mod len;

pub use compare::Compare;
pub use len::Len;
