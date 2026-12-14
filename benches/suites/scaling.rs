// The scaling suite: how the async walk scales with the number of elements, for judging the async
// machinery (joins and permit sources). Included at the root of a bench target (`include!`) after
// `mod fixture;` (`benches/scaling/fixture.rs`), so the benchmark paths, `limit_4/collect_all/1000`
// and the like, do not depend on which target runs it. Every sized bench carries an items counter,
// so divan prints elements per second. `print_counts` is the untimed counts table a target prints
// before its timed benches.
//
// Uses vetter's public API only.

/// What the scaling benches share: the executor, the runner and the counts table.
mod scaling_support {
    use std::pin::pin;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};
    use std::thread::{self, Thread};

    use vetter::{Limit, Permits, Unbounded, ValidateAsync};

    use crate::fixture::{Batch, Cx, Input, SIZES, reset_started, size_name, started};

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

    /// Runs `future` to completion on the current thread, parking on `Pending` until the waker
    /// fires, as a real executor does. Returns the output and the number of polls.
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

    /// Validates `batch` and returns how many errors it found and how many polls it took.
    pub fn run<P: Permits>(batch: &Batch, input: Input, permits: &P) -> (usize, usize) {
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

    /// A [`Limit`] of `slots` permits.
    pub fn limit(slots: usize) -> Limit {
        Limit::new(slots.try_into().expect("slots are not zero"))
    }

    /// Prints the counts table: one untimed call per size, input and permit source. It costs
    /// 45 validations of up to 10 000 elements on every run, so `VETTER_BENCH_COUNTS=0` skips it
    /// (divan does not tell a bench binary which benchmarks a run selects);
    /// `scripts/profile.sh` and `scripts/bench-counters.sh` set it, so profiles and counters
    /// cover the selected benchmarks and not the table.
    pub fn print_counts() {
        if std::env::var_os("VETTER_BENCH_COUNTS").is_some_and(|value| value == "0") {
            return;
        }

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

    /// Prints one row of the counts table: runs `batch` once and reports the polls, the calls
    /// started and the errors.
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
}

/// Benches one permit source: `$fresh` builds the source for each validation call.
macro_rules! scaling_benches {
    ($module:ident, $fresh:expr) => {
        /// The benches of one permit source.
        mod $module {
            use std::hint::black_box;

            use divan::counter::ItemsCount;

            use crate::fixture::{Batch, Input, SIZES};
            use crate::scaling_support::run;

            /// Benches one input of `size` elements with a fresh permit source per call.
            fn bench(bencher: divan::Bencher, size: usize, input: Input) {
                let batch = Batch::of(size, input);

                bencher
                    .counter(ItemsCount::new(size))
                    .bench(|| run(black_box(&batch), input, &$fresh));
            }

            /// Valid elements at each size.
            #[divan::bench(args = SIZES, max_time = 0.3)]
            fn valid(bencher: divan::Bencher, size: usize) {
                bench(bencher, size, Input::Valid);
            }

            /// One failing element at each size, stopping at the first error.
            #[divan::bench(args = SIZES, max_time = 0.3)]
            fn fail_fast(bencher: divan::Bencher, size: usize) {
                bench(bencher, size, Input::FailFast);
            }

            /// Failing elements at each size, collecting every error.
            #[divan::bench(args = SIZES, max_time = 0.3)]
            fn collect_all(bencher: divan::Bencher, size: usize) {
                bench(bencher, size, Input::CollectAll);
            }
        }
    };
}

scaling_benches!(unbounded, vetter::Unbounded);
scaling_benches!(limit_64, vetter::Limit::default());
scaling_benches!(limit_4, crate::scaling_support::limit(4));
