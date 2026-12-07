//! Parsing a `#[derive(Code)]` input.

use syn::{Attribute, Data, DeriveInput, Fields, Path, parse_quote};

use super::attribute::{parse_attribute, validate_attributes};
use super::errors::Errors;
use super::item::ItemKind;
use crate::model::CodeEnum;

/// Parses a `#[derive(Code)]` input into a [`CodeEnum`]; only fieldless enums qualify.
///
/// The enum may carry `#[validate(crate = path)]`, its only option.
pub fn parse_code(input: &DeriveInput) -> syn::Result<CodeEnum> {
    let mut errors = Errors::default();
    let crate_path = crate_option(&input.attrs, &mut errors);
    let mut variants = Vec::new();

    match &input.data {
        Data::Enum(data) => {
            for variant in &data.variants {
                if !matches!(variant.fields, Fields::Unit) {
                    errors.spanned(&variant.fields, "`Code` variants cannot hold fields");
                }

                variants.push(variant.ident.clone());
            }
        }
        Data::Struct(data) => {
            errors.spanned(data.struct_token, "`Code` supports fieldless enums only")
        }
        Data::Union(data) => {
            errors.spanned(data.union_token, "`Code` supports fieldless enums only")
        }
    }

    errors.finish()?;

    Ok(CodeEnum {
        ident: input.ident.clone(),
        crate_path: crate_path.unwrap_or_else(|| parse_quote!(::vetter)),
        vis: input.vis.clone(),
        generics: input.generics.clone(),
        variants,
    })
}

/// Reads `crate = path` from the enum's `#[validate]` attributes, rejecting every other key.
fn crate_option(attrs: &[Attribute], errors: &mut Errors) -> Option<Path> {
    let mut crate_path = None;

    for attr in validate_attributes(attrs) {
        for item in parse_attribute(attr, errors) {
            match item.kind {
                ItemKind::Crate(_) if crate_path.is_some() => {
                    errors.at(item.span, "duplicate `crate` option");
                }
                ItemKind::Crate(path) => crate_path = Some(path),
                _ => errors.at(item.span, "`Code` takes `crate = path` only"),
            }
        }
    }

    crate_path
}
