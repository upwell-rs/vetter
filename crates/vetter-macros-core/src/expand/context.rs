//! Everything one `#[derive(Validate)]` expansion decides before it emits code.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::{GenericParam, Generics, Path, Type, WhereClause, parse_quote};

use super::error_set::{ErrorSet, Lift};
use super::names::{Params, option_inner, type_ident};
use super::rules::{Table, TableRule};
use crate::model::{Container, Field, Rule, RuleKind};

/// A validator on a field.
pub(super) struct Validator<'a> {
    /// The validator type.
    pub(super) ty: &'a Type,
    /// The span of its `using` or `async_using` key.
    pub(super) span: Span,
    /// The rule identifier its errors report: the type's last identifier.
    pub(super) id: String,
    /// How its failures enter the type's error set.
    pub(super) lift: Lift,
}

/// What one field checks, sorted by when it runs.
pub(super) struct FieldPlan<'a> {
    /// The field.
    pub(super) field: &'a Field,
    /// Whether value rules and validators see the inside of an `Option`.
    pub(super) optional: bool,
    /// Value rules in source order, with their place in the table.
    pub(super) rules: Vec<(&'a Rule, TableRule)>,
    /// `using` validators in source order.
    pub(super) validators: Vec<Validator<'a>>,
    /// `async_using` validators in source order.
    pub(super) async_validators: Vec<Validator<'a>>,
    /// The span of `nested` and how its failures enter the type's error set.
    pub(super) nested: Option<(Span, Lift)>,
}

/// One expansion of `#[derive(Validate)]`.
pub(super) struct Derive<'a> {
    /// The parsed type.
    pub(super) container: &'a Container,
    /// The path to vetter.
    pub(super) krate: &'a Path,
    /// The type's error set.
    pub(super) set: ErrorSet,
    /// The rule table.
    pub(super) table: Table,
    /// One plan per field, in declaration order.
    pub(super) fields: Vec<FieldPlan<'a>>,
}

impl<'a> Derive<'a> {
    /// Plans the expansion of `container`.
    pub(super) fn new(container: &'a Container) -> syn::Result<Self> {
        let params = Params::new(&container.generics);
        let krate = &container.crate_path;
        let set = ErrorSet::new(container, &params)?;
        let mut table = Table::default();
        let mut fields = Vec::new();

        for field in &container.fields {
            fields.push(plan(&set, &mut table, krate, field)?);
        }

        Ok(Self {
            container,
            krate,
            set,
            table,
            fields,
        })
    }

    /// The type's generics with the context parameter `__Cx` added, plus `where` bounds.
    pub(super) fn generics_with_context(&self, bounds: Vec<TokenStream>) -> Generics {
        let mut generics = self.container.generics.clone();
        let where_clause: &mut WhereClause = generics.make_where_clause();

        for bound in bounds {
            where_clause.predicates.push(parse_quote!(#bound));
        }

        generics
            .params
            .push(GenericParam::Type(parse_quote!(__Cx: ?Sized)));

        generics
    }

    /// `C: Resolve<V>` for every validator, and `F: Validate<C>` for every nested field, spanned at
    /// the attribute key that adds them so an unmet bound points there, plus the error set's
    /// validator bounds.
    pub(super) fn validate_bounds(&self) -> Vec<TokenStream> {
        let krate = self.krate;
        let mut bounds = self.set.validator_bounds().to_vec();

        for plan in &self.fields {
            for validator in &plan.validators {
                let ty = validator.ty;
                let resolve = respan(quote!(#krate::Resolve), validator.span);

                bounds.push(quote_spanned!(validator.span=> __Cx: #resolve<#ty>));
            }

            if let Some((span, _)) = &plan.nested {
                let ty = &plan.field.ty;
                let validate = respan(quote!(#krate::Validate), *span);

                bounds.push(quote_spanned!(*span=> #ty: #validate<__Cx>));
            }
        }

        bounds
    }
}

/// Sorts the rules of `field` and adds its value rules to `table`.
fn plan<'a>(
    set: &ErrorSet,
    table: &mut Table,
    krate: &Path,
    field: &'a Field,
) -> syn::Result<FieldPlan<'a>> {
    let mut plan = FieldPlan {
        field,
        optional: option_inner(&field.ty).is_some(),
        rules: Vec::new(),
        validators: Vec::new(),
        async_validators: Vec::new(),
        nested: None,
    };

    for rule in &field.rules {
        match &rule.kind {
            RuleKind::Using(ty) => plan.validators.push(validator(set, field, rule, ty)),
            RuleKind::AsyncUsing(ty) => plan.async_validators.push(validator(set, field, rule, ty)),
            RuleKind::Nested => plan.nested = Some((rule.span, set.lift(field, &rule.kind))),
            _ => {
                let placed = table
                    .add(set, krate, field, rule)?
                    .expect("value rules have a table entry");

                plan.rules.push((rule, placed));
            }
        }
    }

    Ok(plan)
}

/// A validator of `field`.
fn validator<'a>(set: &ErrorSet, field: &Field, rule: &Rule, ty: &'a Type) -> Validator<'a> {
    let id = type_ident(ty).map_or_else(|| "validator".to_owned(), Ident::to_string);

    Validator {
        ty,
        span: rule.span,
        id,
        lift: set.lift(field, &rule.kind),
    }
}

/// `tokens` with every span set to `span`.
pub(super) fn respan(tokens: TokenStream, span: Span) -> TokenStream {
    tokens
        .into_iter()
        .map(|mut token| {
            token.set_span(span);

            token
        })
        .collect()
}
