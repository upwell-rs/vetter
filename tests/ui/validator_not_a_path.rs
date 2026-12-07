use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(using = [u8; 2])]
    value: String,
}

fn main() {}
