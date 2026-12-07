//! Struct shapes the derive supports: lifetimes, generics, tuple and unit structs, and every
//! string and pointer type the rules forward through.

#![cfg(feature = "derive")]
#![allow(dead_code)]

#[path = "shapes/generics.rs"]
mod generics;
#[path = "shapes/not_sync.rs"]
mod not_sync;
#[path = "shapes/structs.rs"]
mod structs;

use std::borrow::Cow;
use std::sync::Arc;

use vetter::{ErrorKind, Validate, ValidateExt};

/// Borrowed request data.
#[derive(Validate)]
struct Req<'a> {
    #[validate(length(max = 8))]
    name: &'a str,
}

/// A generic page of nested items: its error set is generic over theirs.
#[derive(Validate)]
struct Page<T, const N: usize> {
    #[validate(nested)]
    items: Vec<T>,
    #[validate(range(max = 3))]
    number: u8,
    labels: [&'static str; N],
}

/// Every string type the rules work on, each with the same rules.
#[derive(Validate)]
struct Names<'a> {
    #[validate(length(min = 2, max = 4), one_of("ab", "abc"), with = letters)]
    owned: String,
    #[validate(length(min = 2, max = 4), one_of("ab", "abc"), with = letters)]
    borrowed: &'a str,
    #[validate(length(min = 2, max = 4), one_of("ab", "abc"), with = letters)]
    cow: Cow<'a, str>,
    #[validate(length(min = 2, max = 4), one_of("ab", "abc"), with = letters)]
    boxed: Box<str>,
    #[validate(length(min = 2, max = 4), one_of("ab", "abc"), with = letters)]
    shared: Arc<str>,
}

/// Whether the string holds letters only, whatever its type.
fn letters<T: AsRef<str> + ?Sized>(value: &T) -> bool {
    value.as_ref().chars().all(char::is_alphabetic)
}

fn names(value: &'static str) -> Names<'static> {
    Names {
        owned: value.to_owned(),
        borrowed: value,
        cow: Cow::Borrowed(value),
        boxed: value.into(),
        shared: value.into(),
    }
}

#[test]
fn lifetimes_are_supported() {
    let long = String::from("much-too-long");

    assert!(Req { name: "short" }.validate().is_ok());
    assert_eq!(
        Req { name: &long }
            .validate()
            .expect_err("too long")
            .path()
            .to_string(),
        "name"
    );
}

#[test]
fn rules_work_identically_on_every_string_type() {
    let failing = names("abcd").validate_all().expect_err("not one of");
    let short = names("a").validate_all().expect_err("too short");
    let digits = names("ab1")
        .validate_all()
        .expect_err("not one of, not letters");
    let digit_kinds: Vec<_> = digits.iter().map(|error| error.kind()).collect();

    assert!(names("abc").validate_all().is_ok());
    assert_eq!(failing.len(), 5);
    assert!(failing.iter().all(|error| error.kind() == ErrorKind::OneOf));
    assert_eq!(short.len(), 10);
    assert_eq!(
        digit_kinds,
        [ErrorKind::OneOf, ErrorKind::Custom(NamesCode::Letters)].repeat(5)
    );
}
