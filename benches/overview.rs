//! Everything in one run: every case of the `validate` and `scaling` suites with
//! `divan::AllocProfiler` as the global allocator, so one run shows time, throughput (elements per
//! second) and allocations per benchmark. `just bench overview` runs it.
//!
//! The times include the profiler's overhead, measured on the machine the benches were written on
//! (median of three `validate` runs, `--skip async`): nothing on the valid rows, which allocate
//! nothing (`Server/Valid` 19.7 ns without, 19.4 ns with), but +6% to +9% on the fastest rows
//! that allocate (`Server/Many` 30.2 vs 31.9 ns, `Server/One` 33.2 vs 36.2 ns in `validate`) and
//! up to about +10% on the small `scaling` sizes (1 and 10 elements, one run).
//! Take the pure numbers from `timing`, and allocations alone from `alloc`.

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
    divan::main();
}
