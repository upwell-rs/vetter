//! The derives behind a facade, through `#[validate(crate = path)]`, and used straight from
//! `vetter_macros`.

#![cfg(feature = "derive")]

extern crate vetter as checks;

use checks::{ErrorKind, ValidateExt};

/// A facade re-exporting vetter under another name, as a framework crate would.
mod facade {
    pub use ::vetter as inner;
}

/// Codes derived through the facade.
#[derive(checks::Code)]
#[validate(crate = crate::facade::inner)]
enum PortCode {
    Reserved,
}

/// A nested child derived through the renamed crate.
#[derive(checks::Validate)]
#[validate(crate = ::checks)]
struct Listen {
    #[validate(range(min = 1))]
    #[validate(with = port_free, code = PortCode::Reserved)]
    port: u16,
}

/// A parent derived through the facade module.
#[derive(checks::Validate)]
#[validate(crate = crate::facade::inner)]
struct Gateway {
    #[validate(length(min = 1))]
    host: String,
    #[validate(nested)]
    listen: Listen,
}

/// Derived straight from the macro crate, which names `::vetter`.
#[derive(vetter_macros::Validate)]
struct Direct {
    #[validate(non_empty)]
    name: String,
}

/// Codes derived straight from the macro crate.
#[derive(vetter_macros::Code)]
enum DirectCode {
    Taken,
}

fn port_free(port: &u16) -> bool {
    *port != 22
}

#[test]
fn derives_through_a_facade_validate() {
    let gateway = Gateway {
        host: String::new(),
        listen: Listen { port: 22 },
    };

    let errors = gateway.validate_all().expect_err("two failures");
    let kinds: Vec<_> = errors.iter().map(|error| error.kind()).collect();

    assert_eq!(
        kinds,
        [
            ErrorKind::Length,
            ErrorKind::Custom(GatewayCode::Listen(ListenCode::PortCode(
                PortCode::Reserved
            ))),
        ]
    );
    assert_eq!(
        errors.iter().nth(1).expect("two").path().to_string(),
        "listen.port"
    );
    assert!(
        Gateway {
            host: "edge".to_owned(),
            listen: Listen { port: 443 },
        }
        .validate()
        .is_ok()
    );
}

#[test]
fn derives_straight_from_the_macro_crate_validate() {
    fn is_code<C: checks::Code>(_: C) {}

    let error = Direct {
        name: String::new(),
    }
    .validate()
    .expect_err("empty");

    is_code(DirectCode::Taken);
    assert_eq!(error.kind(), ErrorKind::Length);
    assert!(
        Direct {
            name: "a".to_owned()
        }
        .validate()
        .is_ok()
    );
}
