//! The stream of violations and collecting: the sync ones first, then each check's as soon as it
//! finishes, against the declaration order of sorting.

use std::future::poll_fn;
use std::pin::pin;
use std::task::Poll;

use futures_core::Stream;
use vetter::{
    ErrorKind, ErrorSet, Limit, Unbounded, Validate, ValidateAsync, ValidationError,
    ValidationErrors,
};

use super::executor::{assert_send, block_on};
use super::fixtures::{Lab, Lookup, leaf, path, reversed, steady, tree};

/// Two looked-up keys: the second can answer before the first.
#[derive(Validate)]
struct Pair {
    #[validate(async_using = Lookup)]
    first: String,
    #[validate(async_using = Lookup)]
    second: String,
}

/// `first` answers after eight polls, `second` after one.
fn second_first(key: &str) -> usize {
    match key {
        "first" => 8,
        _ => 1,
    }
}

fn pair() -> Pair {
    Pair {
        first: "first".to_owned(),
        second: "second".to_owned(),
    }
}

/// The path of every violation of `stream`, in the order handed out.
fn paths<S, E>(stream: S) -> Vec<String>
where
    S: Stream<Item = ValidationError<E>>,
    E: ErrorSet,
{
    let mut stream = pin!(stream);
    let mut found = Vec::new();

    block_on(poll_fn(|cx| {
        loop {
            match stream.as_mut().poll_next(cx) {
                Poll::Ready(Some(error)) => found.push(path(&error)),
                Poll::Ready(None) => return Poll::Ready(()),
                Poll::Pending => return Poll::Pending,
            }
        }
    }));

    found
}

#[test]
fn a_later_field_that_finishes_first_comes_first() {
    let lab = Lab {
        unknown: &["first", "second"],
        ..Lab::new(second_first)
    };
    let pair = pair();

    let streamed = paths(pair.violations_async_in(&lab, &Unbounded));
    let collected = block_on(pair.validate_all_async_sorted_in(&lab)).expect_err("both unknown");
    let fast = block_on(pair.validate_async_in(&lab)).expect_err("both unknown");

    let collected: Vec<_> = collected.iter().map(path).collect();

    assert_eq!(streamed, ["second", "first"]);
    assert_eq!(collected, ["first", "second"]);
    assert_eq!(path(&fast), "second");
}

#[test]
fn elements_come_as_they_finish_and_sync_violations_first() {
    let lab = Lab {
        unknown: &["k34", "k56"],
        ..Lab::new(reversed)
    };
    let mut tree = tree();

    leaf(&mut tree, 0, 0).key = String::new();
    leaf(&mut tree, 1, 2).qty = 0;

    let streamed = paths(tree.violations_async_in(&lab, &Unbounded));
    let started = lab.probe.started();
    let collected = block_on(tree.validate_all_async_sorted_in(&lab)).expect_err("four failures");

    let collected: Vec<_> = collected.iter().map(path).collect();

    assert_eq!(
        streamed,
        [
            "branches[0].leaves[0].key",
            "branches[1].leaves[2].qty",
            "branches[5].leaves[6].key",
            "branches[3].leaves[4].key",
        ]
    );
    assert_eq!(
        collected,
        [
            "branches[0].leaves[0].key",
            "branches[1].leaves[2].qty",
            "branches[3].leaves[4].key",
            "branches[5].leaves[6].key",
        ]
    );
    assert_eq!(started, 100);
    assert_eq!(lab.probe.started(), 200);
}

#[test]
fn a_stream_never_polled_starts_no_check() {
    let lab = Lab::new(steady);
    let tree = tree();
    let limit = Limit::default();

    let stream = tree.violations_async_in(&lab, &limit);

    assert_send(&stream);
    drop(stream);
    assert_eq!(lab.probe.started(), 0);
}

/// Two looked-up keys between two sync rules.
#[derive(Validate)]
struct Form {
    #[validate(length(min = 1))]
    title: String,
    #[validate(async_using = Lookup)]
    first: String,
    #[validate(async_using = Lookup)]
    second: String,
    #[validate(range(min = 1))]
    count: u32,
}

/// A form failing every rule: an empty title, two unknown keys and a zero count.
fn failing_form() -> (Form, Lab) {
    let form = Form {
        title: String::new(),
        first: "first".to_owned(),
        second: "second".to_owned(),
        count: 0,
    };
    let lab = Lab {
        unknown: &["first", "second"],
        ..Lab::new(second_first)
    };

    (form, lab)
}

/// Every lookup answers on its first poll.
fn instant(_key: &str) -> usize {
    0
}

/// The path of each violation collected, in order.
fn collected_paths<E: ErrorSet>(errors: &ValidationErrors<E>) -> Vec<String> {
    errors.iter().map(path).collect()
}

#[test]
fn collecting_hands_out_sync_violations_first_then_each_check_as_it_finishes() {
    let (form, lab) = failing_form();

    let collected = block_on(form.validate_all_async_in(&lab)).expect_err("four failures");
    let limited =
        block_on(form.validate_all_async_limited_in(&lab, &Unbounded)).expect_err("four failures");
    let streamed = paths(form.violations_async_in(&lab, &Unbounded));

    assert_eq!(
        collected_paths(&collected),
        ["title", "count", "second", "first"]
    );
    assert_eq!(collected_paths(&limited), collected_paths(&collected));
    assert_eq!(streamed, collected_paths(&collected));
}

#[test]
fn a_check_that_finishes_on_its_first_poll_still_comes_after_every_sync_violation() {
    let (form, lab) = failing_form();
    let lab = Lab {
        latency: instant,
        ..lab
    };

    let collected = block_on(form.validate_all_async_in(&lab)).expect_err("four failures");
    let streamed = paths(form.violations_async_in(&lab, &Unbounded));

    assert_eq!(
        collected_paths(&collected),
        ["title", "count", "first", "second"]
    );
    assert_eq!(streamed, collected_paths(&collected));
}

#[test]
fn sorting_returns_declaration_order_whatever_order_the_checks_finish_in() {
    let (form, lab) = failing_form();

    let sorted = block_on(form.validate_all_async_sorted_in(&lab)).expect_err("four failures");
    let limited = block_on(form.validate_all_async_sorted_limited_in(&lab, &Unbounded))
        .expect_err("four failures");
    let sync = form.validate_all_in(&lab).expect_err("two sync failures");

    assert_eq!(
        collected_paths(&sorted),
        ["title", "first", "second", "count"]
    );
    assert_eq!(collected_paths(&limited), collected_paths(&sorted));
    assert_eq!(collected_paths(&sync), ["title", "count"]);
}

/// A leaf with a looked-up key and a capped count.
#[derive(Validate)]
struct Small {
    #[validate(async_using = Lookup)]
    key: String,
    #[validate(range(max = 5))]
    n: u32,
}

/// A nested collection, then a field-level rule.
#[derive(Validate)]
struct Mini {
    #[validate(nested)]
    a: Vec<Small>,
    #[validate(length(max = 1))]
    b: String,
}

/// An unknown key, so its lookup fails, with a count over the cap.
fn over(key: &str) -> Small {
    Small {
        key: key.to_owned(),
        n: 9,
    }
}

/// Collects `value` three ways, unbounded and limited: the sync violations come first in the
/// order of `validate_all_in`, then the lookups in some order.
fn assert_sync_order<T>(value: &T, lab: &Lab, lookups: &[&str])
where
    T: ValidateAsync<Lab> + Validate<Lab>,
{
    let sync = collected_paths(&value.validate_all_in(lab).expect_err("sync failures"));
    let mut expected = sync.clone();

    expected.extend(lookups.iter().map(|lookup| (*lookup).to_owned()));

    let collected = block_on(value.validate_all_async_in(lab)).expect_err("failures");
    let limited = block_on(value.validate_all_async_limited_in(lab, &Limit::default()))
        .expect_err("failures");
    let streamed = paths(value.violations_async_in(lab, &Unbounded));

    for found in [
        collected_paths(&collected),
        collected_paths(&limited),
        streamed,
    ] {
        let (first, rest) = found.split_at(sync.len().min(found.len()));
        let mut rest = rest.to_vec();
        let mut lookups = lookups.to_vec();

        rest.sort_unstable();
        lookups.sort_unstable();

        assert_eq!(first, sync);
        assert_eq!(rest, lookups);
        assert_eq!(found.len(), expected.len());
    }
}

#[test]
fn a_nested_sync_violation_comes_before_a_later_fields_own() {
    let mini = Mini {
        a: vec![over("k")],
        b: "bb".to_owned(),
    };

    for latency in [instant, steady] {
        let lab = Lab {
            unknown: &["k"],
            ..Lab::new(latency)
        };

        let sync = collected_paths(&mini.validate_all_in(&lab).expect_err("two sync failures"));

        assert_eq!(sync, ["a[0].n", "b"]);
        assert_sync_order(&mini, &lab, &["a[0].key"]);
    }
}

/// Nested two levels deep, through `Vec<Vec<_>>` and `Option<Box<_>>`, around field-level rules,
/// a gated nested field and a `schema` check.
#[derive(Validate)]
#[validate(schema = never)]
struct Deep {
    #[validate(length(max = 1), async_using = Lookup)]
    head: String,
    #[validate(nested)]
    grid: Vec<Vec<Small>>,
    #[validate(nested)]
    mini: Option<Box<Mini>>,
    #[validate(length(max = 1))]
    #[validate(nested)]
    gated: Vec<Small>,
    #[validate(range(max = 5))]
    tail: u32,
}

/// A `schema` function that rejects everything, at the struct itself.
fn never(_deep: &Deep) -> Result<(), ValidationError<DeepErrors>> {
    Err(ValidationError::invalid(ErrorKind::Other, "deep"))
}

#[test]
fn nested_sync_violations_two_levels_deep_come_in_the_order_of_validate_all_in() {
    let deep = Deep {
        head: "hh".to_owned(),
        grid: vec![vec![over("g00")], vec![over("g10"), over("g11")]],
        mini: Some(Box::new(Mini {
            a: vec![over("m0")],
            b: "bb".to_owned(),
        })),
        gated: vec![over("x0"), over("x1")],
        tail: 9,
    };

    for latency in [instant, steady, reversed] {
        let lab = Lab {
            unknown: &["g00", "g10", "g11", "m0", "x0", "x1"],
            ..Lab::new(latency)
        };

        let sync = collected_paths(&deep.validate_all_in(&lab).expect_err("sync failures"));

        assert_eq!(
            sync,
            [
                "head",
                "grid[0][0].n",
                "grid[1][0].n",
                "grid[1][1].n",
                "mini.a[0].n",
                "mini.b",
                "gated",
                "gated[0].n",
                "gated[1].n",
                "tail",
                "",
            ]
        );
        assert_sync_order(
            &deep,
            &lab,
            &[
                "grid[0][0].key",
                "grid[1][0].key",
                "grid[1][1].key",
                "mini.a[0].key",
            ],
        );
    }
}
