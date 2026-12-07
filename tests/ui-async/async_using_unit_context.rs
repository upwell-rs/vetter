use std::fmt;

use vetter::{AsyncValidator, NoCode, Outcome, Validate, ValidateAsync};

#[derive(Debug)]
struct Down;

impl fmt::Display for Down {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("down")
    }
}

impl std::error::Error for Down {}

struct SkuKnown;

impl AsyncValidator<String> for SkuKnown {
    type Error = Down;
    type Code = NoCode;

    async fn validate(&self, _: &String) -> Result<(), Outcome<Down>> {
        Ok(())
    }
}

#[derive(Validate)]
struct Order {
    #[validate(async_using = SkuKnown)]
    sku: String,
}

fn main() {
    let order = Order { sku: String::new() };

    let _ = order.validate_async_in(&());
}
