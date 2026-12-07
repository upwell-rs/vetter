//! Typed custom codes: generated codes, and user codes always wrapped in the type's own code.

#![cfg(feature = "derive")]

use std::any::TypeId;
use std::collections::HashSet;
use std::convert::Infallible;

use vetter::{Code, ErrorKind, ErrorSet, RuleTable, Validate, ValidateExt};

/// The codes of a listener.
#[derive(vetter::Code)]
enum OrderCode {
    PortReserved,
    PortOdd,
}

mod reasons {
    /// Codes defined in another module.
    #[derive(vetter::Code)]
    pub enum Reason {
        Banned,
    }
}

/// Every `with` names an `OrderCode`: still wrapped, as `ListenCode::OrderCode`.
#[derive(Validate)]
struct Listen {
    #[validate(with = port_free, code = OrderCode::PortReserved)]
    #[validate(with = port_even, code = OrderCode::PortOdd)]
    port: u16,
}

/// A code path through a module.
#[derive(Validate)]
struct Account {
    #[validate(with = allowed, code = reasons::Reason::Banned)]
    name: String,
}

/// Codes of two types plus a generated one: each user type gets a wrapper variant.
#[derive(Validate)]
struct Mixed {
    #[validate(with = port_free, code = OrderCode::PortReserved)]
    port: u16,
    #[validate(with = allowed, code = reasons::Reason::Banned)]
    name: String,
    #[validate(with = allowed)]
    alias: String,
}

/// A nested child whose code is a user type.
#[derive(Validate)]
struct Gateway {
    #[validate(nested)]
    listen: Listen,
}

fn port_free(port: &u16) -> bool {
    *port != 22
}

fn port_even(port: &u16) -> bool {
    port.is_multiple_of(2)
}

fn allowed(name: &str) -> bool {
    name != "root"
}

fn same_type<A: 'static, B: 'static>() -> bool {
    TypeId::of::<A>() == TypeId::of::<B>()
}

#[test]
fn a_single_user_code_type_is_wrapped_in_the_generated_code() {
    let error = Listen { port: 22 }.validate().expect_err("reserved");

    assert_eq!(
        error.kind(),
        ErrorKind::Custom(ListenCode::OrderCode(OrderCode::PortReserved))
    );
    assert!(same_type::<
        <<Listen as RuleTable>::Errors as ErrorSet>::Code,
        ListenCode,
    >());
    assert!(same_type::<
        <<Listen as RuleTable>::Errors as ErrorSet>::Unavailable,
        Infallible,
    >());
}

#[test]
fn several_codes_of_one_type_report_their_own_variant() {
    let errors = Listen { port: 23 }.validate_all().expect_err("odd");
    let kinds: Vec<_> = errors.iter().map(|error| error.kind()).collect();

    assert_eq!(
        kinds,
        [ErrorKind::Custom(ListenCode::OrderCode(OrderCode::PortOdd))]
    );
    assert_eq!(
        Listen::RULES
            .iter()
            .map(|entry| entry.rule)
            .collect::<Vec<_>>(),
        ["port_free", "port_even"]
    );
}

#[test]
fn code_paths_may_go_through_modules() {
    let error = Account {
        name: "root".to_owned(),
    }
    .validate()
    .expect_err("banned");

    assert_eq!(
        error.kind(),
        ErrorKind::Custom(AccountCode::Reason(reasons::Reason::Banned))
    );
}

#[test]
fn mixed_codes_are_wrapped_per_type() {
    let mixed = Mixed {
        port: 22,
        name: "root".to_owned(),
        alias: "root".to_owned(),
    };

    let kinds: Vec<_> = mixed
        .validate_all()
        .expect_err("three failures")
        .iter()
        .map(|error| error.kind())
        .collect();

    assert_eq!(
        kinds,
        [
            ErrorKind::Custom(MixedCode::OrderCode(OrderCode::PortReserved)),
            ErrorKind::Custom(MixedCode::Reason(reasons::Reason::Banned)),
            ErrorKind::Custom(MixedCode::Allowed),
        ]
    );
}

#[test]
fn nested_user_codes_surface_as_a_wrapper_variant() {
    let gateway = Gateway {
        listen: Listen { port: 22 },
    };

    let error = gateway.validate().expect_err("reserved");

    assert_eq!(
        error.kind(),
        ErrorKind::Custom(GatewayCode::Listen(ListenCode::OrderCode(
            OrderCode::PortReserved
        )))
    );
    assert_eq!(error.path().to_string(), "listen.port");
    assert_eq!(
        error.to_string(),
        "listen.port: custom rule `Listen(OrderCode(PortReserved))` failed"
    );
}

#[test]
fn derived_codes_implement_the_code_traits() {
    fn is_code<C: Code>() {}

    let set: HashSet<OrderCode> = [
        OrderCode::PortOdd,
        OrderCode::PortOdd,
        OrderCode::PortReserved,
    ]
    .into_iter()
    .collect();
    let copied = OrderCode::PortOdd;
    let again = copied;

    is_code::<OrderCode>();
    is_code::<MixedCode>();
    is_code::<GatewayCode>();
    assert_eq!(set.len(), 2);
    assert_eq!(copied, again);
    assert_ne!(OrderCode::PortOdd, OrderCode::PortReserved);
    assert_eq!(format!("{:?}", OrderCode::PortReserved), "PortReserved");
    assert_eq!(
        format!("{:?}", MixedCode::Reason(reasons::Reason::Banned)),
        "Reason(Banned)"
    );
    assert_eq!(MixedCode::Allowed, MixedCode::Allowed);
    assert_ne!(
        MixedCode::OrderCode(OrderCode::PortOdd),
        MixedCode::OrderCode(OrderCode::PortReserved)
    );
}
