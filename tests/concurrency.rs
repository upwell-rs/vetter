//! Async validation order: every sync rule once, then a gated join of the async checks.
//!
//! Lookups stay pending for a set number of polls, waking themselves each time, and the executor
//! counts the polls it makes when woken, so a join shows as the longest lookup and a sequence as
//! their sum.

#![cfg(all(feature = "derive", feature = "async"))]

#[path = "common/executor.rs"]
mod executor;
#[path = "concurrency/fixtures.rs"]
mod fixtures;
#[path = "concurrency/limits.rs"]
mod limits;
#[path = "concurrency/polls.rs"]
mod polls;
#[path = "concurrency/stream.rs"]
mod stream;

use vetter::{ErrorKind, Unbounded, Validate, ValidateAsync};

use executor::{block_on, count_polls};
use fixtures::{Lab, branch, k77_first, leaf, path, reversed, steady, tree};

#[test]
fn a_sync_failure_starts_no_async_call_when_failing_fast() {
    let lab = Lab::new(steady);
    let mut tree = tree();

    leaf(&mut tree, 9, 9).qty = 0;

    let (result, polls) = count_polls(tree.validate_async_in(&lab));

    let error = result.expect_err("the last leaf's quantity is zero");

    assert_eq!(error.kind(), ErrorKind::Range);
    assert_eq!(path(&error), "branches[9].leaves[9].qty");
    assert_eq!(lab.probe.started(), 0);
    assert_eq!(polls, 1);
}

#[test]
fn collecting_checks_every_well_formed_field_in_position_order() {
    let lab = Lab {
        unknown: &["k34", "tree"],
        ..Lab::new(reversed)
    };
    let mut tree = tree();

    leaf(&mut tree, 0, 0).key = String::new();
    leaf(&mut tree, 1, 2).qty = 0;

    let result = block_on(tree.validate_all_async_sorted_in(&lab));
    let sync = tree.validate_all_in(&lab).expect_err("two sync failures");

    let errors = result.expect_err("two sync and two async failures");
    let found: Vec<_> = errors
        .iter()
        .map(|error| (path(error), error.kind()))
        .collect();
    let sync_paths: Vec<_> = sync.iter().map(path).collect();

    assert_eq!(
        found,
        [
            ("branches[0].leaves[0].key".to_owned(), ErrorKind::Length),
            ("branches[1].leaves[2].qty".to_owned(), ErrorKind::Range),
            ("branches[3].leaves[4].key".to_owned(), ErrorKind::Other),
            ("name".to_owned(), ErrorKind::Other),
        ]
    );
    assert_eq!(
        sync_paths,
        ["branches[0].leaves[0].key", "branches[1].leaves[2].qty"]
    );
    assert_eq!(lab.probe.started(), 100);
    assert_eq!(lab.probe.finished(), 100);
}

#[test]
fn collecting_skips_only_the_lookup_of_a_malformed_value() {
    let lab = Lab::new(steady);
    let mut tree = tree();

    leaf(&mut tree, 4, 4).key = "far-too-long".to_owned();

    let result = block_on(tree.validate_all_async_in(&lab));

    let errors = result.expect_err("one malformed key");

    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors.first().map(path).as_deref(),
        Some("branches[4].leaves[4].key")
    );
    assert_eq!(lab.probe.started(), 100);
}

#[test]
fn a_collection_failing_its_own_rules_gets_no_async_checks_when_collecting() {
    let lab = Lab {
        unknown: &["k12", "tree"],
        ..Lab::new(steady)
    };
    let mut tree = tree();

    tree.branches.push(branch(10, 10));
    leaf(&mut tree, 1, 2).qty = 0;

    let fast = block_on(tree.validate_async_in(&lab));
    let all = block_on(tree.validate_all_async_in(&lab));

    let errors = all.expect_err("too many branches, a zero quantity and an unknown name");
    let found: Vec<_> = errors
        .iter()
        .map(|error| (path(error), error.kind()))
        .collect();

    assert_eq!(path(&fast.expect_err("too many branches")), "branches");
    assert_eq!(
        found,
        [
            ("branches".to_owned(), ErrorKind::Length),
            ("branches[1].leaves[2].qty".to_owned(), ErrorKind::Range),
            ("name".to_owned(), ErrorKind::Other),
        ]
    );
    assert_eq!(lab.probe.started(), 1);
}

#[test]
fn a_failing_inner_collection_leaves_its_siblings_checked() {
    let lab = Lab {
        unknown: &["k34", "k56"],
        ..Lab::new(steady)
    };
    let mut tree = tree();

    tree.branches[3] = branch(3, 11);

    let result = block_on(tree.validate_all_async_in(&lab));

    let errors = result.expect_err("an overfull branch and an unknown key");
    let found: Vec<_> = errors
        .iter()
        .map(|error| (path(error), error.kind()))
        .collect();

    assert_eq!(
        found,
        [
            ("branches[3].leaves".to_owned(), ErrorKind::Length),
            ("branches[5].leaves[6].key".to_owned(), ErrorKind::Other),
        ]
    );
    assert_eq!(lab.probe.started(), 91);
}

#[test]
fn sibling_and_element_checks_overlap() {
    let lab = Lab::new(steady);
    let tree = tree();

    let (fast, fast_polls) = count_polls(tree.validate_async_limited_in(&lab, &Unbounded));
    let (all, all_polls) = count_polls(tree.validate_all_async_limited_in(&lab, &Unbounded));

    assert!(fast.is_ok());
    assert!(all.is_ok());
    assert_eq!(fast_polls, 6);
    assert_eq!(all_polls, 6);
    assert_eq!(lab.probe.started(), 202);
    assert_eq!(lab.probe.peak(), 101);
}

#[test]
fn failing_fast_returns_the_first_failure_to_finish_and_drops_the_rest() {
    let lab = Lab {
        unknown: &["k33", "k77"],
        ..Lab::new(k77_first)
    };
    let tree = tree();

    let (result, polls) = count_polls(tree.validate_async_limited_in(&lab, &Unbounded));

    let error = result.expect_err("two unknown keys");

    assert_eq!(path(&error), "branches[7].leaves[7].key");
    assert_eq!(polls, 2);
    assert_eq!(lab.probe.started(), 101);
    assert_eq!(lab.probe.finished(), 1);
    assert_eq!(lab.probe.in_flight(), 0);
}
