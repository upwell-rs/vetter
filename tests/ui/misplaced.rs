use vetter::Validate;

#[derive(Validate)]
#[validate(code = Code::A, length(min = 1))]
struct Form {
    #[validate(schema = whole, crate = ::vetter)]
    name: String,
}

fn main() {}
