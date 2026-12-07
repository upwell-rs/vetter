//! The design doc's `Server`: built-in rules, a `with` function and a nested `Option<Tls>`.

#![cfg(feature = "derive")]

use std::net::IpAddr;

use vetter::{Constraint, ErrorKind, Number, RuleEntry, RuleTable, Validate, ValidateExt};

/// TLS settings, nested in [`Server`].
#[derive(Validate)]
struct Tls {
    #[validate(length(min = 1))]
    cert_path: String,
    #[validate(with = not_expired)]
    days_left: u32,
}

/// A server's settings, as in the design doc.
#[derive(Validate)]
struct Server {
    #[validate(length(min = 1, max = 253))]
    host: String,
    #[validate(range(min = 1, max = 65535))]
    port: u16,
    #[validate(with = check_bind)]
    bind: String,
    #[validate(nested)]
    tls: Option<Tls>,
}

fn not_expired(days_left: &u32) -> bool {
    *days_left > 0
}

fn check_bind(bind: &str) -> bool {
    bind.parse::<IpAddr>().is_ok()
}

fn valid_server() -> Server {
    Server {
        host: "example.com".to_owned(),
        port: 443,
        bind: "0.0.0.0".to_owned(),
        tls: Some(Tls {
            cert_path: "/etc/tls/cert.pem".to_owned(),
            days_left: 30,
        }),
    }
}

fn broken_server() -> Server {
    Server {
        host: String::new(),
        port: 0,
        bind: "everywhere".to_owned(),
        tls: Some(Tls {
            cert_path: String::new(),
            days_left: 0,
        }),
    }
}

#[test]
fn valid_server_passes_both_walks() {
    let server = valid_server();
    let without_tls = Server {
        tls: None,
        ..valid_server()
    };

    assert!(server.validate().is_ok());
    assert!(server.validate_all().is_ok());
    assert!(without_tls.validate().is_ok());
}

#[test]
fn fail_fast_reports_the_first_failure_only() {
    let mut server = valid_server();

    server.port = 0;
    server.bind = "nowhere".to_owned();

    let error = server.validate().expect_err("port 0 is out of range");

    assert_eq!(error.kind(), ErrorKind::Range);
    assert_eq!(error.rule(), "range");
    assert_eq!(error.path().to_string(), "port");
    assert_eq!(
        error.to_string(),
        "port: value out of range (between 1 and 65535)"
    );
}

#[test]
fn collect_all_walks_every_field_in_order() {
    let errors = broken_server()
        .validate_all()
        .expect_err("everything is broken");
    let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();

    assert_eq!(
        lines,
        [
            "host: length out of bounds (between 1 and 253)",
            "port: value out of range (between 1 and 65535)",
            "bind: custom rule `CheckBind` failed",
            "tls.cert_path: length out of bounds (at least 1)",
            "tls.days_left: custom rule `Tls(NotExpired)` failed",
        ]
    );
}

#[test]
fn with_reports_a_generated_code() {
    let mut server = valid_server();

    server.bind = "nowhere".to_owned();

    let error = server.validate().expect_err("not an address");

    assert_eq!(error.kind(), ErrorKind::Custom(ServerCode::CheckBind));
    assert_eq!(error.rule(), "check_bind");
    assert_eq!(error.constraint(), Some(&Constraint::Opaque));
}

#[test]
fn nested_errors_carry_the_wrapper_variant_and_path() {
    let mut server = valid_server();

    if let Some(tls) = &mut server.tls {
        tls.days_left = 0;
    }

    let error = server.validate().expect_err("expired certificate");

    assert_eq!(
        error.kind(),
        ErrorKind::Custom(ServerCode::Tls(TlsCode::NotExpired))
    );
    assert_eq!(error.path().to_string(), "tls.days_left");
}

#[test]
fn rules_list_every_value_rule_in_order() {
    let range = Constraint::Range {
        min: Some(Number::UInt(1)),
        max: Some(Number::UInt(65535)),
    };
    let host = Constraint::Length {
        min: Some(1),
        max: Some(253),
    };

    assert_eq!(
        Server::RULES,
        [
            RuleEntry::new("host", "length", ErrorKind::Length, host),
            RuleEntry::new("port", "range", ErrorKind::Range, range),
            RuleEntry::new(
                "bind",
                "check_bind",
                ErrorKind::Custom(ServerCode::CheckBind),
                Constraint::Opaque,
            ),
        ]
    );
    assert_eq!(Tls::RULES.len(), 2);
    assert_eq!(Tls::RULES[1].kind, ErrorKind::Custom(TlsCode::NotExpired));
}

#[test]
fn validates_in_any_context_without_validators() {
    /// A context that hands out no validators.
    struct Scope;

    assert!(valid_server().validate_in(&Scope).is_ok());
    assert!(broken_server().validate_all_in(&Scope).is_err());
}
