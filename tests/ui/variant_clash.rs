use vetter::Validate;

#[derive(vetter::Code)]
enum Reason {
    Bad,
}

#[derive(Validate)]
struct Inner;

#[derive(Validate)]
struct Form {
    #[validate(with = known, code = Reason::Bad)]
    name: String,
    #[validate(nested)]
    reason: Inner,
}

fn known(_: &str) -> bool {
    true
}

fn main() {}
