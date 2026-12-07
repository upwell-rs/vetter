use vetter::Validate;

#[derive(Validate)]
enum Choice {
    A,
}

#[derive(Validate)]
union Bits {
    a: u8,
}

fn main() {}
