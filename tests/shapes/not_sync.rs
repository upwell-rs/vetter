//! Types that are not `Sync`, or opt out of the async impl, and borrowed types that get it.

use std::cell::Cell;
use std::rc::Rc;

use vetter::{ErrorKind, Validate, ValidateExt};

#[cfg(feature = "async")]
use super::{Page, Req, names};

/// Not `Sync`: it still derives with the `async` feature on, just without an async impl.
#[derive(Validate)]
struct Local {
    #[validate(non_empty)]
    name: Rc<str>,
}

/// Borrows a `Cell`, which is not `Sync`: it still derives with the `async` feature on, just
/// without an async impl.
#[derive(Validate)]
struct Tally<'a> {
    #[validate(length(max = 8))]
    name: &'a str,
    hits: &'a Cell<u32>,
}

/// Borrows a slice of a generic element type.
#[derive(Validate)]
struct Slice<'a, T> {
    #[validate(length(max = 3))]
    items: &'a [T],
}

/// Opts out of the async impl.
#[derive(Validate)]
#[validate(no_async)]
struct SyncOnly {
    #[validate(range(min = 1))]
    port: u16,
}

#[test]
fn types_that_are_not_sync_still_validate() {
    let local = Local { name: "".into() };

    assert_eq!(
        local.validate().expect_err("empty").kind(),
        ErrorKind::Length
    );
}

#[test]
fn borrowed_types_that_are_not_sync_still_validate() {
    let hits = Cell::new(0);
    let tally = Tally {
        name: "much-too-long",
        hits: &hits,
    };

    hits.set(1);

    assert_eq!(
        tally.validate().expect_err("too long").kind(),
        ErrorKind::Length
    );
    assert_eq!(tally.hits.get(), 1);
}

#[test]
fn no_async_types_validate_synchronously() {
    assert!(SyncOnly { port: 80 }.validate().is_ok());
    assert_eq!(
        SyncOnly { port: 0 }.validate().expect_err("zero").kind(),
        ErrorKind::Range
    );
}

#[cfg(feature = "async")]
#[test]
fn borrowed_sync_types_get_the_async_impl() {
    fn validates_async<T: vetter::ValidateAsync>(_: &T) {}

    let text = String::from("local");
    let items = [text.as_str()];

    validates_async(&Req { name: &text });
    validates_async(&names("ab"));
    validates_async(&Slice { items: &items });
    validates_async(&Page {
        items: vec![Req { name: &text }],
        number: 1,
        labels: ["a"],
    });
}
