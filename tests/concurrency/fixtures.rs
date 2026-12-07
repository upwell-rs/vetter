//! The lab: lookups that count calls in flight, a join of two validations and a 10 x 10 tree.

use std::convert::Infallible;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use vetter::{
    AsyncValidator, ErrorKind, ErrorSet, NoCode, Outcome, Resolve, ResolveError, Validate,
    ValidationError,
};

/// Runs both futures at once; returns both outputs.
pub async fn both<A: Future, B: Future>(left: A, right: B) -> (A::Output, B::Output) {
    let (mut left, mut right) = (pin!(left), pin!(right));
    let (mut left_output, mut right_output) = (None, None);

    poll_fn(|cx| {
        if left_output.is_none()
            && let Poll::Ready(output) = left.as_mut().poll(cx)
        {
            left_output = Some(output);
        }

        if right_output.is_none()
            && let Poll::Ready(output) = right.as_mut().poll(cx)
        {
            right_output = Some(output);
        }

        match (left_output.take(), right_output.take()) {
            (Some(left), Some(right)) => Poll::Ready((left, right)),
            outputs => {
                (left_output, right_output) = outputs;

                Poll::Pending
            }
        }
    })
    .await
}

/// What the lookups did: calls started and finished, calls in flight now and at most.
#[derive(Default)]
pub struct Probe {
    started: AtomicUsize,
    finished: AtomicUsize,
    in_flight: AtomicUsize,
    peak: AtomicUsize,
}

impl Probe {
    pub fn started(&self) -> usize {
        self.started.load(Ordering::SeqCst)
    }

    pub fn finished(&self) -> usize {
        self.finished.load(Ordering::SeqCst)
    }

    pub fn in_flight(&self) -> usize {
        self.in_flight.load(Ordering::SeqCst)
    }

    pub fn peak(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }
}

/// Marks one lookup in flight until dropped, finished or cancelled.
struct InFlight<'a>(&'a Probe);

impl<'a> InFlight<'a> {
    fn start(probe: &'a Probe) -> Self {
        let now = probe.in_flight.fetch_add(1, Ordering::SeqCst) + 1;

        probe.started.fetch_add(1, Ordering::SeqCst);
        probe.peak.fetch_max(now, Ordering::SeqCst);

        Self(probe)
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.0.in_flight.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Stays pending for `polls` polls.
struct Pending(usize);

impl Future for Pending {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 == 0 {
            return Poll::Ready(());
        }

        self.0 -= 1;
        cx.waker().wake_by_ref();

        Poll::Pending
    }
}

/// The lab's catalogue lookup: unknown keys are invalid; each takes `latency(key)` polls.
pub struct Lookup {
    probe: Arc<Probe>,
    unknown: &'static [&'static str],
    latency: fn(&str) -> usize,
}

impl AsyncValidator<String> for Lookup {
    type Error = Infallible;
    type Code = NoCode;

    async fn validate(&self, key: &String) -> Result<(), Outcome<Infallible>> {
        let _in_flight = InFlight::start(&self.probe);

        Pending((self.latency)(key)).await;
        self.probe.finished.fetch_add(1, Ordering::SeqCst);

        if self.unknown.contains(&key.as_str()) {
            return Err(Outcome::Invalid(ErrorKind::Other));
        }

        Ok(())
    }
}

/// The validation context: hands out [`Lookup`]. It implements nothing about concurrency.
pub struct Lab {
    pub unknown: &'static [&'static str],
    pub latency: fn(&str) -> usize,
    pub probe: Arc<Probe>,
}

impl Lab {
    pub fn new(latency: fn(&str) -> usize) -> Self {
        Self {
            unknown: &[],
            latency,
            probe: Arc::default(),
        }
    }
}

impl Resolve<Lookup> for Lab {
    fn resolve(&self) -> Result<Lookup, ResolveError> {
        Ok(Lookup {
            probe: Arc::clone(&self.probe),
            unknown: self.unknown,
            latency: self.latency,
        })
    }
}

/// A leaf whose key is looked up once its own rules pass.
#[derive(Validate)]
pub struct Leaf {
    #[validate(length(min = 1, max = 8), async_using = Lookup)]
    pub key: String,
    #[validate(range(min = 1))]
    pub qty: u32,
}

/// At most ten leaves.
#[derive(Validate)]
pub struct Branch {
    #[validate(length(max = 10))]
    #[validate(nested)]
    pub leaves: Vec<Leaf>,
}

/// Nested collections first, then a field of its own: sync order interleaves them per field.
#[derive(Validate)]
pub struct Tree {
    #[validate(length(max = 10))]
    #[validate(nested)]
    pub branches: Vec<Branch>,
    #[validate(length(min = 1), async_using = Lookup)]
    pub name: String,
}

/// A 10 x 10 tree of valid leaves keyed `kBL`, named `tree`: 101 lookups in all.
pub fn tree() -> Tree {
    Tree {
        branches: (0..10).map(|index| branch(index, 10)).collect(),
        name: "tree".to_owned(),
    }
}

/// Branch `index` with `size` valid leaves keyed `k<index><leaf>`.
pub fn branch(index: usize, size: usize) -> Branch {
    Branch {
        leaves: (0..size)
            .map(|leaf| Leaf {
                key: format!("k{index}{leaf}"),
                qty: 1,
            })
            .collect(),
    }
}

pub fn leaf(tree: &mut Tree, branch: usize, leaf: usize) -> &mut Leaf {
    &mut tree.branches[branch].leaves[leaf]
}

/// Five polls per lookup.
pub fn steady(_key: &str) -> usize {
    5
}

/// Later leaves answer first, so finishing order is the reverse of position order.
pub fn reversed(key: &str) -> usize {
    key.strip_prefix('k')
        .and_then(|digits| digits.parse::<usize>().ok())
        .map_or(0, |position| 100 - position)
}

/// `k77` answers after one poll, `k33` after eight, everything else after five.
pub fn k77_first(key: &str) -> usize {
    match key {
        "k77" => 1,
        "k33" => 8,
        _ => 5,
    }
}

pub fn path(error: &ValidationError<impl ErrorSet>) -> String {
    error.path().to_string()
}
