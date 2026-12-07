//! The variants of a generated error set: their names, and how they are added.

use proc_macro2::Span;
use syn::{Ident, Path, Type};

use super::super::names::{type_ident, variant};
use super::set::{Mode, Variant};
use crate::model::{Container, Field, RuleKind};

/// Adds `variant` unless one of the same origin exists; a clash with another origin is an error.
pub(super) fn add(variants: &mut Vec<Variant>, variant: Variant, span: Span) -> syn::Result<()> {
    match variants
        .iter()
        .find(|existing| existing.ident == variant.ident)
    {
        Some(existing) if existing.origin == variant.origin => Ok(()),
        Some(_) => Err(syn::Error::new(
            span,
            format!(
                "two rules would generate the variant `{}` with different contents; rename a \
                 function, field or validator",
                variant.ident
            ),
        )),
        None => {
            variants.push(variant);

            Ok(())
        }
    }
}

/// The variant a validator or nested field lifts its failures into.
pub(super) fn lift_variant(field: &Field, kind: &RuleKind) -> Option<Ident> {
    match kind {
        RuleKind::Using(validator) | RuleKind::AsyncUsing(validator) => {
            type_ident(validator).cloned()
        }
        RuleKind::Nested => Some(variant(&field.name, field.span)),
        _ => None,
    }
}

/// The variant of a validator: its type's last identifier.
pub(super) fn validator_variant(validator: &Type, span: Span) -> syn::Result<Ident> {
    type_ident(validator).cloned().ok_or_else(|| {
        syn::Error::new(
            span,
            "name the validator by a type path, such as `SkuKnown`",
        )
    })
}

/// The type a `code = Type::Variant` path names: every segment but the last.
pub(super) fn code_type(code: &Path) -> Option<Path> {
    let count = code.segments.len();

    if count < 2 {
        return None;
    }

    Some(Path {
        leading_colon: code.leading_colon,
        segments: code.segments.iter().take(count - 1).cloned().collect(),
    })
}

/// Picks the [`Mode`], rejecting `code` paths that do not name their type.
pub(super) fn mode(container: &Container) -> syn::Result<Mode> {
    let mut mode = Mode::Builtin;

    for rule in container.fields.iter().flat_map(|field| &field.rules) {
        match &rule.kind {
            RuleKind::With {
                code: Some(code), ..
            } if code_type(code).is_none() => {
                return Err(syn::Error::new_spanned(
                    code,
                    "name the code as `Type::Variant`, so the derive can name its type",
                ));
            }
            RuleKind::With { .. }
            | RuleKind::Using(_)
            | RuleKind::AsyncUsing(_)
            | RuleKind::Nested => mode = Mode::Generated,
            _ => {}
        }
    }

    Ok(mode)
}
