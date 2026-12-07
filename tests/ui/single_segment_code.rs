use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(with = check, code = Reserved)]
    port: u16,
}

fn check(_: &u16) -> bool {
    true
}

fn main() {}
