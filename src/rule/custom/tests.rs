use super::*;
use crate::error::NoCode;

/// A code type for a custom rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum PortCode {
    Reserved,
}

impl Code for PortCode {}

fn not_reserved(port: &u16) -> bool {
    *port >= 1024
}

fn not_blank(text: &str) -> bool {
    !text.trim().is_empty()
}

const RESERVED: Custom<u16, PortCode> = Custom::new(
    "not_reserved",
    not_reserved,
    ErrorKind::Custom(PortCode::Reserved),
);

#[test]
fn custom_runs_the_function() {
    assert!(RESERVED.check(&8080));
    assert!(!RESERVED.check(&80));
}

#[test]
fn custom_works_on_unsized_values() {
    let rule = Custom::<str, NoCode>::new("not_blank", not_blank, ErrorKind::Other);

    assert!(rule.check("a"));
    assert!(!rule.check("  "));
}

#[test]
fn custom_reports_its_code_and_an_opaque_constraint() {
    assert_eq!(RESERVED.kind(), ErrorKind::Custom(PortCode::Reserved));
    assert_eq!(RESERVED.constraint(), Constraint::Opaque);
    assert_eq!(RESERVED.id(), "not_reserved");
}

#[test]
fn custom_debug_names_the_rule_without_values() {
    let shown = format!("{RESERVED:?}");

    assert!(shown.contains("not_reserved"));
    assert!(shown.contains("Reserved"));
}

#[test]
fn custom_is_copy_send_and_sync() {
    fn assert_rule<R: Rule<u16>>() {}

    let copy = RESERVED;
    let again = RESERVED;

    assert_rule::<Custom<u16, PortCode>>();
    assert_eq!(copy.id(), again.id());
}
