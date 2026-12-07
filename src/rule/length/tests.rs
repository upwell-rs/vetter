use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use super::*;

const NAME: Length = Length::between(2, 4);

#[test]
fn length_bounds_are_inclusive_for_every_string_form() {
    let owned = String::from("abcd");
    let cow: Cow<'_, str> = Cow::Borrowed("ab");
    let boxed: Box<str> = "a".into();
    let arc: Arc<str> = "abcde".into();

    assert!(NAME.check("abcd"));
    assert!(NAME.check(&owned));
    assert!(NAME.check(&"abcd"));
    assert!(NAME.check(&cow));
    assert!(!NAME.check(&boxed));
    assert!(!NAME.check(&arc));
}

#[test]
fn length_counts_chars_for_strings() {
    assert!(NAME.check("日本語"));
    assert!(!Length::at_most(2).check("日本語"));
}

#[test]
fn length_open_and_equal_bounds() {
    assert!(Length::at_least(0).check(""));
    assert!(!Length::at_least(1).check(""));
    assert!(Length::at_most(0).check(""));
    assert!(Length::new(None, None).check(&Vec::<u8>::new()));
    assert!(Length::equal(3).check(&[1, 2, 3]));
    assert!(!Length::equal(3).check(&[1, 2]));
    assert!(!Length::equal(3).check(&[1, 2, 3, 4][..]));
}

#[test]
fn length_applies_to_collections() {
    let map = HashMap::from([("a", 1)]);

    assert!(Length::equal(1).check(&map));
    assert!(Length::at_least(2).check(&vec![1, 2]));
}

#[test]
fn length_reports_kind_and_constraint() {
    assert_eq!(Rule::<str>::kind(&NAME), ErrorKind::Length);
    assert_eq!(
        Rule::<str>::constraint(&NAME),
        Constraint::Length {
            min: Some(2),
            max: Some(4),
        }
    );
}

#[test]
#[should_panic(expected = "`min` must not be above `max`")]
fn length_rejects_inverted_bounds() {
    let _ = Length::between(5, 2);
}
