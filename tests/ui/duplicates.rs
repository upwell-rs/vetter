use vetter::Validate;

#[derive(Validate)]
#[validate(crate = ::vetter, crate = ::vetter)]
struct Form {
    #[validate(length(min = 1))]
    #[validate(length(max = 9))]
    name: String,
    #[validate(range(min = 1, min = 2))]
    age: u8,
    #[validate(with = check, code = Code::A, code = Code::B)]
    city: String,
}

fn main() {}
