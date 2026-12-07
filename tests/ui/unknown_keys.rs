use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(lenght(min = 1))]
    name: String,
    #[validate(range(minimum = 1))]
    age: u8,
    #[validate(length(min = 1) non_empty)]
    city: String,
}

fn main() {}
