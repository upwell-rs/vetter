//! Reading the entries of every `#[validate(...)]` attribute.

use syn::Attribute;
use syn::parse::ParseStream;

use super::errors::Errors;
use super::item::{Item, parse_item};
use super::list::parse_comma_list;

/// The `#[validate(...)]` attributes among `attrs`.
pub(super) fn validate_attributes(attrs: &[Attribute]) -> impl Iterator<Item = &Attribute> {
    attrs.iter().filter(|attr| attr.path().is_ident("validate"))
}

/// Parses the entries of one attribute; bad entries are recorded in `errors` and skipped.
pub(super) fn parse_attribute(attr: &Attribute, errors: &mut Errors) -> Vec<Item> {
    let parsed =
        attr.parse_args_with(|input: ParseStream| Ok(parse_comma_list(input, errors, parse_item)));

    match parsed {
        Ok(items) => items,
        Err(error) => {
            errors.push(error);

            Vec::new()
        }
    }
}
