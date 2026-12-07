use super::*;

#[test]
fn display_range() {
    let cases = [
        (
            Constraint::Range {
                min: Some(Number::Int(1)),
                max: Some(Number::Int(65535)),
            },
            "between 1 and 65535",
        ),
        (
            Constraint::Range {
                min: Some(Number::UInt(3)),
                max: None,
            },
            "at least 3",
        ),
        (
            Constraint::Range {
                min: None,
                max: Some(Number::Float(1.5)),
            },
            "at most 1.5",
        ),
        (
            Constraint::Range {
                min: None,
                max: None,
            },
            "any value",
        ),
    ];

    for (constraint, expected) in cases {
        assert_eq!(constraint.to_string(), expected);
    }
}

#[test]
fn display_length() {
    let cases = [
        (
            Constraint::Length {
                min: None,
                max: Some(64),
            },
            "at most 64",
        ),
        (
            Constraint::Length {
                min: Some(1),
                max: None,
            },
            "at least 1",
        ),
        (
            Constraint::Length {
                min: Some(2),
                max: Some(8),
            },
            "between 2 and 8",
        ),
        (
            Constraint::Length {
                min: Some(8),
                max: Some(8),
            },
            "exactly 8",
        ),
        (
            Constraint::Length {
                min: Some(1),
                max: Some(1),
            },
            "exactly 1",
        ),
        (
            Constraint::Length {
                min: None,
                max: None,
            },
            "any length",
        ),
    ];

    for (constraint, expected) in cases {
        assert_eq!(constraint.to_string(), expected);
    }
}

#[test]
fn display_one_of_each_literal_kind() {
    let cases = [
        (
            Constraint::OneOf(Literals::Str(&["a", "b"])),
            "one of [a, b]",
        ),
        (Constraint::OneOf(Literals::Int(&[-1, 2])), "one of [-1, 2]"),
        (Constraint::OneOf(Literals::UInt(&[7])), "one of [7]"),
        (
            Constraint::OneOf(Literals::Char(&['x', 'y'])),
            "one of [x, y]",
        ),
        (Constraint::OneOf(Literals::Str(&[])), "one of []"),
    ];

    for (constraint, expected) in cases {
        assert_eq!(constraint.to_string(), expected);
    }
}

#[test]
fn display_pattern_and_opaque() {
    assert_eq!(Constraint::Pattern("^a+$").to_string(), "matching /^a+$/");
    assert_eq!(Constraint::Opaque.to_string(), "custom check");
}
