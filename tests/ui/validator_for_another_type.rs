use std::fmt;

use vetter::{NoCode, Outcome, Resolve, ResolveError, Validate, Validator};

#[derive(Debug)]
struct Down;

impl fmt::Display for Down {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("down")
    }
}

impl std::error::Error for Down {}

struct PortFree;

impl Validator<u16> for PortFree {
    type Error = Down;
    type Code = NoCode;

    fn validate(&self, _: &u16) -> Result<(), Outcome<Down>> {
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
    #[validate(using = PortFree)]
    host: String,
}

fn main() {}
