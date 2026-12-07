use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(pattern = "^[a-z]+$")]
    slug: String,
}

fn main() {}
