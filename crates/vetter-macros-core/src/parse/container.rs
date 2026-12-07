//! Parsing a `#[derive(Validate)]` input.

use proc_macro2::Span;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Attribute, Data, DeriveInput, Fields, Index, Member, Path, parse_quote};

use super::attribute::{parse_attribute, validate_attributes};
use super::errors::Errors;
use super::field::parse_rules;
use super::item::ItemKind;
use crate::model::{Container, Field, RuleKind};

/// The type-level options of `#[derive(Validate)]`.
#[derive(Default)]
struct Options {
    /// `crate = path`.
    crate_path: Option<Path>,
    /// Every `schema = path`, in source order.
    schema: Vec<Path>,
    /// The span of `no_async`.
    no_async: Option<Span>,
}

/// Parses a `#[derive(Validate)]` input into a [`Container`].
///
/// Every mistake in the input is reported at once, as one combined error.
pub fn parse_validate(input: &DeriveInput) -> syn::Result<Container> {
    let mut errors = Errors::default();
    let options = container_options(&input.attrs, &mut errors);
    let fields = match &input.data {
        Data::Struct(data) => parse_fields(&data.fields, &mut errors),
        Data::Enum(data) => {
            errors.spanned(
                data.enum_token,
                "`Validate` supports structs only; enums are not supported yet",
            );

            Vec::new()
        }
        Data::Union(data) => {
            errors.spanned(
                data.union_token,
                "`Validate` supports structs only; unions are not supported yet",
            );

            Vec::new()
        }
    };

    if options.no_async.is_some() {
        reject_async_using(&fields, &mut errors);
    }

    errors.finish()?;

    Ok(Container {
        ident: input.ident.clone(),
        vis: input.vis.clone(),
        generics: input.generics.clone(),
        crate_path: options.crate_path.unwrap_or_else(|| parse_quote!(::vetter)),
        schema: options.schema,
        no_async: options.no_async,
        fields,
    })
}

/// Reads `crate = path`, the repeatable `schema = path` and `no_async` from the type's
/// attributes.
fn container_options(attrs: &[Attribute], errors: &mut Errors) -> Options {
    let mut options = Options::default();

    for attr in validate_attributes(attrs) {
        for item in parse_attribute(attr, errors) {
            match item.kind {
                ItemKind::Crate(_) if options.crate_path.is_some() => {
                    errors.at(item.span, "duplicate `crate` option");
                }
                ItemKind::Crate(path) => options.crate_path = Some(path),
                ItemKind::Schema(path) => options.schema.push(path),
                ItemKind::NoAsync if options.no_async.is_some() => {
                    errors.at(item.span, "duplicate `no_async` option");
                }
                ItemKind::NoAsync => options.no_async = Some(item.span),
                ItemKind::Code(_) => errors.at(
                    item.span,
                    "`code` belongs next to `with` on a field, not on the type",
                ),
                ItemKind::Rule(kind) => errors.at(
                    item.span,
                    format!(
                        "`{}` is a field rule: put it on a field, not on the type",
                        kind.name()
                    ),
                ),
            }
        }
    }

    options
}

/// `no_async` turns the async impl off, so an `async_using` validator would never run.
fn reject_async_using(fields: &[Field], errors: &mut Errors) {
    let rules = fields.iter().flat_map(|field| &field.rules);

    for rule in rules.filter(|rule| matches!(rule.kind, RuleKind::AsyncUsing(_))) {
        errors.at(
            rule.span,
            "`async_using` cannot run on a type with `no_async`: remove one of them",
        );
    }
}

/// Parses every field of a struct.
fn parse_fields(fields: &Fields, errors: &mut Errors) -> Vec<Field> {
    fields
        .iter()
        .enumerate()
        .map(|(position, field)| {
            let (member, name) = match &field.ident {
                Some(ident) => (Member::Named(ident.clone()), ident.unraw().to_string()),
                None => (
                    Member::Unnamed(Index {
                        index: u32::try_from(position)
                            .expect("a struct has fewer than 2^32 fields"),
                        span: field.ty.span(),
                    }),
                    position.to_string(),
                ),
            };

            Field {
                member,
                ty: field.ty.clone(),
                name,
                span: field.span(),
                rules: parse_rules(&field.attrs, errors),
            }
        })
        .collect()
}
