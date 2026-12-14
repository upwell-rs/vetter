//! The futures or streams of a collection join, each polled with a waker of its own, so a wakeup
//! re-polls only the unit it belongs to.
//!
//! Each unit is boxed, so it can be polled through `Pin<Box<_>>` without a pinning projection,
//! and each waker is one small `Arc`: two allocations per element, on the async path only.

use std::mem;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};

/// The units of a collection join, futures or streams, and their wakers; at least one.
pub(crate) struct Slots<F> {
    slots: Vec<Slot<F>>,
    woken: Arc<Mutex<Woken>>,
    task: Option<Arc<Waker>>,
    batch: Vec<usize>,
    running: usize,
}

/// One unit, `None` once it has finished, with the waker it is polled with.
struct Slot<F> {
    unit: Option<Pin<Box<F>>>,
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

impl<F> Slots<F> {
    /// The slots of `units`, all of them due for a first poll; `None` without units, which
    /// allocates nothing.
    pub(crate) fn new(units: impl IntoIterator<Item = F>) -> Option<Self> {
        let units: Vec<_> = units.into_iter().map(Box::pin).collect();

        if units.is_empty() {
            return None;
        }

        let count = units.len();
        let woken = Arc::new(Mutex::new(Woken {
            slots: (0..count).collect(),
            task: None,
        }));
        let slots = units
            .into_iter()
            .enumerate()
            .map(|(index, unit)| {
                let signal = Arc::new(Signal {
                    index,
                    queued: AtomicBool::new(true),
                    woken: Arc::clone(&woken),
                });

                Slot {
                    unit: Some(unit),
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

    /// Hands each slot woken since the last call to `poll`, once, with its unit and the slot's
    /// own context, in the order they were woken, stopping early when `poll` breaks.
    ///
    /// Every slot starts out woken, in index order. `poll` answers `Ready` once the unit has
    /// finished, which drops it, and `Pending` while it waits for a wakeup. A slot woken while
    /// this runs is polled on the next call; its wakeup wakes the task. The slots after a break
    /// are not polled again, so the caller drops them all then.
    pub(crate) fn poll_woken<B>(
        &mut self,
        cx: &mut Context<'_>,
        mut poll: impl FnMut(Pin<&mut F>, &mut Context<'_>) -> ControlFlow<B, Poll<()>>,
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

            let Some(unit) = &mut slot.unit else {
                continue;
            };
            let Poll::Ready(()) = poll(unit.as_mut(), &mut Context::from_waker(&slot.waker))?
            else {
                continue;
            };

            slot.unit = None;
            self.running -= 1;
        }

        ControlFlow::Continue(())
    }

    /// Whether every unit has finished.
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
