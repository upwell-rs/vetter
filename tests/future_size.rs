//! How large the future (or stream) of every async walk is, for a small, a wide and a nested
//! type: a report, and guards against sizes that multiply with the fields or double.
//!
//! An `async fn` that joins two futures keeps them as its arguments and again inside the join it
//! awaits, so a chain of one such join per field multiplies the size at every link: the fail-fast
//! future of `Wide` below took 848 MB before the joins became plain structs, and an `async move`
//! block around an `Option`'s check doubled it for each `Option`. The collecting walks held their
//! stream twice the same way, as an `async fn` argument and pinned inside.
//!
//! The guards, one test each:
//!
//! - every walk stays under a generous bound linear in the type's checks, which a size that
//!   multiplies per field passes by orders of magnitude;
//! - the fail-fast walks and the stream stay under 1.5 times the size measured for this file's
//!   types, so one that holds its checks twice fails;
//! - each collecting walk adds at most [`COLLECTOR`] bytes to the stream it collects, so one that
//!   holds the stream twice fails;
//! - a `Box` or two `Option`s add at most [`WRAPPERS`] bytes to any walk.
//!
//! Sizes are measured on the types, from closures that are never called, so a regression fails an
//! assertion instead of overflowing the stack. `just future-sizes` prints the tables.

#![cfg(all(feature = "derive", feature = "async"))]

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::mem::size_of;

use vetter::{AsyncValidator, Limit, Outcome, Resolve, ResolveError, Validate, ValidateAsync};

/// A context handing out [`Listed`].
struct Cx;

/// An async validator that passes at once.
struct Listed;

impl AsyncValidator<String> for Listed {
    type Error = Infallible;
    type Code = vetter::NoCode;

    async fn validate(&self, _value: &String) -> Result<(), Outcome<Infallible>> {
        Ok(())
    }
}

impl Resolve<Listed> for Cx {
    fn resolve(&self) -> Result<Listed, ResolveError> {
        Ok(Listed)
    }
}

/// Two async fields.
#[derive(Default, Validate)]
struct Small {
    #[validate(length(min = 1), async_using = Listed)]
    name: String,
    #[validate(async_using = Listed)]
    email: String,
}

/// Fourteen async fields: fourteen nested joins.
#[derive(Default, Validate)]
struct Wide {
    #[validate(async_using = Listed)]
    f00: String,
    #[validate(async_using = Listed)]
    f01: String,
    #[validate(async_using = Listed)]
    f02: String,
    #[validate(async_using = Listed)]
    f03: String,
    #[validate(async_using = Listed)]
    f04: String,
    #[validate(async_using = Listed)]
    f05: String,
    #[validate(async_using = Listed)]
    f06: String,
    #[validate(async_using = Listed)]
    f07: String,
    #[validate(async_using = Listed)]
    f08: String,
    #[validate(async_using = Listed)]
    f09: String,
    #[validate(async_using = Listed)]
    f10: String,
    #[validate(async_using = Listed)]
    f11: String,
    #[validate(async_using = Listed)]
    f12: String,
    #[validate(async_using = Listed)]
    f13: String,
}

/// One async field, nested in [`Nested`] in every wrapper.
#[derive(Default, Validate)]
struct Leaf {
    #[validate(async_using = Listed)]
    sku: String,
}

/// An async field beside nested values in a `Vec`, an `Option`, a `Box`, a `BTreeMap` and a
/// struct.
#[derive(Default, Validate)]
struct Nested {
    #[validate(async_using = Listed)]
    name: String,
    #[validate(nested)]
    items: Vec<Leaf>,
    #[validate(nested)]
    primary: Option<Leaf>,
    #[validate(nested)]
    boxed: Box<Leaf>,
    #[validate(nested)]
    by_key: BTreeMap<String, Leaf>,
    #[validate(nested)]
    small: Small,
}

/// The async walks, in the order of [`sizes`].
const WALKS: [&str; 7] = [
    "validate_async_in",
    "validate_async_limited_in",
    "validate_all_async_in",
    "validate_all_async_limited_in",
    "validate_all_async_sorted_in",
    "validate_all_async_sorted_limited_in",
    "violations_async_in (stream)",
];

/// What any walk may take, in bytes, besides [`PER_CHECK`] for each async check.
///
/// Both are generous: each walk of these types stays well below its bound, which a join per field
/// that multiplies the size passes by orders of magnitude at fourteen fields. They do not catch a
/// walk that is merely twice as large; [`MEASURED`] does.
const BASE: usize = 2 * 1024;

/// What any walk may take, in bytes, for each async check of the type: each `async_using`
/// validator of its own fields, and each `nested` field, which counts once whatever it holds.
const PER_CHECK: usize = 1024;

/// The fail-fast walks' and the stream's sizes in bytes on a 64-bit target when this file was
/// written, per type: `validate_async_in`, `validate_async_limited_in`, `violations_async_in`.
///
/// Each may grow to 1.5 times its value and no further, so a walk that holds its checks twice
/// fails. Measured against the type's own past size rather than a model: the fail-fast and the
/// stream machinery differ, and a type's nested fields cost more per check than its validators.
/// A size that shrinks passes; one that grows on purpose is updated here from
/// `just future-sizes`.
const MEASURED: [(&str, [usize; 3]); 3] = [
    ("Small", [552, 472, 592]),
    ("Wide", [3048, 2968, 3424]),
    ("Nested", [1664, 1584, 1536]),
];

/// The rows of [`WALKS`] that [`MEASURED`] covers, in its order.
const MEASURED_ROWS: [usize; 3] = [0, 1, STREAM];

/// What a `Box` or two `Option`s around a type may add to any walk's size, in bytes.
const WRAPPERS: usize = 64;

/// What a collecting walk may add to the stream it collects, in bytes: the collector's state
/// and, without a permit source, the `Limit` it makes. Far less than a second copy of the
/// stream for every type here.
const COLLECTOR: usize = 256;

/// The rows of [`WALKS`] that collect the stream, and the row of the stream itself.
const COLLECTING: [usize; 4] = [2, 3, 4, 5];
const STREAM: usize = 6;

/// A type measured: its name, how many async checks it has, and each walk's size over it.
struct Shape {
    name: &'static str,
    checks: usize,
    sizes: [usize; 7],
}

impl Shape {
    fn new<T: ValidateAsync<Cx>>(name: &'static str, checks: usize, value: &T) -> Self {
        Self {
            name,
            checks,
            sizes: sizes(value),
        }
    }
}

/// The size of what `build` would return; `build` is never called.
fn size_of_returned<F>(_build: impl FnOnce() -> F) -> usize {
    size_of::<F>()
}

/// The size of each walk's future or stream over `value`, in the order of [`WALKS`].
fn sizes<T: ValidateAsync<Cx>>(value: &T) -> [usize; 7] {
    let cx = Cx;
    let limit = Limit::default();

    [
        size_of_returned(|| value.validate_async_in(&cx)),
        size_of_returned(|| value.validate_async_limited_in(&cx, &limit)),
        size_of_returned(|| value.validate_all_async_in(&cx)),
        size_of_returned(|| value.validate_all_async_limited_in(&cx, &limit)),
        size_of_returned(|| value.validate_all_async_sorted_in(&cx)),
        size_of_returned(|| value.validate_all_async_sorted_limited_in(&cx, &limit)),
        size_of_returned(|| value.violations_async_in(&cx, &limit)),
    ]
}

/// Prints the sizes of every walk over `shapes`, a column each.
fn report(shapes: &[Shape]) {
    let header: String = shapes
        .iter()
        .map(|shape| format!(" {:>22}", format!("{} ({})", shape.name, shape.checks)))
        .collect();

    println!("\n{:<38}{header}", "bytes (async checks)");

    for (row, walk) in WALKS.iter().enumerate() {
        let cells: String = shapes
            .iter()
            .map(|shape| format!(" {:>22}", shape.sizes[row]))
            .collect();

        println!("{walk:<38}{cells}");
    }
}

#[test]
fn every_async_walk_stays_under_a_bound_linear_in_the_checks() {
    let shapes = [
        Shape::new("Small", 2, &Small::default()),
        Shape::new("Wide", 14, &Wide::default()),
        Shape::new("Nested", 6, &Nested::default()),
    ];
    let mut too_large = Vec::new();

    report(&shapes);

    for shape in &shapes {
        let bound = BASE + PER_CHECK * shape.checks;

        for (walk, size) in WALKS.iter().zip(shape.sizes) {
            if size > bound {
                too_large.push(format!("{walk} on {}: {size} B > {bound} B", shape.name));
            }
        }
    }

    assert!(too_large.is_empty(), "{}", too_large.join("; "));
}

#[test]
fn a_box_or_two_options_add_at_most_wrappers_bytes_to_any_walk() {
    let shapes = [
        Shape::new("Wide", 14, &Wide::default()),
        Shape::new("Box<Wide>", 14, &Box::new(Wide::default())),
        Shape::new("Option<Option<Wide>>", 14, &Some(Some(Wide::default()))),
    ];
    let mut too_large = Vec::new();

    report(&shapes);

    for wrapped in &shapes[1..] {
        for ((walk, size), bare) in WALKS.iter().zip(wrapped.sizes).zip(shapes[0].sizes) {
            if size > bare + WRAPPERS {
                too_large.push(format!("{walk} on {}: {size} B > {bare} B", wrapped.name));
            }
        }
    }

    assert!(too_large.is_empty(), "{}", too_large.join("; "));
}

#[test]
fn each_collecting_walk_adds_at_most_collector_bytes_to_its_stream() {
    let shapes = [
        Shape::new("Small", 2, &Small::default()),
        Shape::new("Wide", 14, &Wide::default()),
        Shape::new("Nested", 6, &Nested::default()),
        Shape::new("Option<Option<Wide>>", 14, &Some(Some(Wide::default()))),
    ];
    let mut too_large = Vec::new();

    for shape in &shapes {
        let bound = shape.sizes[STREAM] + COLLECTOR;

        for row in COLLECTING {
            if shape.sizes[row] > bound {
                too_large.push(format!(
                    "{} on {}: {} B > {bound} B",
                    WALKS[row], shape.name, shape.sizes[row]
                ));
            }
        }
    }

    assert!(too_large.is_empty(), "{}", too_large.join("; "));
}

#[test]
fn fail_fast_walks_and_the_stream_stay_under_one_and_a_half_times_their_measured_size() {
    let shapes = [
        Shape::new("Small", 2, &Small::default()),
        Shape::new("Wide", 14, &Wide::default()),
        Shape::new("Nested", 6, &Nested::default()),
    ];
    let mut too_large = Vec::new();

    for (shape, (name, measured)) in shapes.iter().zip(MEASURED) {
        assert_eq!(shape.name, name, "`MEASURED` lists the shapes in order");

        for (row, measured) in MEASURED_ROWS.into_iter().zip(measured) {
            let bound = measured * 3 / 2;

            if shape.sizes[row] > bound {
                too_large.push(format!(
                    "{} on {name}: {} B > {bound} B",
                    WALKS[row], shape.sizes[row]
                ));
            }
        }
    }

    assert!(too_large.is_empty(), "{}", too_large.join("; "));
}
