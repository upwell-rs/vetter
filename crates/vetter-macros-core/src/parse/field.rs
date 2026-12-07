//! Turning a field's `#[validate]` attributes into its ordered rules.

use proc_macro2::Span;
use syn::{Attribute, Path};

use super::attribute::{parse_attribute, validate_attributes};
use super::errors::Errors;
use super::item::{Item, ItemKind};
use crate::model::{Rule, RuleKind};

/// The rules of one field in source order, across all its attributes.
pub(super) fn parse_rules(attrs: &[Attribute], errors: &mut Errors) -> Vec<Rule> {
    let mut rules = Vec::new();

    for attr in validate_attributes(attrs) {
        let items = parse_attribute(attr, errors);

        rules.extend(attribute_rules(items, errors));
    }

    reject_duplicates(&rules, errors);

    rules
}

/// The rules of one attribute, with its `code` attached to its `with`.
fn attribute_rules(items: Vec<Item>, errors: &mut Errors) -> Vec<Rule> {
    let mut rules = Vec::new();
    let mut codes = Vec::new();

    for item in items {
        match item.kind {
            ItemKind::Crate(_) | ItemKind::Schema(_) | ItemKind::NoAsync => errors.at(
                item.span,
                "`crate`, `schema` and `no_async` are options of the type: put them on the struct",
            ),
            ItemKind::Code(path) => codes.push((item.span, path)),
            ItemKind::Rule(kind) => rules.push(Rule {
                span: item.span,
                kind: *kind,
            }),
        }
    }

    for (span, path) in codes {
        attach_code(&mut rules, span, path, errors);
    }

    rules
}

/// Sets `path` as the code of the attribute's only `with`.
fn attach_code(rules: &mut [Rule], span: Span, path: Path, errors: &mut Errors) {
    let mut withs = rules
        .iter_mut()
        .filter_map(|rule| match &mut rule.kind {
            RuleKind::With { code, .. } => Some(code),
            _ => None,
        })
        .collect::<Vec<_>>();

    match withs.as_mut_slice() {
        [] => errors.at(span, "`code` needs a `with` in the same attribute"),
        [code] if code.is_some() => errors.at(span, "duplicate `code` for this `with`"),
        [code] => **code = Some(path),
        _ => errors.at(
            span,
            "`code` is ambiguous with several `with` in one attribute: split them",
        ),
    }
}

/// Every rule but `with` may appear once per field.
fn reject_duplicates(rules: &[Rule], errors: &mut Errors) {
    for (index, rule) in rules.iter().enumerate() {
        let name = rule.kind.name();
        let repeated = !matches!(rule.kind, RuleKind::With { .. })
            && rules[..index]
                .iter()
                .any(|earlier| earlier.kind.name() == name);

        if repeated {
            errors.at(rule.span, format!("duplicate `{name}` rule on this field"));
        }
    }
}
