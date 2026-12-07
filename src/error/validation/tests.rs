use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use super::*;
use crate::error::{Code, Number, ValidationErrors};

/// The codes an order reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum OrderCode {
    PortReserved,
}

impl Code for OrderCode {}

/// A validator failure with a fixed message.
#[derive(Debug)]
struct Down;

impl Display for Down {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("resolver down")
    }
}

impl Error for Down {}

/// An error set with codes and an unavailable cause.
enum Order {}

impl ErrorSet for Order {
    type Code = OrderCode;
    type Unavailable = Down;
}

/// A parent's own wrapper around [`Down`], so mapping must really convert.
#[derive(Debug)]
struct ParentDown(Down);

impl Display for ParentDown {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.0, f)
    }
}

impl Error for ParentDown {}

/// A parent error set that wraps an order.
enum Parent {}

/// The parent's codes, wrapping an order code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ParentCode {
    Order(OrderCode),
}

impl Code for ParentCode {}

impl ErrorSet for Parent {
    type Code = ParentCode;
    type Unavailable = ParentDown;
}

static PORT: RuleEntry = RuleEntry::new(
    "port",
    "range",
    ErrorKind::Range,
    Constraint::Range {
        min: Some(Number::Int(1)),
        max: Some(Number::Int(65535)),
    },
);

fn assert_auto<T: Send + Sync + 'static>() {}

#[test]
fn is_pointer_sized_and_thread_safe() {
    assert_eq!(size_of::<Result<(), ValidationError>>(), size_of::<usize>());
    assert_auto::<ValidationError>();
    assert_auto::<ValidationError<Order>>();
    assert_auto::<ValidationErrors<Order>>();
}

#[test]
fn display_has_path_kind_and_constraint() {
    let error = ValidationError::<Builtin>::from_entry(&PORT)
        .at(Segment::Field("tls"))
        .at(Segment::Field("server"));

    assert_eq!(
        error.to_string(),
        "server.tls.port: value out of range (between 1 and 65535)"
    );
}

#[test]
fn display_without_path_or_constraint() {
    let error: ValidationError = ValidationError::invalid(ErrorKind::Missing, "required");

    assert_eq!(error.to_string(), "required value missing");
}

#[test]
fn display_omits_opaque_constraint() {
    static ENTRY: RuleEntry<OrderCode> = RuleEntry::new(
        "port",
        "reserved",
        ErrorKind::Custom(OrderCode::PortReserved),
        Constraint::Opaque,
    );
    let error = ValidationError::<Order>::from_entry(&ENTRY);

    assert_eq!(error.to_string(), "port: custom rule `PortReserved` failed");
}

#[test]
fn from_entry_with_type_level_rule_has_empty_path() {
    static ENTRY: RuleEntry = RuleEntry::new("", "rule", ErrorKind::Other, Constraint::Opaque);

    assert!(
        ValidationError::<Builtin>::from_entry(&ENTRY)
            .path()
            .is_empty()
    );
}

#[test]
fn at_pushes_outer_segments() {
    let error: ValidationError = ValidationError::from_entry(&PORT)
        .at(Segment::Key("web".into()))
        .at(Segment::Field("servers"));

    assert_eq!(error.path().to_string(), "servers.web.port");
}

#[test]
fn accessors_expose_the_entry() {
    let error: ValidationError = ValidationError::from_entry(&PORT);

    assert_eq!(error.kind(), ErrorKind::Range);
    assert_eq!(error.rule(), "range");
    assert_eq!(error.constraint(), Some(&PORT.constraint));
    assert!(error.unavailable().is_none());
}

#[test]
fn source_is_the_unavailable_cause() {
    let error = ValidationError::<Order>::unavailable_because(Down, "unique");

    assert_eq!(error.kind(), ErrorKind::Unavailable);
    assert_eq!(error.to_string(), "validator unavailable");
    assert_eq!(
        error.source().expect("the cause is the source").to_string(),
        "resolver down"
    );
}

#[test]
fn source_is_absent_for_failures() {
    let error: ValidationError = ValidationError::from_entry(&PORT);

    assert!(error.source().is_none());
}

#[test]
fn map_errors_converts_codes_and_keeps_the_rest() {
    static ENTRY: RuleEntry<OrderCode> = RuleEntry::new(
        "port",
        "reserved",
        ErrorKind::Custom(OrderCode::PortReserved),
        Constraint::Opaque,
    );
    let error = ValidationError::<Order>::from_entry(&ENTRY).at(Segment::Field("order"));
    let mapped: ValidationError<Parent> = error.map_errors(ParentCode::Order, ParentDown);

    assert_eq!(
        mapped.kind(),
        ErrorKind::Custom(ParentCode::Order(OrderCode::PortReserved))
    );
    assert_eq!(mapped.rule(), "reserved");
    assert_eq!(mapped.path().to_string(), "order.port");
}

#[test]
fn map_errors_converts_the_unavailable_cause() {
    let error = ValidationError::<Order>::unavailable_because(Down, "unique");
    let mapped: ValidationError<Parent> = error.map_errors(ParentCode::Order, ParentDown);

    assert!(matches!(mapped.unavailable(), Some(ParentDown(Down))));
}

#[test]
fn converts_into_io_error() {
    let invalid: io::Error = ValidationError::<Builtin>::from_entry(&PORT).into();
    let unavailable: io::Error =
        ValidationError::<Order>::unavailable_because(Down, "unique").into();

    assert_eq!(invalid.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(
        invalid.to_string(),
        "port: value out of range (between 1 and 65535)"
    );
    assert_eq!(unavailable.kind(), io::ErrorKind::Other);
}

#[test]
fn debug_names_the_parts() {
    let error: ValidationError = ValidationError::from_entry(&PORT);
    let debug = format!("{error:?}");

    assert!(debug.contains("ValidationError"));
    assert!(debug.contains("range"));
}

#[test]
fn invalid_maps_an_unavailable_kind_to_other() {
    let error: ValidationError = ValidationError::invalid(ErrorKind::Unavailable, "rule");

    assert_eq!(error.kind(), ErrorKind::Other);
    assert!(error.unavailable().is_none());
}

#[test]
fn display_and_debug_leave_out_the_validators_error() {
    let error = ValidationError::<Order>::unavailable_because(Down, "unique");
    let debug = format!("{error:?}");

    assert!(debug.contains("unique"));
    assert!(!debug.contains("Down"));
    assert!(!debug.contains("resolver down"));
    assert!(!error.to_string().contains("resolver down"));
}
