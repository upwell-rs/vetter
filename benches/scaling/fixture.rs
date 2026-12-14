//! The fixture of the scaling benches: a derived parent holding a `Vec` of items of any length,
//! each with sync rules and one async validator that simulates I/O.
//!
//! Public API only.

#![allow(dead_code, reason = "each bench uses part of the fixture")]

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use vetter::{AsyncValidator, ErrorKind, Outcome, Resolve, ResolveError, Validate};

/// The SKU the async validator rejects.
pub const GONE_SKU: &str = "gone";

/// How many async validator calls have been polled once, since the last [`reset_started`].
static STARTED: AtomicUsize = AtomicUsize::new(0);

/// Zeroes the started counter.
pub fn reset_started() {
    STARTED.store(0, Ordering::Relaxed);
}

/// How many async validator calls started since the last [`reset_started`].
pub fn started() -> usize {
    STARTED.load(Ordering::Relaxed)
}

/// The context that resolves [`Lookup`].
pub struct Cx;

/// A lookup that could not run; never produced.
#[derive(Debug)]
pub struct Down;

impl Display for Down {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("lookup down")
    }
}

impl Error for Down {}

/// Returns `Pending` once, waking itself, then `Ready`: the cheapest stand-in for I/O. Counts the
/// call as started on its first poll.
struct Io {
    polled: bool,
}

impl Future for Io {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.polled {
            return Poll::Ready(());
        }

        self.polled = true;
        STARTED.fetch_add(1, Ordering::Relaxed);
        cx.waker().wake_by_ref();

        Poll::Pending
    }
}

/// Checks that a SKU is listed after one simulated round trip.
pub struct Lookup;

impl AsyncValidator<String> for Lookup {
    type Error = Down;
    type Code = vetter::NoCode;

    async fn validate(&self, sku: &String) -> Result<(), Outcome<Down>> {
        Io { polled: false }.await;

        match sku == GONE_SKU {
            true => Err(Outcome::Invalid(ErrorKind::OneOf)),
            false => Ok(()),
        }
    }
}

impl Resolve<Lookup> for Cx {
    fn resolve(&self) -> Result<Lookup, ResolveError> {
        Ok(Lookup)
    }
}

/// One element of a batch.
#[derive(Validate)]
pub struct Item {
    #[validate(length(min = 3), async_using = Lookup)]
    pub sku: String,
    #[validate(range(min = 1, max = 100))]
    pub quantity: u32,
}

/// The parent: a `Vec` of items of any length.
#[derive(Validate)]
pub struct Batch {
    #[validate(nested)]
    #[validate(length(min = 1))]
    pub items: Vec<Item>,
}

/// The sizes the benches run: 1, 10, 100, 1 000 and 10 000 elements.
pub const SIZES: [usize; 5] = [1, 10, 100, 1_000, 10_000];

/// The name of a size.
pub fn size_name(size: usize) -> &'static str {
    match size {
        1 => "xsmall",
        10 => "small",
        100 => "medium",
        1_000 => "large",
        _ => "extreme",
    }
}

/// Which input a bench validates.
#[derive(Clone, Copy, Debug)]
pub enum Input {
    /// Every rule passes.
    Valid,
    /// One element in the middle fails its async validator.
    FailFast,
    /// A tenth of the elements fail their async validator, and three fail a sync rule.
    ///
    /// The async failures sit mid-stride, one per ten elements: 5, 15, 25, ... (index 0 for a
    /// single element). The sync failures sit at a quarter, half and three quarters (+1), never on
    /// an async failure, from ten elements up.
    CollectAll,
}

impl Input {
    pub const ALL: [Self; 3] = [Self::Valid, Self::FailFast, Self::CollectAll];

    pub fn name(self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::FailFast => "fail-fast",
            Self::CollectAll => "collect-all",
        }
    }
}

/// An item with `sku` and `quantity`.
fn item(sku: &str, quantity: u32) -> Item {
    Item {
        sku: sku.to_owned(),
        quantity,
    }
}

impl Batch {
    /// A batch of `size` items for `input`.
    pub fn of(size: usize, input: Input) -> Self {
        let mut items: Vec<Item> = (0..size).map(|_| item("abc", 2)).collect();

        match input {
            Input::Valid => {}
            Input::FailFast => items[size / 2].sku = GONE_SKU.to_owned(),
            Input::CollectAll => {
                let count = (size / 10).max(1);
                let stride = size / count;

                for step in 0..count {
                    items[step * stride + stride / 2].sku = GONE_SKU.to_owned();
                }

                if size >= 10 {
                    for at in [size / 4 + 1, size / 2 + 1, size * 3 / 4 + 1] {
                        items[at].quantity = 0;
                    }
                }
            }
        }

        Self { items }
    }
}
