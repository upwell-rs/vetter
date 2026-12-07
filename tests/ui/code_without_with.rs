use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(length(min = 1), code = Code::A)]
    name: String,
    #[validate(with = a, with = b, code = Code::A)]
    city: String,
}

fn main() {}
