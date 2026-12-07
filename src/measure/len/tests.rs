#![allow(clippy::needless_borrows_for_generic_args)]

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use super::*;

fn via<T: Len>(value: T) -> usize {
    value.length()
}

#[test]
fn length_of_strings_counts_chars_not_bytes() {
    let text = "héllo";

    assert_eq!(text.len(), 6);
    assert_eq!(text.length(), 5);
    assert_eq!(text.to_owned().length(), 5);
    assert_eq!("".length(), 0);
}

#[test]
fn length_of_string_forms_agrees() {
    let owned = String::from("日本語");
    let cow: Cow<'_, str> = Cow::Borrowed("日本語");
    let boxed: Box<str> = "日本語".into();
    let arc: Arc<str> = "日本語".into();
    let rc: Rc<str> = "日本語".into();

    assert_eq!(via(&owned), 3);
    assert_eq!(cow.length(), 3);
    assert_eq!(boxed.length(), 3);
    assert_eq!(arc.length(), 3);
    assert_eq!(rc.length(), 3);
}

#[test]
fn length_of_collections_counts_elements() {
    let array = [1, 2, 3];
    let vec = vec![1, 2];
    let deque: VecDeque<i32> = VecDeque::from([1]);
    let hash_map: HashMap<&str, i32> = HashMap::from([("a", 1), ("b", 2)]);
    let btree_map: BTreeMap<&str, i32> = BTreeMap::from([("a", 1)]);
    let hash_set: HashSet<i32> = HashSet::from([1, 2, 3, 4]);
    let btree_set: BTreeSet<i32> = BTreeSet::new();

    assert_eq!(array.length(), 3);
    assert_eq!(array[..2].length(), 2);
    assert_eq!(vec.length(), 2);
    assert_eq!(deque.length(), 1);
    assert_eq!(hash_map.length(), 2);
    assert_eq!(btree_map.length(), 1);
    assert_eq!(hash_set.length(), 4);
    assert_eq!(btree_set.length(), 0);
}

#[test]
fn length_forwards_through_pointers() {
    let mut vec = vec![1, 2, 3];
    let boxed: Box<[i32]> = vec.clone().into();
    let arc: Arc<Vec<i32>> = Arc::new(vec.clone());
    let cow: Cow<'_, [i32]> = Cow::Borrowed(&[1, 2]);

    assert_eq!(via(&&vec), 3);
    assert_eq!(via(&mut vec), 3);
    assert_eq!(boxed.length(), 3);
    assert_eq!(arc.length(), 3);
    assert_eq!(cow.length(), 2);
}
