use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(one_of(0.5, 1.5))]
    ratio: f64,
}

fn main() {}
