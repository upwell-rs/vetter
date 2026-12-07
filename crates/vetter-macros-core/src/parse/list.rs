//! Comma-separated lists that keep going after a bad entry.

use proc_macro2::TokenTree;
use syn::Token;
use syn::parse::ParseStream;

use super::errors::Errors;

/// Parses `each` entries separated by commas, recording a failed entry in `errors` and resuming
/// at the next top-level comma, so one typo does not hide the others.
pub(super) fn parse_comma_list<T>(
    input: ParseStream,
    errors: &mut Errors,
    mut each: impl FnMut(ParseStream) -> syn::Result<T>,
) -> Vec<T> {
    let mut entries = Vec::new();

    while !input.is_empty() {
        match each(input) {
            Ok(entry) => entries.push(entry),
            Err(error) => {
                errors.push(error);
                skip_to_comma(input);
            }
        }

        if input.is_empty() {
            break;
        }

        if !input.peek(Token![,]) {
            errors.push(input.error("expected `,`"));
            skip_to_comma(input);
        }

        bump(input);
    }

    entries
}

/// Discards token trees up to, not including, the next top-level comma.
fn skip_to_comma(input: ParseStream) {
    while !input.is_empty() && !input.peek(Token![,]) {
        bump(input);
    }
}

/// Discards one token tree. A non-empty stream always has one, so the result is ignored.
fn bump(input: ParseStream) {
    let _ = input.parse::<TokenTree>();
}
