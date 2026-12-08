//! The validation walks on valid, one-failure and many-failure inputs, flat and nested, sync and
//! async. `just bench` runs it.

mod fixtures;

use std::hint::black_box;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use divan::Bencher;
use vetter::{Validate, ValidateAsync};

use self::fixtures::case::Case;
use self::fixtures::context::Cx;
use self::fixtures::flat::Server;
use self::fixtures::nested::CreateOrder;

/// A fixture that builds each [`Case`].
trait Fixture: Validate<Cx> + ValidateAsync<Cx> + Sync {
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

/// Runs `future` to completion on the current thread. The fixtures' async validators are ready at
/// once, so a future that stays pending is a bug in the walk, not something to wait for.
fn block_on<F: Future>(future: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    let mut future = pin!(future);

    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
}

#[divan::bench(types = [Server, CreateOrder], args = Case::SYNC)]
fn validate<W: Fixture>(bencher: Bencher, case: Case) {
    let input = W::of(case);

    bencher.bench(|| black_box(&input).validate_in(&Cx));
}

#[divan::bench(types = [Server, CreateOrder], args = Case::SYNC)]
fn validate_all<W: Fixture>(bencher: Bencher, case: Case) {
    let input = W::of(case);

    bencher.bench(|| black_box(&input).validate_all_in(&Cx));
}

#[divan::bench(types = [Server, CreateOrder], args = Case::ALL)]
fn validate_async<W: Fixture>(bencher: Bencher, case: Case) {
    let input = W::of(case);

    bencher.bench(|| block_on(black_box(&input).validate_async_in(&Cx)));
}

#[divan::bench(types = [Server, CreateOrder], args = Case::ALL)]
fn validate_all_async<W: Fixture>(bencher: Bencher, case: Case) {
    let input = W::of(case);

    bencher.bench(|| block_on(black_box(&input).validate_all_async_in(&Cx)));
}

fn main() {
    divan::main();
}
