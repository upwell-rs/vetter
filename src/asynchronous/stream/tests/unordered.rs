//! Merging the elements of a collection: completion order, the first pass in position order and
//! violations ready together in the order they woke.

use super::*;

#[test]
fn unordered_hands_out_violations_in_completion_order() {
    let log = Started::default();
    let units = checks(
        &[(6, true), (0, true), (3, true), (1, true), (2, false)],
        &log,
    );

    let (found, polls) = drain(Unordered::new(units));

    assert_eq!(found, at(&[1, 3, 2, 0]));
    assert_eq!(polls, 4);
    assert_eq!(started(&log), [0, 1, 2, 3, 4]);
}

#[test]
fn unordered_without_streams_ends_at_once() {
    let (found, polls) = drain(Unordered::new(Vec::<Finished<Delayed, Builtin>>::new()));

    assert!(found.is_empty());
    assert_eq!(polls, 1);
}

#[test]
fn a_woken_stream_hands_out_every_violation_it_has_in_order() {
    let mut many = Found::new();

    many.push(failure(7));
    many.push(failure(8));

    let (found, polls) = drain(Unordered::new([
        Errors::new(0, Found::new()),
        Errors::new(1, many),
    ]));

    assert_eq!(
        found,
        [(1, vec![Segment::Index(7)]), (1, vec![Segment::Index(8)])]
    );
    assert_eq!(polls, 1);
}

#[test]
fn elements_ready_together_come_in_the_order_they_woke() {
    let gates: Vec<Arc<Gate>> = (0..3).map(|_| Arc::default()).collect();
    let mut walk = Unordered::new(gates.iter().enumerate().map(|(index, gate)| {
        let check = Opened {
            index,
            gate: Arc::clone(gate),
        };

        Finished::new(index, check)
    }));

    assert!(poll_once(&mut walk).is_pending());

    gates[2].open();
    gates[0].open();

    let together: Vec<_> = (0..3).map(|_| position_of(poll_once(&mut walk))).collect();

    gates[1].open();

    let last = position_of(poll_once(&mut walk));

    assert_eq!(
        together,
        [Poll::Ready(Some(2)), Poll::Ready(Some(0)), Poll::Pending]
    );
    assert_eq!(last, Poll::Ready(Some(1)));
    assert_eq!(position_of(poll_once(&mut walk)), Poll::Ready(None));
}
