//! The static rule table: one `const` per built-in rule, and one `RuleEntry` per value rule.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::ext::IdentExt;
use syn::{Expr, Ident, Lit, LitInt, LitStr, Path, UnOp};

use super::context::respan;
use super::error_set::ErrorSet;
use super::names::{last_ident, value_type};
use crate::model::{Container, Field, Rule, RuleKind};
use crate::parse::anchored;

/// Where a value rule went in the table.
pub(super) struct TableRule {
    /// Its index in `RULES`.
    pub(super) index: usize,
    /// What decides whether the value passes.
    pub(super) check: Check,
}

/// What decides whether a value passes a value rule.
pub(super) enum Check {
    /// The built-in rule in this associated `const`.
    Rule(Ident),
    /// The `with` function.
    Function(Path),
}

/// The rule table of a type, filled field by field.
#[derive(Default)]
pub(super) struct Table {
    consts: Vec<TokenStream>,
    entries: Vec<TokenStream>,
}

/// A built-in rule's `const` and the parts of its entry.
struct BuiltIn {
    constant: TokenStream,
    kind: TokenStream,
    constraint: TokenStream,
}

impl Table {
    /// Adds `rule` on `field` when it is a value rule, and says where it went.
    pub(super) fn add(
        &mut self,
        set: &ErrorSet,
        krate: &Path,
        field: &Field,
        rule: &Rule,
    ) -> syn::Result<Option<TableRule>> {
        let index = self.entries.len();
        let (id, kind, constraint, check) = match &rule.kind {
            RuleKind::Using(_) | RuleKind::AsyncUsing(_) | RuleKind::Nested => return Ok(None),
            RuleKind::With { function, code } => (
                last_ident(function).unraw().to_string(),
                set.with_kind(function, code.as_ref()),
                quote_spanned!(rule.span=> #krate::Constraint::Opaque),
                Check::Function(function.clone()),
            ),
            kind => {
                let ident = format_ident!("__VETTER_RULE_{index}", span = rule.span);
                let built = built_in(krate, field, kind, rule.span, &ident)?;

                self.consts.push(built.constant);

                (
                    kind.name().to_owned(),
                    built.kind,
                    built.constraint,
                    Check::Rule(ident),
                )
            }
        };
        let name = &field.name;

        self.entries.push(quote_spanned! {rule.span=>
            #krate::RuleEntry {
                field: #name,
                rule: #id,
                kind: #kind,
                constraint: #constraint,
            }
        });

        Ok(Some(TableRule { index, check }))
    }

    /// The private inherent impl holding the rule consts.
    pub(super) fn consts(&self, container: &Container) -> TokenStream {
        let ident = &container.ident;
        let consts = &self.consts;
        let (impl_generics, type_generics, where_clause) = container.generics.split_for_impl();

        if consts.is_empty() {
            return TokenStream::new();
        }

        quote! {
            impl #impl_generics #ident #type_generics #where_clause {
                #(#consts)*
            }
        }
    }

    /// The `RULES` slice.
    pub(super) fn entries(&self) -> TokenStream {
        let entries = &self.entries;

        quote!(&[#(#entries),*])
    }
}

/// The `const` of a built-in rule, named `ident`, with its entry's kind and constraint.
///
/// Every token but the user's expressions is spanned at the rule's key, the crate path included,
/// so a type error in the rule points there.
fn built_in(
    krate: &Path,
    field: &Field,
    kind: &RuleKind,
    span: Span,
    ident: &Ident,
) -> syn::Result<BuiltIn> {
    let krate = respan(krate.to_token_stream(), span);
    let value = value_type(field);
    let rule = quote_spanned!(span=> #krate::rule);
    let private = quote_spanned!(span=> #krate::__private);
    let bound = quote_spanned!(span=> <#value as #private::Bounded>::Bound);
    let (ty, init, variant, constraint) = match kind {
        RuleKind::Range { min, max } => {
            let (min, max) = (optional(min.as_ref(), span), optional(max.as_ref(), span));
            let ty = quote_spanned!(span=> #rule::Range<#bound>);
            let init = quote_spanned!(span=> <#ty>::new(#min, #max));

            (
                ty,
                init,
                quote_spanned!(span=> Range),
                quote_spanned!(span=> #private::range_constraint(&Self::#ident)),
            )
        }
        RuleKind::Length { min, max, equal } => {
            let init = match equal {
                Some(equal) => quote_spanned!(span=> #rule::Length::equal(#equal)),
                None => {
                    let (min, max) = (optional(min.as_ref(), span), optional(max.as_ref(), span));

                    quote_spanned!(span=> #rule::Length::new(#min, #max))
                }
            };

            (
                quote_spanned!(span=> #rule::Length),
                init,
                quote_spanned!(span=> Length),
                quote_spanned!(span=> #private::length_constraint(&Self::#ident)),
            )
        }
        RuleKind::OneOf(values) => {
            let (ty, init) = one_of(&rule, &bound, values, span)?;

            (
                ty,
                init,
                quote_spanned!(span=> OneOf),
                quote_spanned!(span=> #private::one_of_constraint(&Self::#ident)),
            )
        }
        RuleKind::NonEmpty => (
            quote_spanned!(span=> #rule::NonEmpty),
            quote_spanned!(span=> #rule::NonEmpty::new()),
            quote_spanned!(span=> Length),
            quote_spanned!(span=> #private::NON_EMPTY),
        ),
        RuleKind::Pattern(source) => {
            let whole = LitStr::new(&anchored(&source.value()), source.span());

            (
                quote_spanned!(span=> #private::PatternRule),
                quote_spanned!(span=> #private::pattern!(#source, #whole)),
                quote_spanned!(span=> Pattern),
                quote_spanned!(span=> #krate::Constraint::Pattern(#source)),
            )
        }
        RuleKind::With { .. } | RuleKind::Using(_) | RuleKind::AsyncUsing(_) | RuleKind::Nested => {
            unreachable!("only built-in rules have a const")
        }
    };

    Ok(BuiltIn {
        constant: quote_spanned!(span=> #[doc(hidden)] const #ident: #ty = #init;),
        kind: quote_spanned!(span=> #krate::ErrorKind::#variant),
        constraint,
    })
}

/// `Some(expr)` or `None`, spanned at `span`.
fn optional(expr: Option<&Expr>, span: Span) -> TokenStream {
    match expr {
        Some(expr) => quote_spanned!(span=> ::core::option::Option::Some(#expr)),
        None => quote_spanned!(span=> ::core::option::Option::None),
    }
}

/// The kinds of literal `one_of` accepts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Literal {
    Str,
    Char,
    Int,
}

/// The type and initializer of a `one_of` rule. An integer list is repeated unsuffixed, so it
/// also types as the widened list of the constraint.
fn one_of(
    rule: &TokenStream,
    bound: &TokenStream,
    values: &[Expr],
    span: Span,
) -> syn::Result<(TokenStream, TokenStream)> {
    let mut kinds = Vec::new();
    let mut wide = Vec::new();

    for value in values {
        let (kind, widened) = literal(value)?;

        if kinds.first().is_some_and(|first| *first != kind) {
            return Err(syn::Error::new_spanned(
                value,
                "`one_of` literals must all be strings, all chars or all integers",
            ));
        }

        kinds.push(kind);
        wide.extend(widened);
    }

    Ok(match kinds.first() {
        Some(Literal::Str) => (
            quote_spanned!(span=> #rule::OneOf<&'static str>),
            quote_spanned!(span=> <#rule::OneOf<&'static str>>::new(&[#(#values),*])),
        ),
        Some(Literal::Char) => (
            quote_spanned!(span=> #rule::OneOf<char>),
            quote_spanned!(span=> <#rule::OneOf<char>>::new(&[#(#values),*])),
        ),
        Some(Literal::Int) | None => (
            quote_spanned!(span=> #rule::OneOf<#bound>),
            quote_spanned!(span=> <#rule::OneOf<#bound>>::new(&[#(#values),*], &[#(#wide),*])),
        ),
    })
}

/// The kind of a `one_of` literal and, for an integer, its unsuffixed copy.
fn literal(value: &Expr) -> syn::Result<(Literal, Option<TokenStream>)> {
    let unsupported = || {
        syn::Error::new_spanned(
            value,
            "`one_of` takes string, char or integer literals; floats and bools are not supported",
        )
    };

    match value {
        Expr::Group(group) => literal(&group.expr),
        Expr::Lit(lit) => match &lit.lit {
            Lit::Str(_) => Ok((Literal::Str, None)),
            Lit::Char(_) => Ok((Literal::Char, None)),
            Lit::Int(int) => Ok((Literal::Int, Some(unsuffixed(int)))),
            _ => Err(unsupported()),
        },
        Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => match &*unary.expr {
            Expr::Lit(lit) => match &lit.lit {
                Lit::Int(int) => {
                    let minus = unary.op;
                    let digits = unsuffixed(int);

                    Ok((Literal::Int, Some(quote!(#minus #digits))))
                }
                _ => Err(unsupported()),
            },
            _ => Err(unsupported()),
        },
        _ => Err(unsupported()),
    }
}

/// `int` without its type suffix.
fn unsuffixed(int: &LitInt) -> TokenStream {
    LitInt::new(int.base10_digits(), int.span()).to_token_stream()
}
