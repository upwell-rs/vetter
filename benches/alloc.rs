//! The allocations of the same cases as `timing`, with `divan::AllocProfiler` as the global
//! allocator: for each benchmark the number and bytes of allocations, deallocations and the peak
//! (`max alloc`) per iteration. `just bench alloc` runs it.
//!
//! Counts and bytes do not vary between iterations, so it takes few samples; its times include
//! the profiler's overhead and are not for comparing, use `timing` for those.

/// The scaling suite fixture: a parent with a `Vec` of items and an async validator.
#[path = "scaling/fixture.rs"]
mod fixture;
/// The validate suite fixtures: flat and nested inputs for each case.
mod fixtures;

include!("suites/validate.rs");
include!("suites/scaling.rs");

/// Counts every allocation the benchmarks make.
#[global_allocator]
static ALLOC: divan::AllocProfiler = divan::AllocProfiler::system();

fn main() {
    scaling_support::print_counts();
    divan::Divan::default()
        .sample_count(10)
        .config_with_args()
        .main();
}
