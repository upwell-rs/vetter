use std::error::Error;

use super::*;
use crate::error::ErrorKind;

fn error(rule: &'static str, field: &'static str) -> ValidationError {
    ValidationError::invalid(ErrorKind::Other, rule).at(Segment::Field(field))
}

#[test]
fn first_is_none_when_empty() {
    let errors = ValidationErrors::<Builtin>::new();

    assert!(errors.first().is_none());
    assert!(errors.is_empty());
}

#[test]
fn first_is_the_earliest_pushed() {
    let mut errors = ValidationErrors::new();

    errors.push(error("a", "one"));
    errors.push(error("b", "two"));

    assert_eq!(errors.len(), 2);
    assert_eq!(errors.first().expect("one was pushed").rule(), "a");
}

#[test]
fn display_is_one_line_per_error() {
    let mut errors = ValidationErrors::new();

    errors.push(error("a", "one"));
    errors.push(error("b", "two"));

    assert_eq!(errors.to_string(), "one: invalid value\ntwo: invalid value");
}

#[test]
fn display_of_empty_is_empty() {
    assert_eq!(ValidationErrors::<Builtin>::new().to_string(), "");
}

#[test]
fn at_prefixes_every_error() {
    let mut errors = ValidationErrors::new();

    errors.push(error("a", "one"));
    errors.push(error("b", "two"));

    let paths: Vec<_> = errors
        .at(Segment::Index(3))
        .iter()
        .map(|error| error.path().to_string())
        .collect();

    assert_eq!(paths, ["[3].one", "[3].two"]);
}

#[test]
fn into_result_distinguishes_empty() {
    let mut errors = ValidationErrors::<Builtin>::new();

    assert!(errors.into_result().is_ok());

    errors = ValidationErrors::new();
    errors.push(error("a", "one"));

    assert!(errors.into_result().is_err());
}

#[test]
fn debug_lists_the_errors() {
    let errors: ValidationErrors = error("a", "one").into();

    assert!(format!("{errors:?}").starts_with("[ValidationError"));
}

#[test]
fn is_an_error_type() {
    let errors: ValidationErrors =
        ValidationErrors::from(ValidationError::invalid(ErrorKind::Missing, "required"));
    let boxed: Box<dyn Error + Send + Sync> = Box::new(errors);

    assert_eq!(boxed.to_string(), "required value missing");
}
