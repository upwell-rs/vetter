use vetter::Validate;

struct SkuKnown;

#[derive(Validate)]
#[validate(no_async)]
struct Order {
    #[validate(async_using = SkuKnown)]
    sku: String,
}

fn main() {}
