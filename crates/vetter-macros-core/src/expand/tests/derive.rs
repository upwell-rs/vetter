use syn::parse_quote;

use super::*;

#[test]
fn the_crate_option_roots_every_path() {
    let source = expanded(parse_quote! {
        #[validate(crate = ::facade::vetter, schema = whole)]
        struct Form<'a, T> {
            #[validate(length(min = 1), non_empty, pattern = "[a-z]+")]
            name: String,
            #[validate(range(min = 1, max = 9), one_of(1, 2, 3))]
            count: u8,
            #[validate(one_of("a", "b"), length(equal = 1))]
            letter: Option<&'a str>,
            #[validate(with = check, code = FormCode::Bad)]
            #[validate(with = plain)]
            note: u8,
            #[validate(using = Known, async_using = Remote)]
            sku: String,
            #[validate(nested)]
            inner: Inner,
            #[validate(nested)]
            borrowed: Option<&'a Inner>,
            #[validate(nested)]
            items: Vec<T>,
        }
    });
    let text = source.to_string();

    file(source);
    assert!(text.contains(":: facade :: vetter :: Validate"));
    assert!(text.contains(":: facade :: vetter :: __private :: async_using"));
    assert!(text.contains(":: facade :: vetter :: __private :: pattern"));
    assert!(
        !text
            .replace(":: facade :: vetter", "")
            .contains(":: vetter")
    );
}

#[test]
fn output_carries_no_cfg_and_gates_async_through_vetter() {
    let source = expanded(parse_quote! {
        #[validate(schema = whole)]
        struct Everything<'a> {
            #[validate(range(max = 3), one_of(1, 2))]
            small: u8,
            #[validate(length(max = 8), one_of("a"), non_empty, pattern = "^a$")]
            name: &'a str,
            #[validate(with = check, using = Known)]
            known: Option<String>,
            #[validate(nested)]
            inner: Inner,
        }
    })
    .to_string();

    assert!(!source.contains("cfg"));
    assert!(source.contains(":: vetter :: __private :: if_async ! { impl"));
    assert!(source.contains("AsyncChecks"));
}

#[test]
fn generated_consts_are_hidden_from_docs() {
    let source = expanded(parse_quote! {
        struct Lines<'a, 'b> {
            #[validate(range(max = 3))]
            small: u8,
            #[validate(nested)]
            first: &'a Line<'b>,
        }
    })
    .to_string();
    let consts = source.matches("const __VETTER_").count();
    let hidden = source.matches("# [doc (hidden)] const __VETTER_").count();

    assert!(source.contains("const __VETTER_RULE_0"));
    assert!(source.contains("const __VETTER_CODE_0"));
    assert!(source.contains("const __VETTER_UNAVAILABLE_0"));
    assert_eq!(hidden, consts);
}

#[test]
fn async_checks_bound_the_context_by_resolve_alone_and_thread_the_permits_and_the_proof() {
    let lookup = expanded(parse_quote! {
        struct Order {
            #[validate(length(min = 1), async_using = Known)]
            sku: String,
            #[validate(nested)]
            items: Vec<Item>,
        }
    });
    let plain = expanded(parse_quote! {
        struct Page {
            #[validate(nested)]
            items: Vec<Item>,
        }
    });
    let lookup_source = lookup.to_string();
    let plain_source = plain.to_string();

    file(lookup);
    file(plain);
    assert!(lookup_source.contains(":: vetter :: __private :: async_using ! { }"));
    assert!(lookup_source.contains("__Cx : :: vetter :: Resolve < Known >"));
    assert!(lookup_source.contains("validate_async_with :: < _ , String , _ > (__permits ,"));
    assert!(lookup_source.contains(
        "enum OrderCode where Known : :: vetter :: __private :: AsyncValidator < String >"
    ));
    assert!(
        lookup_source.contains("check_each_async_in (& self . items , __cx , __permits , __from)")
    );
    assert!(lookup_source.contains("__passed : :: vetter :: SyncPassed"));
    assert!(
        lookup_source.contains("check_async_in (& self . items , __cx , __permits , __passed)")
    );
    assert!(lookup_source.contains("const EMPTY : bool = false ;"));
    assert!(lookup_source.contains("if __open0"));
    assert!(!plain_source.contains("Resolve"));
    assert!(!plain_source.contains("async_using"));
    assert!(plain_source.contains(
        "const EMPTY : bool = < Vec < Item > as :: vetter :: AsyncChecks < __Cx >> :: EMPTY ;"
    ));
}

#[test]
fn async_checks_stream_positioned_units_with_the_sync_ones_merged_first() {
    let lookup = expanded(parse_quote! {
        struct Order {
            #[validate(length(min = 1), async_using = Known)]
            sku: String,
            #[validate(nested)]
            items: Vec<Item>,
            #[validate(range(min = 1))]
            qty: u32,
        }
    });
    let source = lookup.to_string();
    let mut parts = source.split("fn check_each_async_in");
    let all = parts.next().expect("the collecting walk");
    let each = parts.next().expect("the streaming walk");

    file(lookup);
    assert!(all.contains(
        ":: vetter :: __private :: collected (:: vetter :: AsyncChecks :: < __Cx > :: \
         check_each_async_in (self , __cx , __permits , :: vetter :: __private :: Position :: \
         FIRST ,) . 0 ,)"
    ));
    assert!(each.contains("mut __position : :: vetter :: __private :: Position"));
    assert!(each.contains(
        "Stream < Item = (:: core :: primitive :: usize , :: vetter :: ValidationError <"
    ));
    assert!(each.contains("check_each_async_in (& self . items , __cx , __permits , __from)"));
    assert!(each.contains(":: vetter :: __private :: errors (& mut __position , __own0)"));
    assert!(each.contains(":: vetter :: __private :: finished (& mut __position , async move {"));
    assert!(each.contains(":: vetter :: __private :: nested (& mut __position , move | __from |"));
    assert!(each.contains(
        "(:: vetter :: __private :: merge2 (__unit0 , :: vetter :: __private :: merge2 (__unit3 , \
         :: vetter :: __private :: merge2 (__unit1 , __unit2)))"
    ));
    assert!(each.contains("if __open0"));
    assert!(!source.contains("all2"));
}

#[test]
fn every_field_is_bound_sync_higher_ranked() {
    let source = expanded(parse_quote! {
        struct Borrowed<'a, T> {
            #[validate(non_empty)]
            name: &'a str,
            cells: &'a Cell<T>,
            shared: Rc<str>,
        }
    })
    .to_string();

    assert!(source.contains("for < '__v0 > & '__v0 str : :: core :: marker :: Sync"));
    assert!(source.contains("for < '__v0 > & '__v0 Cell < T > : :: core :: marker :: Sync"));
    assert!(source.contains("for < '__v0 > Rc < str > : :: core :: marker :: Sync"));
}

#[test]
fn no_async_emits_no_async_impl() {
    let source = expanded(parse_quote! {
        #[validate(no_async)]
        struct Local {
            #[validate(non_empty)]
            name: Rc<str>,
        }
    })
    .to_string();

    assert!(!source.contains("if_async"));
    assert!(!source.contains("AsyncChecks"));
}

#[test]
fn pattern_is_anchored_but_reported_as_written() {
    let source = expanded(parse_quote! {
        struct Slug {
            #[validate(pattern = "[a-z]+")]
            slug: String,
        }
    })
    .to_string();

    assert!(source.contains(r#"pattern ! ("[a-z]+" , "^(?:[a-z]+)$")"#));
    assert!(source.contains(r#"Constraint :: Pattern ("[a-z]+")"#));
}

#[test]
fn codegen_rejections() {
    let single_segment = message(parse_quote! {
        struct Form {
            #[validate(with = check, code = Reserved)]
            port: u16,
        }
    });
    let recursive = message(parse_quote! {
        struct Node {
            #[validate(nested)]
            next: Option<Box<Self>>,
        }
    });
    let generic_validator = message(parse_quote! {
        struct Wrapper<T> {
            #[validate(using = Known)]
            value: T,
        }
    });
    let unnamed_validator = message(parse_quote! {
        struct Form {
            #[validate(using = [u8; 2])]
            value: String,
        }
    });

    let same_function_name = message(parse_quote! {
        struct Form {
            #[validate(with = a::check)]
            first: u16,
            #[validate(with = b::check)]
            second: u16,
        }
    });

    assert!(single_segment.contains("`Type::Variant`"));
    assert!(same_function_name.contains("the variant `Check` with different contents"));
    assert!(recursive.contains("own type"));
    assert!(generic_validator.contains("generic parameters"));
    assert!(unnamed_validator.contains("type path"));
}

#[test]
fn one_of_literal_kinds_must_agree() {
    let mixed = message(parse_quote! {
        struct Form {
            #[validate(one_of("a", 'b'))]
            value: String,
        }
    });
    let float = message(parse_quote! {
        struct Form {
            #[validate(one_of(1.5))]
            value: f64,
        }
    });
    let negative = expanded(parse_quote! {
        struct Form {
            #[validate(one_of(-1, 1))]
            value: i8,
        }
    });

    assert!(mixed.contains("must all be strings, all chars or all integers"));
    assert!(float.contains("floats and bools"));
    file(negative);
}

#[test]
fn derive_code_implements_the_code_traits() {
    let input: DeriveInput = parse_quote! {
        enum Reason { Banned, Expired }
    };
    let output = expand_code(&input).expect("a fieldless enum");
    let source = output.to_string();

    file(output);

    for trait_name in [
        "Clone",
        "Copy",
        "PartialEq",
        "Eq",
        "Hash",
        "Debug",
        ":: vetter :: Code",
    ] {
        assert!(source.contains(trait_name), "missing `{trait_name}`");
    }

    assert!(
        expand_code(&parse_quote!(
            struct Plain;
        ))
        .is_err()
    );
}

#[test]
fn derive_code_takes_the_crate_option() {
    let input: DeriveInput = parse_quote! {
        #[validate(crate = ::facade::vetter)]
        enum Reason { Banned }
    };
    let rejected: DeriveInput = parse_quote! {
        #[validate(crate = a, crate = b, non_empty)]
        enum Reason { Banned }
    };
    let source = expand_code(&input).expect("a fieldless enum").to_string();
    let errors: Vec<String> = expand_code(&rejected)
        .expect_err("only one `crate`")
        .into_iter()
        .map(|error| error.to_string())
        .collect();

    assert!(source.contains(":: facade :: vetter :: Code for Reason"));
    assert!(
        !source
            .replace(":: facade :: vetter", "")
            .contains(":: vetter")
    );
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors[0].contains("duplicate `crate`"));
    assert!(errors[1].contains("`Code` takes `crate = path` only"));
}
