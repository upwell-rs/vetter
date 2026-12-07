use std::rc::Rc;

use vetter::{Validate, ValidateAsync};

#[derive(Validate)]
#[validate(no_async)]
struct SyncOnly {
    #[validate(range(min = 1))]
    port: u16,
}

#[derive(Validate)]
struct Local {
    #[validate(non_empty)]
    name: Rc<str>,
}

fn main() {
    let _ = SyncOnly { port: 1 }.validate_async_in(&());
    let _ = Local { name: "a".into() }.validate_async_in(&());
}
