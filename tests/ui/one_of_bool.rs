use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(one_of(true))]
    flag: bool,
}

fn main() {}
