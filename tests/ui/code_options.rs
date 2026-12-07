#[derive(vetter::Code)]
#[validate(crate = ::vetter, crate = ::vetter, non_empty)]
enum Reason {
    Banned,
}

fn main() {}
