//! The time benches with the system allocator, for numbers free of any profiling overhead: the
//! `validate` suite (the walks, flat and nested, sync and async) and the `scaling` suite (the async
//! walk against the number of elements, with elements per second). `just bench timing` runs it.
//!
//! `alloc` reports the same cases' allocations, and `overview` reports time, throughput and
//! allocations together at the cost of the profiler's overhead.
//! `docs/plans/2026-12-08-violations-walk/scaling.md` holds the scaling results.

/// The scaling suite fixture: a parent with a `Vec` of items and an async validator.
#[path = "scaling/fixture.rs"]
mod fixture;
/// The validate suite fixtures: flat and nested inputs for each case.
mod fixtures;

include!("suites/validate.rs");
include!("suites/scaling.rs");

fn main() {
    scaling_support::print_counts();
    divan::main();
}
