use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(pattern = "a)(b")]
    name: String,
}

fn main() {}
