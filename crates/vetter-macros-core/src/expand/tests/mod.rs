//! Unit tests of the expansion, by topic, with the helpers they share.

mod derive;
mod error_set;
mod names;

use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::{DeriveInput, File, parse2};

use super::*;

fn expanded(input: DeriveInput) -> TokenStream {
    expand_validate(&input).unwrap_or_else(|error| panic!("expected success: {error}"))
}

fn message(input: DeriveInput) -> String {
    match expand_validate(&input) {
        Ok(_) => panic!("expected an error"),
        Err(error) => error.to_string(),
    }
}

fn text(tokens: &impl ToTokens) -> String {
    tokens.to_token_stream().to_string()
}

/// Parses the expansion as a file, so malformed output fails here and not in a user's build.
fn file(tokens: TokenStream) -> File {
    parse2(tokens).unwrap_or_else(|error| panic!("expansion is not valid Rust: {error}"))
}
