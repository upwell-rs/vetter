//! Parsing `syn::DeriveInput` into the [`model`](crate::model).

mod attribute;
mod code;
mod container;
mod errors;
mod field;
mod item;
mod list;
mod pattern;

pub use code::parse_code;
pub use container::parse_validate;
pub(crate) use pattern::anchored;

#[cfg(test)]
mod tests;
