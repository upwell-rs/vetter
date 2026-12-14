//! `violations_async_in` on a direct impl, which streams what it collects, and through `Vec`,
//! `Option`, the pointers and maps.

use std::collections::BTreeMap;

use super::executor::drain;
use super::*;

/// The paths of every violation `value` streams, in the order handed out.
fn streamed<T>(value: &T, directory: &Directory) -> Vec<Vec<Segment>>
where
    T: ValidateAsync<Directory> + ?Sized,
{
    let (found, _) = drain(value.violations_async_in(directory, &Unbounded));

    found
        .iter()
        .map(|error| error.path().segments().cloned().collect())
        .collect()
}

#[test]
fn a_hand_written_impl_streams_what_it_collects() {
    let directory = Directory::new(&["root"]);

    let taken = streamed(&Account::named("root"), &directory);
    let empty = streamed(&Account::named(""), &directory);
    let free = streamed(&Account::named("alice"), &directory);

    assert_eq!(taken, [[Segment::Field("name")]]);
    assert_eq!(empty, [[Segment::Field("name")]]);
    assert!(free.is_empty());
    assert_eq!(directory.lookups(), 2);
}

#[test]
fn wrappers_stream_under_the_same_paths_as_they_collect() {
    let directory = Directory::new(&["root"]);
    let list = names(&["root", "alice", ""]);
    let nested = vec![None, Some(Box::new(Account::named("root")))];
    let map = BTreeMap::from([
        ("a", Account::named("alice")),
        ("b", Account::named("root")),
    ]);
    let none: Option<Account> = None;

    let collected = block_on(list.validate_all_async_in(&directory)).expect_err("two failures");
    let collected: Vec<_> = collected.iter().map(path_of).collect();

    assert_eq!(streamed(&list, &directory), collected);
    assert_eq!(
        streamed(&nested, &directory),
        [[Segment::Index(1), Segment::Field("name")]]
    );
    assert_eq!(
        streamed(&map, &directory),
        [[Segment::Key("b".into()), Segment::Field("name")]]
    );
    assert!(streamed(&none, &directory).is_empty());
}

#[test]
fn returned_streams_are_send() {
    let directory = Directory::new(&[]);
    let account = Account::named("alice");
    let list = names(&["alice"]);
    let some = Some(Account::named("alice"));

    assert_send(&account.violations_async_in(&directory, &Unbounded));
    assert_send(&list.violations_async_in(&directory, &Limit::default()));
    assert_send(&some.violations_async_in(&directory, &Unbounded));
}
