//! Expansion logic behind vetter's derives, as `proc_macro2` functions that are unit-testable
//! and reusable by other proc-macro crates, such as aquifer's `derive(Config)`.
//!
//! Every [`model`] node keeps the user's tokens (`syn::Path`, `syn::Expr`, `syn::Type`,
//! `syn::LitStr`) and spans, so the expansion can point its diagnostics at the attribute that
//! caused them.

pub mod model;
