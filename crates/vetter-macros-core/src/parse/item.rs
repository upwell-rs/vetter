//! One `key`, `key = value` or `key(args)` entry of a `#[validate(...)]` attribute.

use proc_macro2::Span;
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseBuffer, ParseStream};
use syn::{Expr, Ident, LitStr, Path, Token, UnOp, parenthesized};

use super::errors::Errors;
use super::list::parse_comma_list;
use super::pattern::check_pattern;
use crate::model::RuleKind;

/// The keys a `#[validate(...)]` attribute understands, for the "unknown key" message.
const KEYS: &str = "`crate`, `schema`, `no_async`, `range`, `length`, `one_of`, `non_empty`, \
                    `pattern`, `with`, `code`, `using`, `async_using`, `nested`";

/// A parsed entry and the span of its key.
pub(super) struct Item {
    /// The span of the key.
    pub(super) span: Span,
    /// What the entry says.
    pub(super) kind: ItemKind,
}

/// The meaning of an [`Item`], before it is checked against where it appears.
pub(super) enum ItemKind {
    /// `crate = path`, container only.
    Crate(Path),
    /// `schema = path`, container only.
    Schema(Path),
    /// `no_async`, container only.
    NoAsync,
    /// `code = path`, attached to the `with` of the same attribute.
    Code(Path),
    /// A field rule.
    Rule(Box<RuleKind>),
}

/// Parses one entry.
pub(super) fn parse_item(input: ParseStream) -> syn::Result<Item> {
    let key = Ident::parse_any(input)?;
    let span = key.span();
    let kind = match key.to_string().as_str() {
        "crate" => ItemKind::Crate(parse_value(input)?),
        "schema" => ItemKind::Schema(parse_value(input)?),
        "no_async" => ItemKind::NoAsync,
        "code" => ItemKind::Code(parse_value(input)?),
        "range" => rule(parse_range(input, span)?),
        "length" => rule(parse_length(input, span)?),
        "one_of" => rule(parse_one_of(input, span)?),
        "non_empty" => rule(RuleKind::NonEmpty),
        "nested" => rule(RuleKind::Nested),
        "pattern" => rule(parse_pattern(input)?),
        "with" => rule(RuleKind::With {
            function: parse_value(input)?,
            code: None,
        }),
        "using" => rule(RuleKind::Using(parse_value(input)?)),
        "async_using" => rule(RuleKind::AsyncUsing(parse_value(input)?)),
        other => {
            return Err(syn::Error::new(
                span,
                format!("unknown `validate` key `{other}`; expected one of {KEYS}"),
            ));
        }
    };

    Ok(Item { span, kind })
}

/// Wraps a field rule; boxed because it dwarfs the other kinds.
fn rule(kind: RuleKind) -> ItemKind {
    ItemKind::Rule(Box::new(kind))
}

/// Parses `= value`.
fn parse_value<T: Parse>(input: ParseStream) -> syn::Result<T> {
    input.parse::<Token![=]>()?;

    input.parse()
}

/// Parses `= "regex"`, rejecting an invalid expression at the literal.
fn parse_pattern(input: ParseStream) -> syn::Result<RuleKind> {
    let source = parse_value::<LitStr>(input)?;

    check_pattern(&source)?;

    Ok(RuleKind::Pattern(source))
}

/// Parses `(min = a, max = b)`; at least one bound.
fn parse_range(input: ParseStream, span: Span) -> syn::Result<RuleKind> {
    let mut bounds = parse_bounds(input, span, "range", &["min", "max"])?;

    Ok(RuleKind::Range {
        min: take(&mut bounds, "min"),
        max: take(&mut bounds, "max"),
    })
}

/// Parses `(min = a, max = b)` or `(equal = n)`; at least one bound.
fn parse_length(input: ParseStream, span: Span) -> syn::Result<RuleKind> {
    let mut bounds = parse_bounds(input, span, "length", &["min", "max", "equal"])?;
    let equal = bounds.iter().find(|(key, _)| key == "equal");

    if let Some((key, _)) = equal
        && bounds.len() > 1
    {
        return Err(syn::Error::new(
            key.span(),
            "`equal` cannot be combined with `min` or `max`",
        ));
    }

    Ok(RuleKind::Length {
        min: take(&mut bounds, "min"),
        max: take(&mut bounds, "max"),
        equal: take(&mut bounds, "equal"),
    })
}

/// Parses `(lit, ...)`; at least one literal.
fn parse_one_of(input: ParseStream, span: Span) -> syn::Result<RuleKind> {
    let content = parenthesized_content(input)?;
    let mut errors = Errors::default();
    let values = parse_comma_list(&content, &mut errors, Expr::parse);

    for value in &values {
        if !is_literal(value) {
            errors.spanned(value, "`one_of` takes literals");
        }
    }

    if values.is_empty() {
        errors.at(span, "`one_of()` needs at least one literal");
    }

    errors.finish()?;

    Ok(RuleKind::OneOf(values))
}

/// Parses `(key = expr, ...)` with keys from `allowed`, each at most once and at least one.
fn parse_bounds(
    input: ParseStream,
    span: Span,
    rule: &str,
    allowed: &[&str],
) -> syn::Result<Vec<(Ident, Expr)>> {
    let content = parenthesized_content(input)?;
    let mut errors = Errors::default();
    let entries = parse_comma_list(&content, &mut errors, parse_bound);
    let mut bounds: Vec<(Ident, Expr)> = Vec::new();

    for (key, value) in entries {
        if !allowed.iter().any(|name| key == name) {
            errors.at(
                key.span(),
                format!("unknown `{rule}` key `{key}`; expected {}", either(allowed)),
            );
        } else if bounds.iter().any(|(seen, _)| *seen == key) {
            errors.at(key.span(), format!("duplicate `{key}` in `{rule}`"));
        } else {
            bounds.push((key, value));
        }
    }

    if bounds.is_empty() && errors.is_empty() {
        errors.at(span, format!("`{rule}()` needs {}", either(allowed)));
    }

    errors.finish()?;

    Ok(bounds)
}

/// `allowed` as backticked keys joined with `or`, such as `` `min` or `max` ``.
fn either(allowed: &[&str]) -> String {
    match allowed {
        [] => String::new(),
        [only] => format!("`{only}`"),
        [rest @ .., last] => {
            let rest: Vec<String> = rest.iter().map(|key| format!("`{key}`")).collect();

            format!("{} or `{last}`", rest.join(", "))
        }
    }
}

/// Parses `key = expr`.
fn parse_bound(input: ParseStream) -> syn::Result<(Ident, Expr)> {
    let key = Ident::parse_any(input)?;

    input.parse::<Token![=]>()?;

    Ok((key, input.parse()?))
}

/// Removes and returns the value of `name`.
fn take(bounds: &mut Vec<(Ident, Expr)>, name: &str) -> Option<Expr> {
    let index = bounds.iter().position(|(key, _)| key == name)?;

    Some(bounds.remove(index).1)
}

/// Enters the parentheses at the head of `input`.
fn parenthesized_content<'a>(input: ParseStream<'a>) -> syn::Result<ParseBuffer<'a>> {
    let content;

    parenthesized!(content in input);

    Ok(content)
}

/// Whether `expr` is a literal, possibly negated.
fn is_literal(expr: &Expr) -> bool {
    match expr {
        Expr::Lit(_) => true,
        Expr::Group(group) => is_literal(&group.expr),
        Expr::Unary(unary) => matches!(unary.op, UnOp::Neg(_)) && is_literal(&unary.expr),
        _ => false,
    }
}
