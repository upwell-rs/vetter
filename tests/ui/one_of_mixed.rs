use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(one_of("a", 1))]
    mixed: String,
}

fn main() {}
