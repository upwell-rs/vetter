use super::*;

/// A code type for a custom kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Reserved {
    Port,
}

#[test]
fn display_uses_lowercase_phrases() {
    let cases: [(ErrorKind, &str); 7] = [
        (ErrorKind::Missing, "required value missing"),
        (ErrorKind::Length, "length out of bounds"),
        (ErrorKind::Range, "value out of range"),
        (ErrorKind::Pattern, "pattern mismatch"),
        (ErrorKind::OneOf, "value not allowed"),
        (ErrorKind::Unavailable, "validator unavailable"),
        (ErrorKind::Other, "invalid value"),
    ];

    for (kind, expected) in cases {
        assert_eq!(kind.to_string(), expected);
    }
}

#[test]
fn display_names_the_custom_code() {
    assert_eq!(
        ErrorKind::Custom(Reserved::Port).to_string(),
        "custom rule `Port` failed"
    );
}

#[test]
fn map_code_keeps_builtins_and_maps_custom() {
    assert_eq!(
        ErrorKind::<u8>::Length.map_code(u32::from),
        ErrorKind::Length
    );
    assert_eq!(
        ErrorKind::Custom(7u8).map_code(u32::from),
        ErrorKind::Custom(7u32)
    );
}

#[test]
fn only_unavailable_is_not_invalid_input() {
    assert!(ErrorKind::<NoCode>::Range.is_invalid_input());
    assert!(!ErrorKind::<NoCode>::Unavailable.is_invalid_input());
}
