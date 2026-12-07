mod outer {
    use vetter::Validate;

    #[derive(Validate)]
    struct Private<T> {
        #[validate(nested)]
        value: T,
    }

    #[derive(Validate)]
    pub struct Outer<T> {
        #[validate(nested)]
        items: Vec<Private<T>>,
    }
}

pub use outer::Outer;

fn main() {}
