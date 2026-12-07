use std::fmt;

use vetter::{AsyncValidator, NoCode, Outcome, Resolve, ResolveError, Validate};

#[derive(Debug)]
struct Down;

impl fmt::Display for Down {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("down")
    }
}

impl std::error::Error for Down {}

struct PortFree;

impl AsyncValidator<u16> for PortFree {
    type Error = Down;
    type Code = NoCode;

    async fn validate(&self, _: &u16) -> Result<(), Outcome<Down>> {
        Ok(())
    }
}

struct Cx;

impl Resolve<PortFree> for Cx {
    fn resolve(&self) -> Result<PortFree, ResolveError> {
        Ok(PortFree)
    }
}

#[derive(Validate)]
struct Listen {
    #[validate(async_using = PortFree)]
    host: String,
}

fn main() {}
