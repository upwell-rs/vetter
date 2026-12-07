use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate]
    bare: String,
    #[validate(pattern = 5)]
    number: String,
    #[validate(with)]
    no_function: String,
}

fn main() {}
