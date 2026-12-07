//! Expansion logic behind vetter's derives, as `proc_macro2` functions that are unit-testable
//! and reusable by other proc-macro crates, such as aquifer's `derive(Config)`.
//!
//! [`parse_validate`] turns a `#[derive(Validate)]` input into a [`model::Container`] and
//! [`parse_code`] turns a `#[derive(Code)]` input into a [`model::CodeEnum`]. Every model node
//! keeps the user's tokens (`syn::Path`, `syn::Expr`, `syn::Type`, `syn::LitStr`) and spans, so
//! the expansion can point its diagnostics at the attribute that caused them.

mod expand;
pub mod model;
mod parse;

pub use expand::{expand_code, expand_validate};
pub use parse::{parse_code, parse_validate};
