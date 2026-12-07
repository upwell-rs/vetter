use syn::parse_quote;

use super::*;

#[test]
fn builtin_only_types_emit_no_error_set() {
    let output = expanded(parse_quote! {
        struct Server {
            #[validate(range(min = 1))]
            port: u16,
        }
    });
    let source = output.to_string();

    file(output);
    assert!(source.contains("type Errors = :: vetter :: Builtin"));
    assert!(!source.contains("enum"));
}

#[test]
fn generated_codes_name_their_variants() {
    let output = expanded(parse_quote! {
        struct Server {
            #[validate(with = check_bind)]
            bind: String,
            #[validate(with = port_free, code = ServerCode::PortReserved)]
            port: u16,
            #[validate(nested)]
            tls: Option<Tls>,
        }
    });
    let source = output.to_string();

    file(output);
    assert!(source.contains("enum ServerErrors { }"));
    assert!(source.contains("CheckBind ,"));
    assert!(source.contains("ServerCode (ServerCode)"));
    assert!(source.contains("Tls (< < Option < Tls > as :: vetter :: RuleTable > :: Errors"));
}

#[test]
fn generic_nested_fields_add_error_set_parameters() {
    let output = expanded(parse_quote! {
        struct Page<T> {
            #[validate(nested)]
            items: Vec<T>,
        }
    });
    let source = output.to_string();

    file(output);
    assert!(source.contains("enum PageErrors < __VetterE0 >"));
    assert!(source.contains("Vec < T > : :: vetter :: RuleTable"));
}

#[test]
fn borrowed_nested_fields_keep_the_error_set_concrete_and_lift_outside_the_bounds() {
    let output = expanded(parse_quote! {
        struct Lines<'a, 'b> {
            #[validate(nested)]
            first: &'a Line<'b>,
            #[validate(nested)]
            rest: Line<'b>,
        }
    });
    let source = output.to_string();

    file(output);
    assert!(source.contains("enum LinesErrors { }"));
    assert!(source.contains("type Errors = LinesErrors ;"));
    assert!(source.contains(
        "First (< < & 'static Line < 'static > as :: vetter :: RuleTable > :: Errors as"
    ));
    assert!(source.contains(
        "const __VETTER_CODE_0 : fn (< < & 'a Line < 'b > as :: vetter :: RuleTable > :: Errors"
    ));
    assert!(source.contains("= LinesCode :: First ;"));
    assert!(
        source.contains("map_errors (Self :: __VETTER_CODE_1 , Self :: __VETTER_UNAVAILABLE_1)")
    );
    assert!(!source.contains("Line < 'b > : :: vetter :: RuleTable"));
}

#[test]
fn validators_bound_every_item_unless_their_types_borrow() {
    let source = expanded(parse_quote! {
        struct Note<'a> {
            #[validate(using = Known)]
            sku: Option<String>,
            #[validate(using = Calm)]
            text: &'a str,
        }
    })
    .to_string();

    assert!(source.contains("enum NoteCode where Known : :: vetter :: Validator < String >"));
    assert!(source.contains("validate_with :: < _ , String , _ >"));
    assert!(!source.contains("Calm : :: vetter :: Validator"));
}
