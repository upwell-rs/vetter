//! Tuple and unit structs, bounds written as constants, and numbers behind pointers.

use std::rc::Rc;

use vetter::{Constraint, ErrorKind, Number, RuleTable, Validate, ValidateExt};

/// A tuple struct.
#[derive(Validate)]
struct Port(
    #[validate(range(min = 1))] u16,
    #[validate(one_of('a', 'b'))] char,
);

/// The lowest port [`Bounded`] accepts.
const MIN_PORT: u16 = 1024;

/// Bounds written as constants, a const generic and expressions over them.
#[derive(Validate)]
struct Bounded<const N: usize> {
    #[validate(range(min = MIN_PORT, max = u16::MAX - 1))]
    port: u16,
    #[validate(length(max = N))]
    tags: Vec<String>,
    #[validate(length(equal = N * 2))]
    code: String,
}

/// A unit struct: nothing to check.
#[derive(Validate)]
struct Marker;

/// Numbers behind pointers and options, plus integer `one_of`.
#[derive(Validate)]
struct Numbers {
    #[validate(range(min = -5, max = 5))]
    signed: Box<i64>,
    #[validate(range(min = 0.5))]
    ratio: Rc<f64>,
    #[validate(one_of(80, 443u16))]
    port: Option<u16>,
    #[validate(one_of(-1, 1))]
    sign: i8,
}

#[test]
fn tuple_fields_are_named_by_index() {
    let errors = Port(0, 'z').validate_all().expect_err("both fail");
    let paths: Vec<String> = errors.iter().map(|e| e.path().to_string()).collect();

    assert!(Port(80, 'a').validate().is_ok());
    assert_eq!(paths, ["0", "1"]);
    assert_eq!(Port::RULES.len(), 2);
    assert_eq!(Port::RULES[1].field, "1");
}

#[test]
fn bounds_may_be_constants_and_const_generics() {
    let rules = Bounded::<2>::RULES;
    let constraints: Vec<_> = rules.iter().map(|entry| entry.constraint).collect();
    let valid = Bounded::<2> {
        port: 8080,
        tags: vec!["a".to_owned()],
        code: "abcd".to_owned(),
    };
    let invalid = Bounded::<2> {
        port: 80,
        tags: vec!["a".to_owned(); 3],
        code: "abc".to_owned(),
    };

    let errors = invalid.validate_all().expect_err("all three fail");

    assert_eq!(
        constraints,
        [
            Constraint::Range {
                min: Some(Number::UInt(1024)),
                max: Some(Number::UInt(65534)),
            },
            Constraint::Length {
                min: None,
                max: Some(2),
            },
            Constraint::Length {
                min: Some(4),
                max: Some(4),
            },
        ]
    );
    assert!(valid.validate_all().is_ok());
    assert_eq!(errors.len(), 3);
    assert_eq!(
        Bounded::<5>::RULES[1].constraint,
        Constraint::Length {
            min: None,
            max: Some(5),
        }
    );
}

#[test]
fn unit_struct_always_passes() {
    assert!(Marker.validate().is_ok());
    assert!(Marker.validate_all().is_ok());
    assert!(Marker::RULES.is_empty());
}

#[test]
fn numbers_compare_through_pointers_and_options() {
    let valid = Numbers {
        signed: Box::new(-5),
        ratio: Rc::new(0.5),
        port: None,
        sign: -1,
    };
    let invalid = Numbers {
        signed: Box::new(6),
        ratio: Rc::new(f64::NAN),
        port: Some(8080),
        sign: 0,
    };
    let kinds: Vec<_> = invalid
        .validate_all()
        .expect_err("all fail")
        .iter()
        .map(|error| error.kind())
        .collect();

    assert!(valid.validate_all().is_ok());
    assert!(
        Numbers {
            port: Some(443),
            ..valid
        }
        .validate()
        .is_ok()
    );
    assert_eq!(
        kinds,
        [
            ErrorKind::Range,
            ErrorKind::Range,
            ErrorKind::OneOf,
            ErrorKind::OneOf
        ]
    );
}
