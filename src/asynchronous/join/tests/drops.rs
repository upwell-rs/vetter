//! When and in which order `first2` drops its checks: as the `async fn` it replaced did.

use super::*;

/// Every poll and drop of the [`Logged`] checks, and each output of the join, in order.
type Log = Arc<Mutex<Vec<String>>>;

/// A check that stays pending for `delay` polls, waking itself, then fails or passes; logs its
/// polls and its drop under its name.
struct Logged {
    name: &'static str,
    delay: usize,
    fails: bool,
    log: Log,
}

impl Logged {
    fn new(log: &Log, name: &'static str, delay: usize, fails: bool) -> Self {
        Self {
            name,
            delay,
            fails,
            log: Arc::clone(log),
        }
    }
}

impl Drop for Logged {
    fn drop(&mut self) {
        record(&self.log, format!("drop {}", self.name));
    }
}

impl Future for Logged {
    type Output = Result<(), Error>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        record(&self.log, format!("poll {}", self.name));

        if self.delay > 0 {
            self.delay -= 1;
            cx.waker().wake_by_ref();

            return Poll::Pending;
        }

        Poll::Ready(match self.fails {
            true => Err(ValidationError::invalid(ErrorKind::Other, self.name)),
            false => Ok(()),
        })
    }
}

fn record(log: &Log, entry: String) {
    log.lock().expect("no test panics holding it").push(entry);
}

/// Polls `join` up to `polls` times, logging each output, then drops it: the log.
fn logged<J>(log: &Log, join: J, polls: usize) -> Vec<String>
where
    J: Future<Output = Result<(), Error>>,
{
    let mut join = Box::pin(join);
    let mut cx = Context::from_waker(Waker::noop());

    for _ in 0..polls {
        let output = join.as_mut().poll(&mut cx);
        let entry = match &output {
            Poll::Pending => "pending".to_owned(),
            Poll::Ready(Ok(())) => "passed".to_owned(),
            Poll::Ready(Err(error)) => format!("failed {}", error.rule()),
        };

        record(log, entry);

        if output.is_ready() {
            break;
        }
    }

    drop(join);
    record(log, "join dropped".to_owned());

    log.lock().expect("no test panics holding it").clone()
}

#[test]
fn first2_drops_both_checks_right_first_before_it_returns() {
    let (failing, passing) = (Log::default(), Log::default());

    let failed = logged(
        &failing,
        first2(
            Logged::new(&failing, "a", 0, true),
            Logged::new(&failing, "b", 3, false),
        ),
        5,
    );
    let passed = logged(
        &passing,
        first2(
            Logged::new(&passing, "a", 0, false),
            Logged::new(&passing, "b", 1, false),
        ),
        5,
    );

    assert_eq!(
        failed,
        ["poll a", "drop b", "drop a", "failed a", "join dropped"]
    );
    assert_eq!(
        passed,
        [
            "poll a",
            "poll b",
            "pending",
            "poll b",
            "drop b",
            "drop a",
            "passed",
            "join dropped"
        ]
    );
}

#[test]
fn first2_drops_a_nested_chain_innermost_right_first_when_one_fails() {
    let log = Log::default();

    let entries = logged(
        &log,
        first2(
            Logged::new(&log, "a", 3, false),
            first2(
                Logged::new(&log, "b", 3, false),
                Logged::new(&log, "c", 1, true),
            ),
        ),
        5,
    );

    assert_eq!(
        entries,
        [
            "poll a",
            "poll b",
            "poll c",
            "pending",
            "poll a",
            "poll b",
            "poll c",
            "drop c",
            "drop b",
            "drop a",
            "failed c",
            "join dropped"
        ]
    );
}

#[test]
fn first2_dropped_drops_right_first_once_polled_and_in_order_before() {
    let (polled, unpolled) = (Log::default(), Log::default());

    let cancelled = logged(
        &polled,
        first2(
            Logged::new(&polled, "a", 0, false),
            Logged::new(&polled, "b", 5, false),
        ),
        1,
    );
    let never_polled = logged(
        &unpolled,
        first2(
            Logged::new(&unpolled, "a", 5, false),
            first2(
                Logged::new(&unpolled, "b", 5, false),
                Logged::new(&unpolled, "c", 5, false),
            ),
        ),
        0,
    );

    assert_eq!(
        cancelled,
        [
            "poll a",
            "poll b",
            "pending",
            "drop b",
            "drop a",
            "join dropped"
        ]
    );
    assert_eq!(never_polled, ["drop a", "drop b", "drop c", "join dropped"]);
}

#[test]
#[should_panic(expected = "`First2` polled after it finished")]
fn first2_polled_after_it_finished_panics() {
    let log = Log::default();
    let mut join = Box::pin(first2(
        Logged::new(&log, "a", 0, false),
        Logged::new(&log, "b", 0, false),
    ));
    let mut cx = Context::from_waker(Waker::noop());

    assert!(join.as_mut().poll(&mut cx).is_ready());

    let _ = join.as_mut().poll(&mut cx);
}
