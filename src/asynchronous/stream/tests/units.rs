//! The units: violations already found, and a nested stream or what was found without it.

use super::*;

#[test]
fn a_gated_stream_hands_out_its_stream_or_the_violations_found_without_it() {
    let log = Started::default();
    let mut found = Found::new();

    found.push(failure(5));

    let open = checks(&[(2, true)], &log)
        .into_iter()
        .next()
        .expect("one check");
    let lift = |(position, error): (usize, ValidationError<Builtin>)| {
        (position, error.at(Segment::Field("items")))
    };

    let (opened, open_polls) = drain(Lifted::new(Gated::open(open), lift));
    let (closed, closed_polls) = drain(Lifted::new(
        Gated::<Finished<Delayed, _>, _>::closed(3, found),
        lift,
    ));

    let lifted = |position, index| {
        vec![(
            position,
            vec![Segment::Field("items"), Segment::Index(index)],
        )]
    };

    assert_eq!(opened, lifted(0, 0));
    assert_eq!(closed, lifted(3, 5));
    assert_eq!((open_polls, closed_polls), (3, 1));
}
