use vetter::Validate;

mod a {
    pub fn check(_: &u16) -> bool {
        true
    }
}

mod b {
    pub fn check(_: &u16) -> bool {
        true
    }
}

#[derive(Validate)]
struct Ports {
    #[validate(with = a::check)]
    first: u16,
    #[validate(with = b::check)]
    second: u16,
}

fn main() {}
