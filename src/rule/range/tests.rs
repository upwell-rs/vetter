use std::sync::Arc;

use super::*;

fn passes<T: Compare<B> + ?Sized, B: Copy + Send + Sync + 'static>(
    rule: Range<B>,
    value: &T,
) -> bool {
    rule.check(value)
}

const PORT: Range<u16> = Range::<u16>::between(1, 65535);

#[test]
fn range_between_is_inclusive_at_both_edges() {
    assert!(!passes(PORT, &0_u16));
    assert!(passes(PORT, &1_u16));
    assert!(passes(PORT, &65535_u16));
    assert!(!passes(Range::<u16>::between(1, 65534), &65535_u16));
}

#[test]
fn range_open_ended_bounds() {
    let at_least = Range::<i32>::at_least(-5);
    let at_most = Range::<i32>::at_most(5);

    assert!(passes(at_least, &i32::MAX));
    assert!(!passes(at_least, &-6));
    assert!(passes(at_most, &i32::MIN));
    assert!(!passes(at_most, &6));
    assert!(passes(Range::<i32>::new(None, None), &0));
}

#[test]
fn range_handles_extreme_integers() {
    assert!(passes(
        Range::<i128>::between(i128::MIN, i128::MAX),
        &i128::MIN
    ));
    assert!(passes(Range::<u128>::at_least(u128::MAX), &u128::MAX));
    assert!(!passes(Range::<u8>::at_most(0), &1_u8));
    assert!(passes(Range::<usize>::between(0, usize::MAX), &usize::MAX));
    assert!(passes(Range::<isize>::at_least(isize::MIN), &isize::MIN));
}

#[test]
fn range_nan_fails_every_range() {
    assert!(!passes(
        Range::<f64>::between(f64::MIN, f64::MAX),
        &f64::NAN
    ));
    assert!(!passes(Range::<f64>::at_least(0.0), &f64::NAN));
    assert!(!passes(Range::<f64>::at_most(0.0), &f64::NAN));
    assert!(!passes(Range::<f32>::at_least(0.0), &f32::NAN));
}

#[test]
fn range_floats_use_inclusive_bounds() {
    let rule = Range::<f64>::between(0.0, 1.0);

    assert!(passes(rule, &0.0));
    assert!(passes(rule, &1.0));
    assert!(!passes(rule, &1.000_000_1));
    assert!(!passes(rule, &f64::INFINITY));
    assert!(passes(
        Range::<f64>::at_least(f64::NEG_INFINITY),
        &f64::NEG_INFINITY
    ));
}

#[test]
fn range_forwards_through_pointers() {
    let boxed = Box::new(5_u16);
    let arc = Arc::new(0_u16);

    assert!(passes(PORT, &boxed));
    assert!(!passes(PORT, &arc));
    assert!(passes(PORT, &&5_u16));
}

#[test]
fn range_reports_kind_and_constraint() {
    assert_eq!(Rule::<u16>::kind(&PORT), ErrorKind::Range);
    assert_eq!(
        Rule::<u16>::constraint(&PORT),
        Constraint::Range {
            min: Some(Number::UInt(1)),
            max: Some(Number::UInt(65535)),
        }
    );
    assert_eq!(
        Rule::<i8>::constraint(&Range::<i8>::at_most(-3)),
        Constraint::Range {
            min: None,
            max: Some(Number::Int(-3)),
        }
    );
    assert_eq!(
        Rule::<f64>::constraint(&Range::<f64>::at_least(0.5)),
        Constraint::Range {
            min: Some(Number::Float(0.5)),
            max: None,
        }
    );
    assert_eq!(PORT.min(), Some(1));
    assert_eq!(PORT.max(), Some(65535));
}

#[test]
#[should_panic(expected = "`min` must not be above `max`")]
fn range_rejects_inverted_bounds() {
    let _ = Range::<u32>::between(10, 1);
}

#[test]
#[should_panic(expected = "`min` must not be NaN")]
fn range_rejects_a_nan_bound() {
    let _ = Range::<f64>::between(f64::NAN, 1.0);
}

#[test]
#[should_panic(expected = "`max` must not be NaN")]
fn range_rejects_a_nan_upper_bound_of_a_closed_range() {
    let _ = Range::<f32>::between(0.0, f32::NAN);
}

#[test]
#[should_panic(expected = "`min` must not be NaN")]
fn range_at_least_rejects_a_nan_bound() {
    let _ = Range::<f64>::at_least(f64::NAN);
}

#[test]
#[should_panic(expected = "`max` must not be NaN")]
fn range_at_most_rejects_a_nan_bound() {
    let _ = Range::<f64>::at_most(f64::NAN);
}

#[test]
fn f32_bounds_keep_their_single_precision_display() {
    let constraint = Rule::<f32>::constraint(&Range::<f32>::at_least(0.1));

    assert_eq!(
        constraint,
        Constraint::Range {
            min: Some(Number::F32(0.1)),
            max: None,
        }
    );
    assert_eq!(constraint.to_string(), "at least 0.1");
}
