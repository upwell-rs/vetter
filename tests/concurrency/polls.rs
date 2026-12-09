//! Validator polls on a collecting walk's first pass: a check waiting on a gate is polled again
//! only after its wakeup, wherever the sync rules of its struct are declared.

use std::convert::Infallible;
use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use vetter::{
    AsyncValidator, Limit, NoCode, Outcome, Permits, Resolve, ResolveError, Unbounded, Validate,
    ValidateAsync, ValidationErrors,
};

use super::executor::block_on;

/// Holds every lookup until it opens, counting the polls of the leaves' lookups and the others'.
#[derive(Default)]
struct Gate {
    open: AtomicBool,
    waiting: Mutex<Vec<Waker>>,
    leaf_polls: AtomicUsize,
    other_polls: AtomicUsize,
}

impl Gate {
    fn open(&self) {
        self.open.store(true, Ordering::SeqCst);

        let waiting = std::mem::take(&mut *self.waiting.lock().expect("no test panics holding it"));

        for waker in waiting {
            waker.wake();
        }
    }

    fn polls(&self) -> (usize, usize) {
        (
            self.leaf_polls.load(Ordering::SeqCst),
            self.other_polls.load(Ordering::SeqCst),
        )
    }
}

/// One lookup of `key`, pending until the gate opens.
struct Waiting<'a> {
    gate: &'a Gate,
    leaf: bool,
}

impl Future for Waiting<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let polls = match self.leaf {
            true => &self.gate.leaf_polls,
            false => &self.gate.other_polls,
        };

        polls.fetch_add(1, Ordering::SeqCst);

        if self.gate.open.load(Ordering::SeqCst) {
            return Poll::Ready(());
        }

        self.gate
            .waiting
            .lock()
            .expect("no test panics holding it")
            .push(cx.waker().clone());

        Poll::Pending
    }
}

/// A lookup that passes once the gate opens.
struct Gated(Arc<Gate>);

impl AsyncValidator<String> for Gated {
    type Error = Infallible;
    type Code = NoCode;

    async fn validate(&self, key: &String) -> Result<(), Outcome<Infallible>> {
        Waiting {
            gate: &self.0,
            leaf: key.starts_with("leaf"),
        }
        .await;

        Ok(())
    }
}

/// The context handing out [`Gated`] lookups.
struct Gates(Arc<Gate>);

impl Resolve<Gated> for Gates {
    fn resolve(&self) -> Result<Gated, ResolveError> {
        Ok(Gated(Arc::clone(&self.0)))
    }
}

/// A looked-up key with its sync field declared after it.
#[derive(Validate)]
struct SyncAfter {
    #[validate(async_using = Gated)]
    key: String,
    #[validate(range(min = 1))]
    count: u32,
}

/// A looked-up key with its sync field declared before it.
#[derive(Validate)]
struct SyncBefore {
    #[validate(range(min = 1))]
    count: u32,
    #[validate(async_using = Gated)]
    key: String,
}

/// Two looked-up keys, then leaves whose sync field fails.
#[derive(Validate)]
struct Form<L: Validate<Gates>> {
    #[validate(async_using = Gated)]
    a: String,
    #[validate(async_using = Gated)]
    b: String,
    #[validate(nested)]
    leaves: Vec<L>,
}

const LEAVES: usize = 100;

fn form<L: Validate<Gates>>(leaf: impl Fn(String) -> L) -> Form<L> {
    Form {
        a: "a".to_owned(),
        b: "b".to_owned(),
        leaves: (0..LEAVES)
            .map(|index| leaf(format!("leaf{index}")))
            .collect(),
    }
}

/// Collects `form` with the gate shut for the first poll and open after it: the polls of the
/// leaves' lookups and of `a` and `b`, and the violations found.
fn first_pass<L, P>(form: &Form<L>, permits: &P) -> ((usize, usize), usize)
where
    L: Validate<Gates>,
    Form<L>: ValidateAsync<Gates>,
    P: Permits,
{
    let gate = Arc::new(Gate::default());
    let gates = Gates(Arc::clone(&gate));
    let mut collecting = pin!(form.validate_all_async_limited_in(&gates, permits));
    let waiting = collecting
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()));

    assert!(waiting.is_pending());
    gate.open();

    let found =
        block_on(collecting).map_or_else(|errors: ValidationErrors<_>| errors.len(), |()| 0);

    (gate.polls(), found)
}

/// Unbounded, every leaf lookup is polled twice: before the gate opens and after. Under the
/// default limit only the 62 that get a permit on the first pass are (`a` and `b` take two), and
/// the rest once, after. `a` and `b` are polled once more each when the leaves' walk first
/// waits, since a merge does not know whether its other side was woken: once per struct, not per
/// element.
#[test]
fn a_leaf_check_is_polled_again_only_after_its_wakeup_wherever_its_sync_field_is() {
    let after = form(|key| SyncAfter { key, count: 0 });
    let before = form(|key| SyncBefore { count: 0, key });

    let unbounded = (
        first_pass(&after, &Unbounded),
        first_pass(&before, &Unbounded),
    );
    let limited = (
        first_pass(&after, &Limit::default()),
        first_pass(&before, &Limit::default()),
    );

    assert_eq!(unbounded.0, unbounded.1);
    assert_eq!(limited.0, limited.1);
    assert_eq!(unbounded.0, ((2 * LEAVES, 6), LEAVES));
    assert_eq!(limited.0, ((LEAVES + 62, 6), LEAVES));
}
