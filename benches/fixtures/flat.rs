//! The flat fixture, shaped like `tests/server.rs`: built-in rules, a `with` function and a
//! nested `Option`.

use std::net::IpAddr;

use vetter::Validate;

use super::case::Case;
use super::context::{BAD_HOST, HostResolves};

/// TLS settings, nested in [`Server`].
#[derive(Validate)]
pub struct Tls {
    #[validate(length(min = 1))]
    pub cert_path: String,
    #[validate(with = not_expired)]
    pub days_left: u32,
}

/// A server's settings.
#[derive(Validate)]
pub struct Server {
    #[validate(length(min = 1, max = 253), async_using = HostResolves)]
    pub host: String,
    #[validate(range(min = 1, max = 65535))]
    pub port: u16,
    #[validate(with = check_bind)]
    pub bind: String,
    #[validate(nested)]
    pub tls: Option<Tls>,
}

pub fn not_expired(days_left: &u32) -> bool {
    *days_left > 0
}

pub fn check_bind(bind: &str) -> bool {
    bind.parse::<IpAddr>().is_ok()
}

impl Server {
    /// The input for `case`.
    pub fn of(case: Case) -> Self {
        let mut server = Self {
            host: "example.com".to_owned(),
            port: 443,
            bind: "0.0.0.0".to_owned(),
            tls: Some(Tls {
                cert_path: "/etc/tls/cert.pem".to_owned(),
                days_left: 30,
            }),
        };

        match case {
            Case::Valid => {}
            Case::One => server.port = 0,
            Case::Many => {
                server.host.clear();
                server.port = 0;
                server.bind = "everywhere".to_owned();
                server.tls = Some(Tls {
                    cert_path: String::new(),
                    days_left: 0,
                });
            }
            Case::AsyncOne => server.host = BAD_HOST.to_owned(),
        }

        server
    }
}
