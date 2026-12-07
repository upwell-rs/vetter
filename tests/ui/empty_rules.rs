use vetter::Validate;

const CITIES: &str = "x";

#[derive(Validate)]
struct Form {
    #[validate(range())]
    age: u8,
    #[validate(length())]
    name: String,
    #[validate(one_of())]
    city: String,
    #[validate(one_of(CITIES))]
    town: String,
    #[validate(length(equal = 3, min = 1))]
    code: String,
}

fn main() {}
