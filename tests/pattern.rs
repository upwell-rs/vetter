//! `pattern`, compiled once per attribute, with the `regex` feature.

#![cfg(all(feature = "derive", feature = "regex"))]

use std::borrow::Cow;
use std::sync::Arc;

use vetter::{Constraint, ErrorKind, RuleTable, Validate, ValidateExt};

/// A slug and an optional ticket reference.
#[derive(Validate)]
struct Slug<'a> {
    #[validate(pattern = "^[a-z0-9-]+$", length(max = 16))]
    slug: &'a str,
    #[validate(pattern = r"^[A-Z]+-\d+$")]
    ticket: Option<String>,
}

/// Every string type the rule works on, each with the same unanchored pattern.
#[derive(Validate)]
struct Patterned<'a> {
    #[validate(pattern = "[a-z]+")]
    owned: String,
    #[validate(pattern = "[a-z]+")]
    borrowed: &'a str,
    #[validate(pattern = "[a-z]+")]
    cow: Cow<'a, str>,
    #[validate(pattern = "[a-z]+")]
    boxed: Box<str>,
    #[validate(pattern = "[a-z]+")]
    shared: Arc<str>,
}

/// Alternatives, which the anchoring must group, and a verbose pattern ending in a comment.
#[derive(Validate)]
struct Pet {
    #[validate(pattern = "cat|dog")]
    kind: String,
    #[validate(pattern = "(?x) [a-z]+ # letters")]
    name: String,
}

fn pet(kind: &str, name: &str) -> Pet {
    Pet {
        kind: kind.to_owned(),
        name: name.to_owned(),
    }
}

fn patterned(value: &'static str) -> Patterned<'static> {
    Patterned {
        owned: value.to_owned(),
        borrowed: value,
        cow: Cow::Borrowed(value),
        boxed: value.into(),
        shared: value.into(),
    }
}

#[test]
fn pattern_matches_the_whole_value_on_every_string_type() {
    for (value, valid) in [
        ("abc", true),
        ("../../x", false),
        ("abc1", false),
        ("1abc", false),
        ("", false),
    ] {
        let result = patterned(value).validate_all();

        match valid {
            true => assert!(result.is_ok(), "{value:?}"),
            false => {
                let errors = result.expect_err("a partial match is not a match");

                assert_eq!(errors.len(), 5, "{value:?}");
                assert!(
                    errors
                        .iter()
                        .all(|error| error.kind() == ErrorKind::Pattern),
                    "{value:?}"
                );
            }
        }
    }
}

#[test]
fn errors_show_the_pattern_as_written() {
    let error = patterned("../../x").validate().expect_err("not letters");

    assert_eq!(
        error.to_string(),
        "owned: pattern mismatch (matching /[a-z]+/)"
    );
    assert_eq!(error.constraint(), Some(&Constraint::Pattern("[a-z]+")));
}

#[test]
fn matching_values_pass() {
    let slug = Slug {
        slug: "release-2026",
        ticket: Some("OPS-42".to_owned()),
    };

    assert!(slug.validate_all().is_ok());
    assert!(
        Slug {
            ticket: None,
            ..slug
        }
        .validate()
        .is_ok()
    );
}

#[test]
fn mismatches_report_the_pattern() {
    let slug = Slug {
        slug: "Not A Slug",
        ticket: Some("ops 42".to_owned()),
    };

    let errors = slug.validate_all().expect_err("both mismatch");
    let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();

    assert_eq!(
        lines,
        [
            "slug: pattern mismatch (matching /^[a-z0-9-]+$/)",
            r"ticket: pattern mismatch (matching /^[A-Z]+-\d+$/)",
        ]
    );
}

#[test]
fn alternatives_match_the_whole_value() {
    for kind in ["cat", "dog"] {
        assert!(pet(kind, "rex").validate().is_ok(), "{kind:?}");
    }

    for kind in ["category", "hotdog", "cat|dog"] {
        let error = pet(kind, "rex")
            .validate()
            .expect_err("only a whole alternative matches");

        assert_eq!(error.kind(), ErrorKind::Pattern, "{kind:?}");
        assert_eq!(
            error.to_string(),
            "kind: pattern mismatch (matching /cat|dog/)",
            "{kind:?}"
        );
    }
}

#[test]
fn a_verbose_pattern_ending_in_a_comment_matches_the_whole_value() {
    assert!(pet("cat", "rex").validate().is_ok());

    for name in ["rex1", "1rex", "re x", ""] {
        let error = pet("cat", name).validate().expect_err("only letters match");

        assert_eq!(error.kind(), ErrorKind::Pattern, "{name:?}");
        assert_eq!(
            error.to_string(),
            "name: pattern mismatch (matching /(?x) [a-z]+ # letters/)",
            "{name:?}"
        );
    }
}

#[test]
fn rules_carry_the_pattern_source() {
    assert_eq!(Slug::RULES.len(), 3);

    let entry = &Slug::RULES[0];

    assert_eq!(entry.kind, ErrorKind::Pattern);
    assert_eq!(entry.rule, "pattern");
    assert_eq!(entry.constraint, Constraint::Pattern("^[a-z0-9-]+$"));
}
