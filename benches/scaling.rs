//! How the async walk scales with the number of elements, for judging the async machinery
//! (joins and permit sources). `just bench` runs it;
//! `docs/plans/2026-12-08-violations-walk/scaling.md` holds the results.
//!
//! Uses vetter's public API only. Before the timed benches it prints a counts table: top-level
//! polls of the validation future and async validators started, which is where doomed validator
//! calls show up.

#[path = "scaling/fixture.rs"]
mod fixture;

use std::hint::black_box;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use divan::counter::ItemsCount;
use vetter::{Limit, Permits, Unbounded, ValidateAsync};

use self::fixture::{Batch, Cx, Input, SIZES, reset_started, size_name, started};

/// Unparks the thread that is blocked on a future.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

/// Runs `future` to completion on the current thread, parking on `Pending` until the waker fires,
/// as a real executor does. Returns the output and the number of polls.
fn block_on<F: Future>(future: F) -> (F::Output, usize) {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut future = pin!(future);
    let mut polls = 0;

    loop {
        polls += 1;

        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return (output, polls);
        }

        thread::park();
    }
}

/// Validates `batch` and returns how many errors it found.
fn run<P: Permits>(batch: &Batch, input: Input, permits: &P) -> (usize, usize) {
    match input {
        Input::Valid | Input::FailFast => {
            let (result, polls) = block_on(batch.validate_async_limited_in(&Cx, permits));

            (usize::from(result.is_err()), polls)
        }
        Input::CollectAll => {
            let (result, polls) = block_on(batch.validate_all_async_limited_in(&Cx, permits));

            (result.err().map_or(0, |errors| errors.len()), polls)
        }
    }
}

/// Prints the counts table: one untimed call per size, input and permit source.
fn print_counts() {
    println!("counts (one untimed call each)");
    println!(
        "{:<8} {:>6} {:<12} {:<10} {:>10} {:>8} {:>7}",
        "size", "n", "input", "permits", "polls", "started", "errors"
    );

    for size in SIZES {
        for input in Input::ALL {
            let batch = Batch::of(size, input);

            count_row(size, input, "unbounded", &batch, &Unbounded);
            count_row(size, input, "limit-64", &batch, &Limit::default());
            count_row(size, input, "limit-4", &batch, &limit(4));
        }
    }

    println!();
}

fn limit(slots: usize) -> Limit {
    Limit::new(slots.try_into().expect("slots are not zero"))
}

fn count_row<P: Permits>(size: usize, input: Input, name: &str, batch: &Batch, permits: &P) {
    reset_started();

    let (errors, polls) = run(batch, input, permits);

    println!(
        "{:<8} {size:>6} {:<12} {name:<10} {polls:>10} {:>8} {errors:>7}",
        size_name(size),
        input.name(),
        started()
    );
}

/// Benches one permit source: `$fresh` builds the source for each validation call.
macro_rules! benches {
    ($module:ident, $fresh:expr) => {
        mod $module {
            use super::*;

            fn bench(bencher: divan::Bencher, size: usize, input: Input) {
                let batch = Batch::of(size, input);

                bencher
                    .counter(ItemsCount::new(size))
                    .bench(|| run(black_box(&batch), input, &$fresh));
            }

            #[divan::bench(args = SIZES, max_time = 0.3)]
            fn valid(bencher: divan::Bencher, size: usize) {
                bench(bencher, size, Input::Valid);
            }

            #[divan::bench(args = SIZES, max_time = 0.3)]
            fn fail_fast(bencher: divan::Bencher, size: usize) {
                bench(bencher, size, Input::FailFast);
            }

            #[divan::bench(args = SIZES, max_time = 0.3)]
            fn collect_all(bencher: divan::Bencher, size: usize) {
                bench(bencher, size, Input::CollectAll);
            }
        }
    };
}

benches!(unbounded, Unbounded);
benches!(limit_64, Limit::default());
benches!(limit_4, limit(4));

fn main() {
    print_counts();
    divan::main();
}
