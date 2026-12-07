use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;

#[test]
fn non_empty_on_every_string_form() {
    let rule = NonEmpty::new();
    let cow: Cow<'_, str> = Cow::Borrowed("a");
    let boxed: Box<str> = "".into();
    let arc: Arc<str> = "a".into();

    assert!(rule.check("a"));
    assert!(!rule.check(""));
    assert!(rule.check(&String::from("a")));
    assert!(!rule.check(&String::new()));
    assert!(rule.check(&cow));
    assert!(!rule.check(&boxed));
    assert!(rule.check(&arc));
    assert!(rule.check(&"a"));
}

#[test]
fn non_empty_on_collections() {
    let rule = NonEmpty;

    assert!(rule.check(&vec![0]));
    assert!(!rule.check(&Vec::<u8>::new()));
    assert!(!rule.check(&BTreeMap::<u8, u8>::new()));
    assert!(rule.check(&[0_u8; 1]));
    assert!(!rule.check(&[0_u8; 0]));
}

#[test]
fn non_empty_reports_length_with_a_minimum_of_one() {
    let rule = <NonEmpty as Default>::default();

    assert_eq!(Rule::<str>::kind(&rule), ErrorKind::Length);
    assert_eq!(
        Rule::<str>::constraint(&rule),
        Constraint::Length {
            min: Some(1),
            max: None,
        }
    );
}
