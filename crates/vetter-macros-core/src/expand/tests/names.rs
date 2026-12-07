use syn::{Generics, Type, parse_quote};

use super::super::names::{Params, option_inner, pascal};
use super::*;

#[test]
fn variant_names_are_pascal_case() {
    let cases = [
        ("check_bind", "CheckBind"),
        ("tls", "Tls"),
        ("r#type", "Type"),
        ("0", "Field0"),
        ("__private_check", "PrivateCheck"),
        ("already_Pascal", "AlreadyPascal"),
    ];

    for (name, expected) in cases {
        assert_eq!(pascal(name), expected, "pascal({name:?})");
    }
}

#[test]
fn option_is_recognised_by_its_paths() {
    let option: Type = parse_quote!(Option<u8>);
    let std_option: Type = parse_quote!(::std::option::Option<String>);
    let core_option: Type = parse_quote!(core::option::Option<&'a str>);
    let other: Type = parse_quote!(Vec<u8>);
    let lookalike: Type = parse_quote!(my::Option<u8>);

    assert_eq!(option_inner(&option).map(text).as_deref(), Some("u8"));
    assert_eq!(
        option_inner(&std_option).map(text).as_deref(),
        Some("String")
    );
    assert_eq!(
        option_inner(&core_option).map(text).as_deref(),
        Some("& 'a str")
    );
    assert!(option_inner(&other).is_none());
    assert!(option_inner(&lookalike).is_none());
}

#[test]
fn params_find_and_erase_the_struct_generics() {
    let generics: Generics = parse_quote!(<'a, T, const N: usize>);
    let params = Params::new(&generics);
    let borrowed: Type = parse_quote!(&'a [T; N]);
    let unrelated: Type = parse_quote!(&'static Vec<u8>);

    assert!(params.mentions_type(&borrowed));
    assert!(!params.mentions_type(&unrelated));
    assert_eq!(
        params.erase_lifetimes(&borrowed).to_string(),
        "& 'static [T ; N]"
    );
}

#[test]
fn params_bind_each_struct_lifetime_apart() {
    let generics: Generics = parse_quote!(<'a, 'b, T>);
    let params = Params::new(&generics);
    let borrowed: Type = parse_quote!(&'a Cow<'b, T>);
    let unrelated: Type = parse_quote!(&'static Vec<u8>);

    let (lifetimes, replaced) = params.bind_lifetimes(&borrowed);
    let (_, untouched) = params.bind_lifetimes(&unrelated);
    let (alone, _) = Params::new(&Generics::default()).bind_lifetimes(&unrelated);

    assert_eq!(text(&quote::quote!(#(#lifetimes),*)), "'__v0 , '__v1");
    assert_eq!(replaced.to_string(), "& '__v0 Cow < '__v1 , T >");
    assert_eq!(untouched.to_string(), "& 'static Vec < u8 >");
    assert_eq!(text(&quote::quote!(#(#alone),*)), "'__v0");
}

#[test]
fn params_find_the_struct_lifetimes_only() {
    let generics: Generics = parse_quote!(<'a, T>);
    let params = Params::new(&generics);
    let cases: [(Type, bool); 4] = [
        (parse_quote!(&'a Inner), true),
        (parse_quote!(Inner<'a>), true),
        (parse_quote!(&'static a::Inner), false),
        (parse_quote!(Vec<T>), false),
    ];

    for (ty, expected) in cases {
        assert_eq!(params.mentions_lifetime(&ty), expected, "{}", text(&ty));
    }
}
