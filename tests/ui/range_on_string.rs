use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(range(min = 1))]
    name: String,
}

fn main() {}
