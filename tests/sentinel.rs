//! A secret-looking value fails every built-in rule, and never shows in an error's `Display`
//! or `Debug`.

#![cfg(feature = "derive")]

use std::error::Error;
use std::fmt;

use vetter::{
    ErrorKind, NoCode, Outcome, Resolve, ResolveError, Validate, ValidationError, Validator,
};

const SECRET: &str = "hunter2-S3CR3T";
const SECRET_NUMBER: u64 = 987_654_321;
const SECRET_PORT: u16 = 31_337;
const SECRET_CHAR: char = 'Ж';

/// A validator that rejects every value, and whose failure names no value either.
struct Reject;

/// Never happens.
#[derive(Debug)]
struct Never;

impl fmt::Display for Never {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("never")
    }
}

impl Error for Never {}

impl Validator<String> for Reject {
    type Error = Never;
    type Code = NoCode;

    fn validate(&self, _value: &String) -> Result<(), Outcome<Never>> {
        Err(Outcome::Invalid(ErrorKind::Other))
    }
}

/// Hands out [`Reject`].
struct Cx;

impl Resolve<Reject> for Cx {
    fn resolve(&self) -> Result<Reject, ResolveError> {
        Ok(Reject)
    }
}

/// A nested child holding the secret too.
#[derive(Validate)]
struct Inner {
    #[validate(length(max = 4))]
    secret: String,
    #[validate(range(max = 10))]
    number: u64,
}

/// Every field holds the secret, and every rule rejects it.
#[derive(Validate)]
#[validate(schema = reject_all)]
struct Credentials {
    #[validate(length(max = 4))]
    length: String,
    #[validate(one_of("a", "b"))]
    one_of: String,
    #[validate(with = never)]
    with: String,
    #[validate(using = Reject)]
    using: String,
    #[validate(non_empty)]
    non_empty: Vec<String>,
    #[validate(range(max = 10))]
    range: u64,
    #[validate(one_of(80, 443))]
    port: u16,
    #[validate(one_of('a'))]
    letter: char,
    #[validate(nested)]
    inner: Option<Box<Inner>>,
}

fn never(_: &str) -> bool {
    false
}

fn reject_all(_: &Credentials) -> Result<(), ValidationError<CredentialsErrors>> {
    Err(ValidationError::invalid(ErrorKind::Other, "reject_all"))
}

fn credentials(inner: Option<Box<Inner>>) -> Credentials {
    Credentials {
        length: SECRET.to_owned(),
        one_of: SECRET.to_owned(),
        with: SECRET.to_owned(),
        using: SECRET.to_owned(),
        non_empty: Vec::new(),
        range: SECRET_NUMBER,
        port: SECRET_PORT,
        letter: SECRET_CHAR,
        inner,
    }
}

fn assert_hidden(text: &str) {
    let needles = [
        SECRET.to_owned(),
        SECRET_NUMBER.to_string(),
        SECRET_PORT.to_string(),
        SECRET_CHAR.to_string(),
    ];

    for needle in needles {
        assert!(!text.contains(&needle), "`{needle}` leaked into: {text}");
    }
}

#[test]
fn no_error_prints_the_value() {
    let inner = Inner {
        secret: SECRET.to_owned(),
        number: SECRET_NUMBER,
    };
    let value = credentials(Some(Box::new(inner)));

    let errors = value.validate_all_in(&Cx).expect_err("everything fails");
    let first = value.validate_in(&Cx).expect_err("everything fails");

    assert_eq!(errors.len(), 11);
    assert_hidden(&errors.to_string());
    assert_hidden(&format!("{errors:?}"));
    assert_hidden(&first.to_string());
    assert_hidden(&format!("{first:?}"));
}

#[test]
fn every_rule_kind_was_exercised() {
    let errors = credentials(None).validate_all_in(&Cx).expect_err("fails");
    let rules: Vec<&str> = errors.iter().map(ValidationError::rule).collect();

    assert_eq!(
        rules,
        [
            "length",
            "one_of",
            "never",
            "Reject",
            "non_empty",
            "range",
            "one_of",
            "one_of",
            "reject_all"
        ]
    );
}

#[cfg(feature = "regex")]
#[test]
fn pattern_errors_name_the_pattern_not_the_value() {
    #[derive(Validate)]
    struct Token {
        #[validate(pattern = "^[0-9]+$")]
        value: String,
    }

    let token = Token {
        value: SECRET.to_owned(),
    };

    let error = token.validate_in(&Cx).expect_err("not digits");

    assert_eq!(error.kind(), ErrorKind::Pattern);
    assert_hidden(&error.to_string());
    assert_hidden(&format!("{error:?}"));
}
