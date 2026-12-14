//! Which checks a join re-polls on a wakeup, and wakeups from other threads, repeated, late or
//! after the join is gone.

use std::thread;

use super::*;

/// A gated check that wakes itself twice on its first poll before it returns pending.
struct WakesTwice(Gated);

impl Future for WakesTwice {
    type Output = Result<(), Error>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let gate = &self.0.0;

        if gate.polls() == 0 {
            gate.polls.fetch_add(1, Ordering::SeqCst);
            cx.waker().wake_by_ref();
            cx.waker().wake_by_ref();

            return Poll::Pending;
        }

        Pin::new(&mut self.0).poll(cx)
    }
}

/// Polls `join` once by hand with `task`.
fn poll_once<J: Future + Unpin>(join: &mut J, task: &Waker) -> Poll<J::Output> {
    Pin::new(join).poll(&mut Context::from_waker(task))
}

/// `count` gates, each shared with the check that waits on it.
fn gates(count: usize) -> (Vec<Arc<Gate>>, Vec<Gated>) {
    let gates: Vec<Arc<Gate>> = (0..count).map(|_| Arc::default()).collect();
    let checks = gates.iter().map(|gate| Gated(Arc::clone(gate))).collect();

    (gates, checks)
}

/// Drives the join `build` makes over four gated checks, opening the third alone first: how
/// often each check was polled once it is done, and the wakeups of the tasks polling it.
fn polls_with_one_gate_opened<J>(build: impl FnOnce(Vec<Gated>) -> J) -> (Vec<usize>, [usize; 2])
where
    J: Future + Unpin,
{
    let (gates, checks) = gates(4);
    let (first, second) = (Arc::new(Task::default()), Arc::new(Task::default()));
    let (first_waker, second_waker) = (
        Waker::from(Arc::clone(&first)),
        Waker::from(Arc::clone(&second)),
    );
    let mut join = build(checks);

    assert!(poll_once(&mut join, &first_waker).is_pending());

    gates[2].open();

    assert!(poll_once(&mut join, &second_waker).is_pending());
    assert!(poll_once(&mut join, &second_waker).is_pending());

    for gate in [0, 1, 3] {
        gates[gate].open();
    }

    assert!(poll_once(&mut join, &second_waker).is_ready());

    let polls = gates.iter().map(|gate| gate.polls()).collect();

    (polls, [first.wakeups(), second.wakeups()])
}

/// Runs the join `build` makes over 64 gated checks on this thread while four threads open the
/// gates, interleaved: its output and the most polls any check took.
///
/// The executor panics when the join stays pending with no wakeup, so a lost wakeup fails.
fn opened_from_other_threads<J: Future>(build: impl FnOnce(Vec<Gated>) -> J) -> (J::Output, usize) {
    const CHECKS: usize = 64;
    const THREADS: usize = 4;

    let (gates, checks) = gates(CHECKS);
    let join = build(checks);

    let output = thread::scope(|scope| {
        for offset in 0..THREADS {
            let gates = &gates;

            scope.spawn(move || {
                for gate in gates.iter().skip(offset).step_by(THREADS) {
                    gate.open();
                    thread::yield_now();
                }
            });
        }

        count_polls(join).0
    });

    let most = gates.iter().map(|gate| gate.polls()).max();

    (output, most.expect("the join has checks"))
}

/// Drives the join `build` makes over two gated checks, the first finishing on its first poll
/// and woken through the waker it kept before the join polls again: the polls of each check, and
/// whether the join finished.
fn polls_with_a_finished_check_woken<J>(build: impl FnOnce(Vec<Gated>) -> J) -> ([usize; 2], bool)
where
    J: Future + Unpin,
{
    let (gates, checks) = gates(2);
    let task = Waker::from(Arc::new(Task::default()));
    let mut join = build(checks);

    gates[0].open();

    assert!(poll_once(&mut join, &task).is_pending());

    gates[0].open();

    assert!(poll_once(&mut join, &task).is_pending());

    gates[1].open();

    let done = poll_once(&mut join, &task).is_ready();

    drop(join);

    gates[1].open();

    ([gates[0].polls(), gates[1].polls()], done)
}

#[test]
fn joins_repoll_only_the_checks_that_were_woken() {
    let first = polls_with_one_gate_opened(First::new);
    let collected = polls_with_one_gate_opened(|gates| {
        Box::pin(collect_all(gates.into_iter().map(collecting_gated)))
    });

    assert_eq!(first, (vec![2, 2, 2, 2], [1, 3]));
    assert_eq!(collected, first);
}

#[test]
fn joins_finish_when_woken_from_other_threads() {
    const ROUNDS: usize = 50;

    for _ in 0..ROUNDS {
        let (first, first_polls) = opened_from_other_threads(First::new);
        let (collected, collected_polls) =
            opened_from_other_threads(|gates| collect_all(gates.into_iter().map(collecting_gated)));

        assert!(first.is_ok() && collected.is_ok());
        assert!(first_polls <= 2, "a check was polled {first_polls} times");
        assert!(
            collected_polls <= 2,
            "a check was polled {collected_polls} times"
        );
    }
}

#[test]
fn a_check_woken_twice_before_its_next_poll_is_polled_once() {
    let gate = Arc::new(Gate::default());
    let task = Arc::new(Task::default());
    let waker = Waker::from(Arc::clone(&task));
    let mut join = First::new([WakesTwice(Gated(Arc::clone(&gate)))]);

    let woke_itself = poll_once(&mut join, &waker);
    let wakeups = task.wakeups();
    let repolled = poll_once(&mut join, &waker);

    assert!(woke_itself.is_pending() && repolled.is_pending());
    assert_eq!(wakeups, 1);
    assert_eq!(gate.polls(), 2);

    gate.open();

    assert!(poll_once(&mut join, &waker).is_ready());
    assert_eq!(gate.polls(), 3);
}

#[test]
fn a_finished_check_woken_again_is_not_polled_and_late_wakeups_are_harmless() {
    let first = polls_with_a_finished_check_woken(First::new);
    let collected = polls_with_a_finished_check_woken(|gates| {
        Box::pin(collect_all(gates.into_iter().map(collecting_gated)))
    });

    assert_eq!(first, ([1, 2], true));
    assert_eq!(collected, first);
}
