use std::fmt;

use vetter::{NoCode, Outcome, Validate, ValidateExt, Validator};

#[derive(Debug)]
struct Down;

impl fmt::Display for Down {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("down")
    }
}

impl std::error::Error for Down {}

struct SkuKnown;

impl Validator<String> for SkuKnown {
    type Error = Down;
    type Code = NoCode;

    fn validate(&self, _: &String) -> Result<(), Outcome<Down>> {
        Ok(())
    }
}

#[derive(Validate)]
struct Order {
    #[validate(using = SkuKnown)]
    sku: String,
}

fn main() {
    let order = Order { sku: String::new() };

    let _ = order.validate();
    let _ = Validate::validate_in(&order, &());
}
