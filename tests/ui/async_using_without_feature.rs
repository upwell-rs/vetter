use vetter::Validate;

struct SkuKnown;

#[derive(Validate)]
struct Order {
    #[validate(async_using = SkuKnown)]
    sku: String,
}

fn main() {}
