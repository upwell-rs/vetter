//! The futures of a collection join, each polled with a waker of its own, so a wakeup re-polls
//! only the future it belongs to.
//!
//! Each future is boxed, so it can be polled through `Pin<Box<_>>` without a pinning projection,
//! and each waker is one small `Arc`: two allocations per element, on the async path only.

use std::mem;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};

/// The futures of a collection join and their wakers; at least one.
pub(crate) struct Slots<F> {
    slots: Vec<Slot<F>>,
    woken: Arc<Mutex<Woken>>,
    task: Option<Arc<Waker>>,
    batch: Vec<usize>,
    running: usize,
}

/// One future, `None` once it has finished, with the waker it is polled with.
struct Slot<F> {
    future: Option<Pin<Box<F>>>,
    signal: Arc<Signal>,
    waker: Waker,
}

/// What the wakers share with their join: the slots woken since it last polled, and the waker
/// of the task polling it.
///
/// No code that can panic runs under its lock: pushes stay within the capacity reserved up
/// front, the task's waker is cloned and dropped outside it, and wakeups happen once it is
/// released.
struct Woken {
    slots: Vec<usize>,
    task: Option<Arc<Waker>>,
}

/// The waker of one slot: queues the slot once per wakeup, then wakes the join's task.
struct Signal {
    index: usize,
    queued: AtomicBool,
    woken: Arc<Mutex<Woken>>,
}

impl<F: Future> Slots<F> {
    /// The slots of `futures`, all of them due for a first poll; `None` without futures, which
    /// allocates nothing.
    pub(crate) fn new(futures: impl IntoIterator<Item = F>) -> Option<Self> {
        let futures: Vec<_> = futures.into_iter().map(Box::pin).collect();

        if futures.is_empty() {
            return None;
        }

        let count = futures.len();
        let woken = Arc::new(Mutex::new(Woken {
            slots: (0..count).collect(),
            task: None,
        }));
        let slots = futures
            .into_iter()
            .enumerate()
            .map(|(index, future)| {
                let signal = Arc::new(Signal {
                    index,
                    queued: AtomicBool::new(true),
                    woken: Arc::clone(&woken),
                });

                Slot {
                    future: Some(future),
                    waker: Waker::from(Arc::clone(&signal)),
                    signal,
                }
            })
            .collect();

        Some(Self {
            slots,
            woken,
            task: None,
            batch: Vec::with_capacity(count),
            running: count,
        })
    }

    /// Polls each slot woken since the last call, once, and hands each output to `ready` with
    /// its slot's index, stopping early when `ready` breaks.
    ///
    /// A slot woken while this runs is polled on the next call; its wakeup wakes the task. The
    /// slots after a break are not polled again, so the caller drops them all then.
    pub(crate) fn poll_woken<B>(
        &mut self,
        cx: &mut Context<'_>,
        mut ready: impl FnMut(usize, F::Output) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let fresh = match &self.task {
            Some(task) if task.will_wake(cx.waker()) => None,
            _ => Some(Arc::new(cx.waker().clone())),
        };
        let stale = {
            let mut woken = lock(&self.woken);

            mem::swap(&mut woken.slots, &mut self.batch);

            fresh
                .as_ref()
                .and_then(|task| woken.task.replace(Arc::clone(task)))
        };

        drop(stale);

        if fresh.is_some() {
            self.task = fresh;
        }

        for index in self.batch.drain(..) {
            let slot = &mut self.slots[index];

            slot.signal.queued.store(false, Ordering::Release);

            let Some(future) = &mut slot.future else {
                continue;
            };
            let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(&slot.waker))
            else {
                continue;
            };

            slot.future = None;
            self.running -= 1;
            ready(index, output)?;
        }

        ControlFlow::Continue(())
    }

    /// Whether every future has finished.
    pub(crate) fn is_done(&self) -> bool {
        self.running == 0
    }
}

impl Wake for Signal {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        if self.queued.swap(true, Ordering::AcqRel) {
            return;
        }

        let task = {
            let mut woken = lock(&self.woken);

            woken.slots.push(self.index);
            woken.task.clone()
        };

        if let Some(task) = task {
            task.wake_by_ref();
        }
    }
}

/// The shared state of a join's wakers.
fn lock(woken: &Mutex<Woken>) -> MutexGuard<'_, Woken> {
    woken
        .lock()
        .expect("no code that can panic runs under a join's lock")
}
