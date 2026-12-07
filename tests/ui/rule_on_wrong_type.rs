use vetter::Validate;

#[derive(Validate)]
struct Form {
    #[validate(length(max = 8))]
    count: u32,
    #[validate(non_empty)]
    flag: u8,
    #[validate(one_of("a", "b"))]
    level: u16,
}

fn main() {}
