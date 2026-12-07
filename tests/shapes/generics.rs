//! Generic structs: error sets parameterised over nested types, wrapped codes and `Builtin`.

use vetter::{Builtin, ErrorKind, ErrorSet, RuleTable, Validate, ValidateExt};

use super::{Page, PageCode, Req};

/// A generic wrapper with built-in rules only.
#[derive(Validate)]
struct Tagged<T: Clone> {
    #[validate(non_empty)]
    tag: String,
    value: T,
}

#[test]
fn generic_nested_fields_parameterise_the_error_set() {
    let page = Page {
        items: vec![
            Req { name: "ok" },
            Req {
                name: "far-too-long",
            },
        ],
        number: 1,
        labels: ["a"],
    };
    let error = page.validate().expect_err("second item too long");

    assert_eq!(error.path().to_string(), "items[1].name");
    assert_eq!(error.kind(), ErrorKind::Length);
    assert_eq!(Page::<Req<'static>, 1>::RULES.len(), 1);
}

#[test]
fn generic_codes_wrap_the_child_code() {
    /// A nested type with a code of its own.
    #[derive(Validate)]
    struct Leaf {
        #[validate(with = is_even)]
        value: u32,
    }

    fn is_even(value: &u32) -> bool {
        value.is_multiple_of(2)
    }

    let page = Page {
        items: vec![Leaf { value: 3 }],
        number: 0,
        labels: [],
    };
    let kind = page.validate().expect_err("odd").kind();

    assert_eq!(kind, ErrorKind::Custom(PageCode::Items(LeafCode::IsEven)));
}

#[test]
fn generic_types_without_codes_use_builtin() {
    fn builtin<T: RuleTable<Errors = Builtin>>() {}

    builtin::<Tagged<u8>>();
    builtin::<Req<'static>>();

    let empty = Tagged {
        tag: String::new(),
        value: 1_u8,
    };

    assert_eq!(
        empty.validate().expect_err("empty").kind(),
        ErrorKind::Length
    );
}

#[test]
fn error_sets_are_static() {
    fn is_static<E: ErrorSet + 'static>() {}

    is_static::<<Req<'_> as RuleTable>::Errors>();
    is_static::<<Page<Req<'_>, 0> as RuleTable>::Errors>();
}
