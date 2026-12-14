//! The validation context: resolves the async validators the fixtures use.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use vetter::{AsyncValidator, ErrorKind, Outcome, Resolve, ResolveError};

/// A context that hands out every async validator of the fixtures.
pub struct Cx;

/// A lookup that could not run; the benches never produce one.
#[derive(Debug)]
pub struct Down;

impl Display for Down {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("lookup down")
    }
}

impl Error for Down {}

/// The host that fails [`HostResolves`].
pub const BAD_HOST: &str = "bad.example";

/// The SKU that fails [`SkuListed`].
pub const GONE_SKU: &str = "gone";

/// Checks that a host resolves; ready at once, so the bench measures the walk, not a lookup.
pub struct HostResolves;

impl AsyncValidator<String> for HostResolves {
    type Error = Down;
    type Code = vetter::NoCode;

    async fn validate(&self, host: &String) -> Result<(), Outcome<Down>> {
        match host == BAD_HOST {
            true => Err(Outcome::Invalid(ErrorKind::Other)),
            false => Ok(()),
        }
    }
}

/// Checks that a SKU is listed; ready at once.
pub struct SkuListed;

impl AsyncValidator<String> for SkuListed {
    type Error = Down;
    type Code = vetter::NoCode;

    async fn validate(&self, sku: &String) -> Result<(), Outcome<Down>> {
        match sku == GONE_SKU {
            true => Err(Outcome::Invalid(ErrorKind::OneOf)),
            false => Ok(()),
        }
    }
}

impl Resolve<HostResolves> for Cx {
    fn resolve(&self) -> Result<HostResolves, ResolveError> {
        Ok(HostResolves)
    }
}

impl Resolve<SkuListed> for Cx {
    fn resolve(&self) -> Result<SkuListed, ResolveError> {
        Ok(SkuListed)
    }
}
