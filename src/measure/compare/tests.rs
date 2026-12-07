#![allow(clippy::needless_borrows_for_generic_args)]

use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

use super::*;

fn via<T: Compare<B>, B: ?Sized>(value: T, bound: &B) -> Option<Ordering> {
    value.compare(bound)
}

#[test]
fn compare_orders_integers_and_edges() {
    assert_eq!(1_i8.compare(&2), Some(Ordering::Less));
    assert_eq!(i128::MAX.compare(&i128::MAX), Some(Ordering::Equal));
    assert_eq!(u64::MAX.compare(&0), Some(Ordering::Greater));
    assert_eq!(usize::MIN.compare(&1), Some(Ordering::Less));
}

#[test]
fn compare_orders_char_and_bool() {
    assert_eq!('a'.compare(&'b'), Some(Ordering::Less));
    assert_eq!(true.compare(&false), Some(Ordering::Greater));
    assert_eq!(false.compare(&false), Some(Ordering::Equal));
}

#[test]
fn compare_floats_is_unordered_for_nan() {
    assert_eq!(1.5_f64.compare(&1.5), Some(Ordering::Equal));
    assert_eq!(f32::NEG_INFINITY.compare(&0.0), Some(Ordering::Less));
    assert_eq!(f64::NAN.compare(&1.0), None);
    assert_eq!(1.0_f64.compare(&f64::NAN), None);
    assert_eq!(f32::NAN.compare(&f32::NAN), None);
}

#[test]
fn compare_strings_against_static_bounds_in_every_form() {
    let bound: &'static str = "m";
    let owned = String::from("a");
    let cow: Cow<'_, str> = Cow::Owned("z".to_owned());
    let boxed: Box<str> = "m".into();
    let arc: Arc<str> = "a".into();
    let rc: Rc<str> = "z".into();

    assert_eq!("a".compare(&bound), Some(Ordering::Less));
    assert_eq!(owned.compare(&bound), Some(Ordering::Less));
    assert_eq!(via(&owned, &bound), Some(Ordering::Less));
    assert_eq!(cow.compare(&bound), Some(Ordering::Greater));
    assert_eq!(boxed.compare(&bound), Some(Ordering::Equal));
    assert_eq!(arc.compare(&bound), Some(Ordering::Less));
    assert_eq!(rc.compare(&bound), Some(Ordering::Greater));
}

#[test]
fn compare_forwards_numbers_through_pointers() {
    let mut value = 5_u32;
    let boxed = Box::new(7_u32);

    assert_eq!(via(&value, &5), Some(Ordering::Equal));
    assert_eq!(via(&mut value, &6), Some(Ordering::Less));
    assert_eq!(boxed.compare(&6), Some(Ordering::Greater));
    assert_eq!(Arc::new(1.0_f64).compare(&f64::NAN), None);
}
