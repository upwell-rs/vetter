// The validate suite: `validate`, `validate_all`, their async forms and the async violations
// stream, over the fixtures, flat and nested, on valid, one-failure and many-failure inputs.
// Included at the root of a bench target (`include!`) so the benchmark paths,
// `validate/Server/Valid` and the like, do not depend on which target runs it. It declares no
// root-level `use`, so it can sit beside the scaling suite.

/// What the validate benches share: the fixture trait and the executor.
mod validate_support {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use futures_core::Stream;
    use vetter::{Validate, ValidateAsync};

    use crate::fixtures::case::Case;
    use crate::fixtures::context::Cx;
    use crate::fixtures::flat::Server;
    use crate::fixtures::nested::CreateOrder;

    /// A fixture that builds each [`Case`].
    pub trait Fixture: Validate<Cx> + ValidateAsync<Cx> + Sync {
        /// Builds the fixture for `case`.
        fn of(case: Case) -> Self;
    }

    impl Fixture for Server {
        fn of(case: Case) -> Self {
            Server::of(case)
        }
    }

    impl Fixture for CreateOrder {
        fn of(case: Case) -> Self {
            CreateOrder::of(case)
        }
    }

    /// Runs `future` to completion on the current thread. The fixtures' async validators are ready
    /// at once, so a future that stays pending is a bug in the walk, not something to wait for.
    pub fn block_on<F: Future>(future: F) -> F::Output {
        let mut cx = Context::from_waker(Waker::noop());
        let mut future = pin!(future);

        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
                return output;
            }
        }
    }

    /// Drives `stream` to its end on the current thread, as [`block_on`] does; returns how many
    /// violations it handed out.
    pub fn drain<S: Stream>(stream: S) -> usize {
        let mut cx = Context::from_waker(Waker::noop());
        let mut stream = pin!(stream);
        let mut found = 0;

        loop {
            match stream.as_mut().poll_next(&mut cx) {
                Poll::Ready(Some(_)) => found += 1,
                Poll::Ready(None) => return found,
                Poll::Pending => {}
            }
        }
    }
}

/// `validate_in`, fail-fast, on each fixture and case.
#[divan::bench(
    types = [fixtures::flat::Server, fixtures::nested::CreateOrder],
    args = fixtures::case::Case::SYNC,
)]
fn validate<W: validate_support::Fixture>(bencher: divan::Bencher, case: fixtures::case::Case) {
    let input = W::of(case);

    bencher.bench(|| std::hint::black_box(&input).validate_in(&fixtures::context::Cx));
}

/// `validate_all_in`, collecting every error, on each fixture and case.
#[divan::bench(
    types = [fixtures::flat::Server, fixtures::nested::CreateOrder],
    args = fixtures::case::Case::SYNC,
)]
fn validate_all<W: validate_support::Fixture>(bencher: divan::Bencher, case: fixtures::case::Case) {
    let input = W::of(case);

    bencher.bench(|| std::hint::black_box(&input).validate_all_in(&fixtures::context::Cx));
}

/// `validate_async_in`, fail-fast, on each fixture and case.
#[divan::bench(
    types = [fixtures::flat::Server, fixtures::nested::CreateOrder],
    args = fixtures::case::Case::ALL,
)]
fn validate_async<W: validate_support::Fixture>(
    bencher: divan::Bencher,
    case: fixtures::case::Case,
) {
    let input = W::of(case);

    bencher.bench(|| {
        validate_support::block_on(
            std::hint::black_box(&input).validate_async_in(&fixtures::context::Cx),
        )
    });
}

/// `validate_all_async_in`, collecting every error, on each fixture and case.
#[divan::bench(
    types = [fixtures::flat::Server, fixtures::nested::CreateOrder],
    args = fixtures::case::Case::ALL,
)]
fn validate_all_async<W: validate_support::Fixture>(
    bencher: divan::Bencher,
    case: fixtures::case::Case,
) {
    let input = W::of(case);

    bencher.bench(|| {
        validate_support::block_on(
            std::hint::black_box(&input).validate_all_async_in(&fixtures::context::Cx),
        )
    });
}

/// `violations_async_in`, streaming every error, on each fixture and case.
#[divan::bench(
    types = [fixtures::flat::Server, fixtures::nested::CreateOrder],
    args = fixtures::case::Case::ALL,
)]
fn violations_async<W: validate_support::Fixture>(
    bencher: divan::Bencher,
    case: fixtures::case::Case,
) {
    let input = W::of(case);

    bencher.bench(|| {
        validate_support::drain(
            std::hint::black_box(&input)
                .violations_async_in(&fixtures::context::Cx, &vetter::Limit::default()),
        )
    });
}
