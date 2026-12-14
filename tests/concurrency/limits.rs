//! How many async validator calls run at once: the default, a smaller [`Limit`] and a permit
//! source of the caller's own.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};

use vetter::{
    AsyncChecks, DEFAULT_ASYNC_LIMIT, Limit, Permits, Unbounded, Validate, ValidateAsync,
};

use super::executor::{assert_send, block_on, count_polls};
use super::fixtures::{Lab, Leaf, both, path, steady, tree};

fn limit(slots: usize) -> Limit {
    Limit::new(NonZeroUsize::new(slots).expect("tests use a non-zero limit"))
}

/// A caller's permit source: a [`Limit`] that also counts the permits it has out.
struct Pool {
    limit: Limit,
    out: AtomicUsize,
    peak: AtomicUsize,
}

impl Pool {
    fn new(slots: usize) -> Self {
        Self {
            limit: limit(slots),
            out: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
        }
    }
}

/// One permit of a [`Pool`], counted until dropped.
struct Lease<'a>(&'a Pool);

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.0.out.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Permits for Pool {
    async fn permit(&self) -> impl Send {
        let slot = self.limit.permit().await;
        let out = self.out.fetch_add(1, Ordering::SeqCst) + 1;

        self.peak.fetch_max(out, Ordering::SeqCst);

        (slot, Lease(self))
    }
}

#[test]
fn the_default_caps_a_wide_tree_at_the_default_limit() {
    let lab = Lab::new(steady);
    let tree = tree();

    let (fast, fast_polls) = count_polls(tree.validate_async_in(&lab));
    let (all, all_polls) = count_polls(tree.validate_all_async_in(&lab));

    assert!(fast.is_ok());
    assert!(all.is_ok());
    assert_eq!(DEFAULT_ASYNC_LIMIT.get(), 64);
    assert_eq!(lab.probe.peak(), DEFAULT_ASYNC_LIMIT.get());
    assert_eq!(lab.probe.started(), 202);
    assert_eq!(lab.probe.finished(), 202);
    assert!(
        fast_polls > 6 && all_polls > 6,
        "{fast_polls} and {all_polls} polls"
    );
}

#[test]
fn a_smaller_limit_caps_both_modes() {
    let lab = Lab::new(steady);
    let tree = tree();
    let four = limit(4);

    let (fast, fast_polls) = count_polls(tree.validate_async_limited_in(&lab, &four));
    let (all, all_polls) = count_polls(tree.validate_all_async_limited_in(&lab, &four));

    assert!(fast.is_ok());
    assert!(all.is_ok());
    assert_eq!(lab.probe.peak(), 4);
    assert_eq!(lab.probe.started(), 202);
    assert_eq!(lab.probe.finished(), 202);
    assert!(
        fast_polls >= 101_usize.div_ceil(4) * 5,
        "{fast_polls} polls"
    );
    assert!(all_polls >= 101_usize.div_ceil(4) * 5, "{all_polls} polls");
    assert_eq!(format!("{four:?}"), "Limit { available: 4, waiting: 0 }");
}

#[test]
fn a_shared_permit_source_caps_concurrent_validations_together() {
    let lab = Lab::new(steady);
    let (left, right) = (tree(), tree());
    let pool = Pool::new(6);

    let (fast, all) = block_on(both(
        left.validate_async_limited_in(&lab, &pool),
        right.validate_all_async_limited_in(&lab, &pool),
    ));

    assert!(fast.is_ok());
    assert!(all.is_ok());
    assert_eq!(lab.probe.started(), 202);
    assert_eq!(lab.probe.peak(), 6);
    assert_eq!(pool.peak.load(Ordering::SeqCst), 6);
    assert_eq!(pool.out.load(Ordering::SeqCst), 0);
}

#[test]
fn failing_fast_returns_every_permit_of_the_checks_it_drops() {
    let lab = Lab {
        unknown: &["k02"],
        ..Lab::new(steady)
    };
    let tree = tree();
    let four = limit(4);

    let result = block_on(tree.validate_async_limited_in(&lab, &four));
    let error = result.expect_err("an unknown key");

    assert_eq!(path(&error), "branches[0].leaves[2].key");
    assert_eq!(lab.probe.started(), 4);
    assert_eq!(lab.probe.in_flight(), 0);
    assert_eq!(format!("{four:?}"), "Limit { available: 4, waiting: 0 }");

    let again = block_on(tree.validate_all_async_limited_in(&lab, &four));

    assert_eq!(again.map_err(|errors| errors.len()), Err(1));
    assert_eq!(lab.probe.peak(), 4);
}

#[test]
fn futures_are_send() {
    let lab = Lab::new(steady);
    let tree = tree();
    let four = limit(4);

    assert_send(&tree.validate_async_in(&lab));
    assert_send(&tree.validate_all_async_in(&lab));
    assert_send(&tree.validate_async_limited_in(&lab, &four));
    assert_send(&tree.validate_all_async_limited_in(&lab, &Unbounded));
    assert_send(&tree.validate_all_async_sorted_in(&lab));
    assert_send(&tree.validate_all_async_sorted_limited_in(&lab, &four));
    assert_send(&tree.check_all_async_in(&lab, &four));
    assert_send(&tree.branches.validate_async_in(&lab));
}

/// No async check anywhere: validates asynchronously in the unit context.
#[derive(Validate)]
struct Plain {
    #[validate(range(min = 1))]
    count: u32,
}

#[test]
fn the_unit_context_needs_no_permit_source() {
    let plain = vec![Plain { count: 0 }, Plain { count: 1 }, Plain { count: 0 }];

    let (fast, fast_polls) = count_polls(plain.validate_async_in(&()));
    let (all, all_polls) = count_polls(plain.validate_all_async_in(&()));
    let (_permit, permit_polls) = count_polls(Unbounded.permit());

    let errors = all.expect_err("two zero counts");
    let paths: Vec<_> = errors.iter().map(path).collect();

    assert_eq!(path(&fast.expect_err("a zero count")), "[0].count");
    assert_eq!(paths, ["[0].count", "[2].count"]);
    assert_eq!((fast_polls, all_polls, permit_polls), (1, 1, 1));
    const { assert!(<Vec<Plain> as AsyncChecks<()>>::EMPTY) };
    const { assert!(!<Vec<Leaf> as AsyncChecks<Lab>>::EMPTY) };
}
