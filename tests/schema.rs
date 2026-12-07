//! `schema` functions: cross-field checks on the whole value, after its fields.

#![cfg(feature = "derive")]

use vetter::{ErrorKind, Validate, ValidateExt, ValidationError};

/// An inclusive window whose bounds must be ordered.
#[derive(Validate)]
#[validate(schema = ordered, schema = narrow)]
struct Window {
    #[validate(range(max = 100))]
    low: u8,
    #[validate(range(max = 100))]
    high: u8,
}

fn ordered(window: &Window) -> Result<(), ValidationError> {
    if window.low > window.high {
        return Err(ValidationError::invalid(ErrorKind::Other, "ordered"));
    }

    Ok(())
}

fn narrow(window: &Window) -> Result<(), ValidationError> {
    if window.high.abs_diff(window.low) > 50 {
        return Err(ValidationError::invalid(ErrorKind::Range, "narrow"));
    }

    Ok(())
}

#[test]
fn schema_runs_after_the_fields() {
    let error = Window { low: 200, high: 1 }
        .validate()
        .expect_err("low out of range");

    assert_eq!(error.rule(), "range");
    assert_eq!(error.path().to_string(), "low");
}

#[test]
fn schema_errors_sit_at_the_root() {
    let error = Window { low: 9, high: 3 }
        .validate()
        .expect_err("unordered");

    assert_eq!(error.rule(), "ordered");
    assert!(error.path().is_empty());
    assert_eq!(error.to_string(), "invalid value");
}

#[test]
fn collecting_runs_every_schema_function() {
    let errors = Window { low: 99, high: 0 }
        .validate_all()
        .expect_err("both schemas fail");
    let rules: Vec<&str> = errors.iter().map(ValidationError::rule).collect();

    assert_eq!(rules, ["ordered", "narrow"]);
    assert!(Window { low: 1, high: 2 }.validate_all().is_ok());
}
