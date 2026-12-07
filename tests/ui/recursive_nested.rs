use vetter::Validate;

#[derive(Validate)]
struct Node {
    #[validate(nested)]
    children: Vec<Node>,
}

fn main() {}
