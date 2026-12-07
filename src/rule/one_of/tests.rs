use std::borrow::Cow;
use std::sync::Arc;

use super::*;

const COLORS: OneOf<&'static str> = OneOf::<&'static str>::new(&["red", "green"]);
const PORTS: OneOf<u16> = OneOf::<u16>::new(&[80, 443], &[80, 443]);

#[test]
fn one_of_strings_on_every_form() {
    let owned = String::from("red");
    let cow: Cow<'_, str> = Cow::Borrowed("green");
    let boxed: Box<str> = "blue".into();
    let arc: Arc<str> = "green".into();

    assert!(COLORS.check("red"));
    assert!(COLORS.check(&owned));
    assert!(COLORS.check(&"red"));
    assert!(COLORS.check(&cow));
    assert!(!COLORS.check(&boxed));
    assert!(COLORS.check(&arc));
    assert!(!COLORS.check(""));
    assert!(!COLORS.check("Red"));
}

#[test]
fn one_of_integers_chars_and_empty_list() {
    let letters = OneOf::<char>::new(&['a', 'b']);
    let signed = OneOf::<i64>::new(&[-1, i64::MIN], &[-1, i64::MIN as i128]);
    let none = OneOf::<u8>::new(&[], &[]);

    assert!(PORTS.check(&443_u16));
    assert!(!PORTS.check(&0_u16));
    assert!(letters.check(&'b'));
    assert!(!letters.check(&'c'));
    assert!(signed.check(&i64::MIN));
    assert!(!signed.check(&0_i64));
    assert!(!none.check(&0_u8));
}

#[test]
fn one_of_reports_kind_and_constraint() {
    assert_eq!(Rule::<str>::kind(&COLORS), ErrorKind::OneOf);
    assert_eq!(
        Rule::<str>::constraint(&COLORS),
        Constraint::OneOf(Literals::Str(&["red", "green"]))
    );
    assert_eq!(
        Rule::<u16>::constraint(&PORTS),
        Constraint::OneOf(Literals::UInt(&[80, 443]))
    );
    assert_eq!(
        Rule::<char>::constraint(&OneOf::<char>::new(&['x'])),
        Constraint::OneOf(Literals::Char(&['x']))
    );
    assert_eq!(
        Rule::<i8>::constraint(&OneOf::<i8>::new(&[-2], &[-2])),
        Constraint::OneOf(Literals::Int(&[-2]))
    );
    assert_eq!(PORTS.values(), &[80, 443]);
}

#[test]
#[should_panic(expected = "`literals` must list the same values as `values`")]
fn one_of_rejects_lists_that_differ() {
    let _ = OneOf::<u16>::new(&[80], &[443]);
}

#[test]
#[should_panic(expected = "`literals` must list the same values as `values`")]
fn one_of_rejects_lists_of_different_length() {
    let _ = OneOf::<u16>::new(&[80, 443], &[80]);
}
