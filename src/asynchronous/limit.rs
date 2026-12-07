//! How many async validator calls may run at once.

use std::collections::VecDeque;
use std::fmt;
use std::future;
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

#[cfg(test)]
mod tests;

/// How many async validator calls one validation call allows in flight by default.
///
/// [`validate_async_in`](crate::ValidateAsync::validate_async_in) and
/// [`validate_all_async_in`](crate::ValidateAsync::validate_all_async_in) build a fresh
/// [`Limit`] of this size for each call, so a large collection cannot open one connection per
/// element. The bound is per validation call because vetter has no runtime and knows nothing
/// of the requests around it: a global count would make unrelated requests wait on each other.
/// To bound calls across requests, pass a permit source shared between them to
/// [`validate_async_limited_in`](crate::ValidateAsync::validate_async_limited_in), or let the
/// validator take connections from its own pool.
pub const DEFAULT_ASYNC_LIMIT: NonZeroUsize = NonZeroUsize::new(64).expect("64 is not zero");

/// A source of permits: each async validator call holds one while it runs.
///
/// [`Limit`] counts slots; [`Unbounded`] hands out permits without waiting. Implement it for a
/// newtype over a runtime's semaphore to share one bound across concurrent validations:
///
/// ```
/// # use std::future::Future;
/// # trait Semaphore: Sync { fn acquire(&self) -> impl Future<Output = impl Send> + Send; }
/// use vetter::Permits;
///
/// struct Shared<S>(S);
///
/// impl<S: Semaphore> Permits for Shared<S> {
///     fn permit(&self) -> impl Future<Output = impl Send> + Send {
///         self.0.acquire()
///     }
/// }
/// ```
pub trait Permits: Sync {
    /// Waits for a permit. Dropping the permit returns it.
    fn permit(&self) -> impl Future<Output = impl Send> + Send;
}

/// A semaphore with a fixed number of slots, needing no runtime.
///
/// Waiters are served in arrival order. A waiter dropped before it gets a slot takes none, and
/// passes on a wakeup it was given. Building one does not allocate; the queue allocates only
/// once a call has to wait.
pub struct Limit {
    state: Mutex<State>,
}

/// Permits without a bound: every call runs at once.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unbounded;

/// The free slots and the calls waiting for one.
struct State {
    available: usize,
    waiting: VecDeque<Waiter>,
    next: u64,
}

/// A queued call: its ticket, rising in arrival order, and how to wake it.
///
/// The waker is taken when the call is handed a free slot, so a hand-off never clones one under
/// the lock and wakes the call once.
struct Waiter {
    ticket: u64,
    waker: Option<Waker>,
}

/// What one locked look at the queue decided for a polled [`Acquire`].
///
/// Every waker it carries is woken or dropped once the lock is released.
enum Step {
    /// The call took a slot.
    Ready {
        /// The next waiter's waker, when a slot is still free for it.
        next: Option<Waker>,
        /// The call's own stored waker, no longer needed.
        released: Option<Waker>,
    },
    /// The call waits; the waker is the one its fresh waker replaced.
    Pending(Option<Waker>),
    /// The call waits and must store its waker, which has to be cloned outside the lock.
    NeedsWaker,
}

/// The future of [`Limit::permit`]; holds its ticket while queued.
struct Acquire<'a> {
    limit: &'a Limit,
    ticket: Option<u64>,
}

/// A slot of a [`Limit`], returned on drop.
struct Slot<'a> {
    limit: &'a Limit,
}

impl Limit {
    /// A limit of `slots` calls at once.
    pub const fn new(slots: NonZeroUsize) -> Self {
        Self {
            state: Mutex::new(State {
                available: slots.get(),
                waiting: VecDeque::new(),
                next: 0,
            }),
        }
    }

    /// The state, recovered from a poisoned lock.
    ///
    /// A deliberate deviation from never reaching inside a poisoned mutex. The `Drop` impls of
    /// [`Acquire`] and [`Slot`] take this lock while a panic elsewhere unwinds, where panicking
    /// again would abort the process. No code from outside this module runs under the lock:
    /// wakers are cloned before it is taken, and handed-off, replaced or removed wakers are woken
    /// or dropped only after it is released. What can still panic inside a critical section is
    /// this module's own check that a queued ticket is still queued, which runs before the
    /// section changes anything, and the queue's allocation, after which a skipped ticket number
    /// is harmless.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for Limit {
    /// A limit of [`DEFAULT_ASYNC_LIMIT`].
    fn default() -> Self {
        Self::new(DEFAULT_ASYNC_LIMIT)
    }
}

impl fmt::Debug for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (available, waiting) = {
            let state = self.lock();

            (state.available, state.waiting.len())
        };

        f.debug_struct("Limit")
            .field("available", &available)
            .field("waiting", &waiting)
            .finish()
    }
}

impl Permits for Limit {
    fn permit(&self) -> impl Future<Output = impl Send> + Send {
        Acquire {
            limit: self,
            ticket: None,
        }
    }
}

impl Permits for Unbounded {
    fn permit(&self) -> impl Future<Output = impl Send> + Send {
        future::ready(())
    }
}

impl State {
    /// The position of `ticket` in the queue, which is sorted by ticket.
    fn position(&self, ticket: u64) -> Option<usize> {
        self.waiting
            .binary_search_by_key(&ticket, |waiter| waiter.ticket)
            .ok()
    }

    /// Takes the waker of the first waiter, when a slot is free for it and it was not woken yet.
    fn next_waker(&mut self) -> Option<Waker> {
        match self.available {
            0 => None,
            _ => self
                .waiting
                .front_mut()
                .and_then(|waiter| waiter.waker.take()),
        }
    }
}

impl Acquire<'_> {
    /// Takes a slot, queues the call or refreshes its waker, using `fresh` when it holds one.
    fn step(&mut self, state: &mut State, waker: &Waker, fresh: &mut Option<Waker>) -> Step {
        let Some(ticket) = self.ticket else {
            if state.available > 0 && state.waiting.is_empty() {
                state.available -= 1;

                return Step::Ready {
                    next: None,
                    released: None,
                };
            }

            let Some(waker) = fresh.take() else {
                return Step::NeedsWaker;
            };
            let ticket = state.next;

            state.next += 1;
            state.waiting.push_back(Waiter {
                ticket,
                waker: Some(waker),
            });
            self.ticket = Some(ticket);

            return Step::Pending(None);
        };

        let position = state
            .position(ticket)
            .expect("a queued ticket stays queued until it takes a slot or is dropped");

        if position == 0 && state.available > 0 {
            let released = state.waiting.pop_front().and_then(|waiter| waiter.waker);

            state.available -= 1;
            self.ticket = None;

            return Step::Ready {
                next: state.next_waker(),
                released,
            };
        }

        let stored = &mut state.waiting[position].waker;

        if stored
            .as_ref()
            .is_some_and(|stored| stored.will_wake(waker))
        {
            return Step::Pending(None);
        }

        match fresh.take() {
            Some(fresh) => Step::Pending(stored.replace(fresh)),
            None => Step::NeedsWaker,
        }
    }
}

impl<'a> Future for Acquire<'a> {
    type Output = Slot<'a>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Slot<'a>> {
        let limit = self.limit;
        let mut fresh = None;

        loop {
            let mut state = limit.lock();
            let step = self.step(&mut state, cx.waker(), &mut fresh);

            drop(state);

            match step {
                Step::Ready { next, released } => {
                    let slot = Slot { limit };

                    wake(next);
                    drop(released);

                    return Poll::Ready(slot);
                }
                Step::Pending(replaced) => {
                    drop(replaced);

                    return Poll::Pending;
                }
                Step::NeedsWaker => fresh = Some(cx.waker().clone()),
            }
        }
    }
}

impl Drop for Acquire<'_> {
    fn drop(&mut self) {
        let Some(ticket) = self.ticket else {
            return;
        };
        let mut state = self.limit.lock();
        let position = state.position(ticket);
        let removed = position.and_then(|position| state.waiting.remove(position));
        let next = match position {
            Some(0) => state.next_waker(),
            _ => None,
        };

        drop(state);
        wake(next);
        drop(removed);
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut state = self.limit.lock();

        state.available += 1;

        let next = state.next_waker();

        drop(state);
        wake(next);
    }
}

/// Wakes the waiter handed a slot, once the lock is released.
fn wake(waker: Option<Waker>) {
    if let Some(waker) = waker {
        waker.wake();
    }
}
