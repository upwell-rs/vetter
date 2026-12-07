use vetter::Validate;

struct Known;

#[derive(Validate)]
struct Wrapper<T> {
    #[validate(using = Known)]
    value: T,
}

fn main() {}
