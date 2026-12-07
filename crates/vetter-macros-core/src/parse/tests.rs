use quote::ToTokens;
use syn::{DeriveInput, Expr, Member, parse_quote};

use super::*;
use crate::model::{Container, RuleKind};

fn parsed(input: DeriveInput) -> Container {
    parse_validate(&input).unwrap_or_else(|error| panic!("expected success: {error}"))
}

fn messages(input: DeriveInput) -> Vec<String> {
    match parse_validate(&input) {
        Ok(_) => panic!("expected an error"),
        Err(error) => error.into_iter().map(|error| error.to_string()).collect(),
    }
}

fn text(tokens: &impl ToTokens) -> String {
    tokens.to_token_stream().to_string()
}

fn opt(expr: Option<&Expr>) -> Option<String> {
    expr.map(text)
}

#[test]
fn container_defaults_and_options() {
    let plain = parsed(parse_quote! { pub struct Plain { a: u8 } });
    let custom = parsed(parse_quote! {
        #[validate(crate = ::my::vetter, schema = a::one)]
        #[validate(schema = b::two)]
        struct Custom<'a, T> { a: &'a T }
    });

    assert_eq!(text(&plain.crate_path), ":: vetter");
    assert!(plain.schema.is_empty());
    assert_eq!(text(&plain.vis), "pub");
    assert_eq!(text(&custom.crate_path), ":: my :: vetter");
    assert_eq!(
        custom.schema.iter().map(text).collect::<Vec<_>>(),
        ["a :: one", "b :: two"]
    );
    assert_eq!(custom.ident, "Custom");
    assert_eq!(custom.generics.params.len(), 2);
}

#[test]
fn named_and_tuple_fields_have_members_and_names() {
    let named = parsed(parse_quote! { struct S { r#type: String, port: u16 } });
    let tuple = parsed(parse_quote! { struct T(String, #[validate(non_empty)] Vec<u8>); });

    assert_eq!(named.fields[0].name, "type");
    assert_eq!(named.fields[1].name, "port");
    assert!(matches!(&named.fields[1].member, Member::Named(ident) if ident == "port"));
    assert_eq!(text(&named.fields[1].ty), "u16");
    assert_eq!(tuple.fields[0].name, "0");
    assert_eq!(tuple.fields[1].name, "1");
    assert!(matches!(&tuple.fields[1].member, Member::Unnamed(index) if index.index == 1));
    assert!(tuple.fields[0].rules.is_empty());
    assert_eq!(tuple.fields[1].rules.len(), 1);
}

#[test]
fn unit_struct_has_no_fields() {
    assert!(parsed(parse_quote! { struct U; }).fields.is_empty());
}

#[test]
fn every_value_rule_parses_in_order_across_attributes() {
    let container = parsed(parse_quote! {
        struct S {
            #[validate(range(min = 1, max = 65535), length(equal = 3))]
            #[validate(one_of("a", "b", -1), non_empty, pattern = "^a+$")]
            #[validate(with = check, code = Code::Bad)]
            #[validate(with = other)]
            #[validate(using = Vec<u8>, nested)]
            field: u16,
        }
    });
    let rules = &container.fields[0].rules;
    let names = rules
        .iter()
        .map(|rule| rule.kind.name())
        .collect::<Vec<_>>();

    assert_eq!(
        names,
        [
            "range",
            "length",
            "one_of",
            "non_empty",
            "pattern",
            "with",
            "with",
            "using",
            "nested"
        ]
    );
    assert!(matches!(
        &rules[0].kind,
        RuleKind::Range { min, max } if opt(min.as_ref()).as_deref() == Some("1") && opt(max.as_ref()).as_deref() == Some("65535")
    ));
    assert!(matches!(
        &rules[1].kind,
        RuleKind::Length { min: None, max: None, equal: Some(equal) } if text(equal) == "3"
    ));
    assert!(matches!(&rules[2].kind, RuleKind::OneOf(values) if values.len() == 3));
    assert!(matches!(&rules[4].kind, RuleKind::Pattern(lit) if lit.value() == "^a+$"));
    assert!(matches!(
        &rules[5].kind,
        RuleKind::With { function, code: Some(code) } if text(function) == "check" && text(code) == "Code :: Bad"
    ));
    assert!(matches!(&rules[6].kind, RuleKind::With { code: None, .. }));
    assert!(matches!(&rules[7].kind, RuleKind::Using(ty) if text(ty) == "Vec < u8 >"));
}

#[test]
fn half_open_bounds_are_accepted() {
    let container = parsed(parse_quote! {
        struct S {
            #[validate(range(min = 0), length(max = N))]
            a: u8,
        }
    });
    let rules = &container.fields[0].rules;

    assert!(matches!(
        &rules[0].kind,
        RuleKind::Range {
            min: Some(_),
            max: None
        }
    ));
    assert!(matches!(
        &rules[1].kind,
        RuleKind::Length {
            min: None,
            max: Some(_),
            equal: None
        }
    ));
}

#[test]
fn async_using_parses_whatever_the_features() {
    let container = parsed(parse_quote! { struct S { #[validate(async_using = Db)] a: u8 } });

    assert!(
        matches!(&container.fields[0].rules[0].kind, RuleKind::AsyncUsing(ty) if text(ty) == "Db")
    );
}

#[test]
fn no_async_is_a_type_option_that_excludes_async_using() {
    let container = parsed(parse_quote! {
        #[validate(no_async)]
        struct S { #[validate(non_empty)] a: String }
    });
    let errors = messages(parse_quote! {
        #[validate(no_async, no_async)]
        struct S {
            #[validate(no_async)]
            a: u8,
            #[validate(async_using = Db)]
            b: u8,
        }
    });

    assert!(container.no_async.is_some());
    assert!(parsed(parse_quote! { struct S; }).no_async.is_none());
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors[0].contains("duplicate `no_async`"));
    assert!(errors[1].contains("options of the type"));
    assert!(errors[2].contains("`async_using` cannot run on a type with `no_async`"));
}

#[cfg(feature = "regex")]
#[test]
fn invalid_patterns_are_rejected_at_the_literal_and_verbose_comments_are_not() {
    let errors = messages(parse_quote! {
        struct S {
            #[validate(pattern = "a)(b")]
            a: String,
            #[validate(pattern = "(?x)a # comment")]
            b: String,
            #[validate(pattern = "[a-z]+")]
            c: String,
        }
    });

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("invalid `pattern`"));
    assert!(errors[0].contains("unopened group"), "{errors:?}");
}

#[test]
fn unknown_keys_are_rejected_with_the_valid_ones() {
    let errors = messages(parse_quote! {
        struct S { #[validate(rnage(min = 1), non_empty)] a: u8 }
    });

    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("unknown `validate` key `rnage`"));
    assert!(errors[0].contains("`range`"));
}

#[test]
fn bad_bounds_are_rejected() {
    let errors = messages(parse_quote! {
        struct S {
            #[validate(range())]
            a: u8,
            #[validate(length())]
            b: u8,
            #[validate(range(min = 1, min = 2))]
            c: u8,
            #[validate(range(low = 1))]
            d: u8,
            #[validate(length(equal = 1, max = 2))]
            e: u8,
            #[validate(one_of())]
            f: u8,
            #[validate(one_of(x))]
            g: u8,
        }
    });

    assert_eq!(errors.len(), 7, "{errors:?}");
    assert!(errors[0].contains("`range()` needs `min` or `max`"));
    assert!(errors[1].contains("`length()` needs `min`, `max` or `equal`"));
    assert!(errors[2].contains("duplicate `min`"));
    assert!(errors[3].contains("unknown `range` key `low`; expected `min` or `max`"));
    assert!(errors[4].contains("`equal` cannot be combined"));
    assert!(errors[5].contains("`one_of()` needs at least one literal"));
    assert!(errors[6].contains("`one_of` takes literals"));
}

#[test]
fn duplicate_rules_are_rejected_across_attributes() {
    let errors = messages(parse_quote! {
        struct S {
            #[validate(non_empty, pattern = "a")]
            #[validate(non_empty, pattern = "b", with = f, with = g)]
            a: String,
        }
    });

    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors[0].contains("duplicate `non_empty`"));
    assert!(errors[1].contains("duplicate `pattern`"));
}

#[test]
fn nested_may_share_an_attribute_with_value_rules() {
    let container = parsed(parse_quote! {
        struct S { #[validate(nested, length(min = 1), with = f, using = Db)] a: Vec<u8> }
    });
    let names = container.fields[0]
        .rules
        .iter()
        .map(|rule| rule.kind.name())
        .collect::<Vec<_>>();

    assert_eq!(names, ["nested", "length", "with", "using"]);
}

#[test]
fn code_needs_exactly_one_with_in_its_attribute() {
    let errors = messages(parse_quote! {
        struct S {
            #[validate(code = A)]
            a: u8,
            #[validate(with = f, code = A, code = B)]
            b: u8,
            #[validate(with = f, with = g, code = A)]
            c: u8,
        }
    });

    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors[0].contains("`code` needs a `with`"));
    assert!(errors[1].contains("duplicate `code`"));
    assert!(errors[2].contains("ambiguous"));
}

#[test]
fn options_and_rules_are_kept_on_their_own_level() {
    let errors = messages(parse_quote! {
        #[validate(crate = a, crate = b, non_empty, code = X)]
        struct S { #[validate(crate = a, schema = f)] a: u8 }
    });

    assert_eq!(errors.len(), 5, "{errors:?}");
    assert!(errors[0].contains("duplicate `crate`"));
    assert!(errors[1].contains("`non_empty` is a field rule"));
    assert!(errors[2].contains("`code` belongs next to `with`"));
    assert!(errors[3].contains("options of the type"));
    assert!(errors[4].contains("options of the type"));
}

#[test]
fn malformed_attributes_are_rejected() {
    let errors = messages(parse_quote! {
        struct S {
            #[validate]
            a: u8,
            #[validate(pattern = 5)]
            b: u8,
            #[validate(non_empty nested)]
            c: u8,
            #[validate(with)]
            d: u8,
        }
    });

    assert_eq!(errors.len(), 4, "{errors:?}");
    assert!(errors[0].contains("expected attribute arguments in parentheses"));
    assert!(errors[1].contains("expected string literal"));
    assert!(errors[2].contains("expected `,`"));
    assert!(errors[3].contains("expected `=`"));
}

#[test]
fn errors_are_combined_across_fields_and_attributes() {
    let errors = messages(parse_quote! {
        #[validate(bogus)]
        struct S {
            #[validate(range())]
            a: u8,
            #[validate(also_bogus, non_empty, non_empty)]
            b: u8,
        }
    });

    assert_eq!(errors.len(), 4, "{errors:?}");
    assert!(errors[0].contains("unknown `validate` key `bogus`"));
    assert!(errors[1].contains("`range()` needs"));
    assert!(errors[2].contains("unknown `validate` key `also_bogus`"));
    assert!(errors[3].contains("duplicate `non_empty`"));
}

#[test]
fn enums_and_unions_are_rejected() {
    let enum_errors = messages(parse_quote! { enum E { A } });
    let union_errors = messages(parse_quote! { union U { a: u8 } });

    assert_eq!(enum_errors.len(), 1);
    assert!(enum_errors[0].contains("enums are not supported yet"));
    assert_eq!(union_errors.len(), 1);
    assert!(union_errors[0].contains("unions are not supported yet"));
}

#[test]
fn code_enum_lists_its_variants() {
    let input: DeriveInput = parse_quote! { pub enum OrderCode { PortReserved, Taken } };
    let code = parse_code(&input).expect("a fieldless enum parses");

    assert_eq!(code.ident, "OrderCode");
    assert_eq!(code.variants, ["PortReserved", "Taken"]);
    assert_eq!(text(&code.vis), "pub");
}

#[test]
fn code_rejects_everything_but_fieldless_enums() {
    let with_fields: DeriveInput = parse_quote! { enum E { A(u8), B { x: u8 }, C } };
    let strukt: DeriveInput = parse_quote! { struct S; };
    let union: DeriveInput = parse_quote! { union U { a: u8 } };

    let fields_error = parse_code(&with_fields).err().expect("fields are rejected");
    let struct_error = parse_code(&strukt).err().expect("structs are rejected");
    let union_error = parse_code(&union).err().expect("unions are rejected");

    let fields_errors: Vec<String> = fields_error
        .into_iter()
        .map(|error| error.to_string())
        .collect();

    assert_eq!(fields_errors.len(), 2, "{fields_errors:?}");
    assert!(
        fields_errors
            .iter()
            .all(|error| error.contains("`Code` variants cannot hold fields"))
    );
    assert!(struct_error.to_string().contains("fieldless enums only"));
    assert!(union_error.to_string().contains("fieldless enums only"));
}
