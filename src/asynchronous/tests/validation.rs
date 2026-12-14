//! The async validation methods on a direct impl, `Vec`, `Option` and the wrappers.

use super::*;

#[test]
fn direct_impl_fails_fast_on_taken_name() {
    let directory = Directory::new(&["root"]);

    let error = block_on(Account::named("root").validate_async_in(&directory))
        .expect_err("a taken name is invalid");

    assert_eq!(error.kind(), ErrorKind::Other);
    assert_eq!(error.rule(), "free_name");
    assert_eq!(path_of(&error), [Segment::Field("name")]);
}

#[test]
fn unavailable_validator_keeps_its_typed_cause() {
    let directory = Directory::offline();

    let error = block_on(Account::named("alice").validate_async_in(&directory))
        .expect_err("an offline directory cannot accept");

    assert_eq!(error.kind(), ErrorKind::Unavailable);
    assert!(matches!(error.unavailable(), Some(Offline)));
}

#[test]
fn sync_rules_run_first_and_skip_the_lookup() {
    let directory = Directory::new(&[]);
    let account = Account::named("");

    let fast = block_on(account.validate_async_in(&directory)).expect_err("empty name");
    let all = block_on(account.validate_all_async_in(&directory)).expect_err("empty name");

    assert_eq!(fast.kind(), ErrorKind::Length);
    assert_eq!(all.len(), 1);
    assert_eq!(directory.lookups(), 0);
}

#[test]
fn vec_fail_fast_stops_at_first_failure_with_index_path() {
    let directory = Directory::new(&["taken", "also"]);
    let accounts = names(&["a", "taken", "also"]);

    let error = block_on(accounts.validate_async_in(&directory)).expect_err("second is taken");

    assert_eq!(path_of(&error), [Segment::Index(1), Segment::Field("name")]);
    assert_eq!(directory.lookups(), 2);
}

#[test]
fn vec_collect_all_gathers_every_failure_in_order() {
    let directory = Directory::new(&["taken"]);
    let accounts = names(&["taken", "free", ""]);

    let errors =
        block_on(accounts.validate_all_async_sorted_in(&directory)).expect_err("two failures");
    let paths: Vec<_> = errors.iter().map(path_of).collect();

    assert_eq!(
        paths,
        [
            vec![Segment::Index(0), Segment::Field("name")],
            vec![Segment::Index(2), Segment::Field("name")],
        ]
    );
    assert_eq!(directory.lookups(), 2);
}

#[test]
fn valid_values_pass_through_every_wrapper() {
    let directory = Directory::new(&["root"]);
    let account = Account::named("alice");
    let boxed = Box::new(Account::named("alice"));
    let shared = Arc::new(Account::named("alice"));
    let some = Some(Account::named("alice"));
    let list = names(&["alice", "bob"]);

    assert!(block_on(ValidateAsync::validate_async_in(&&account, &directory)).is_ok());
    assert!(block_on(boxed.validate_async_in(&directory)).is_ok());
    assert!(block_on(shared.validate_async_in(&directory)).is_ok());
    assert!(block_on(some.validate_all_async_in(&directory)).is_ok());
    assert!(block_on(list.validate_all_async_in(&directory)).is_ok());
    assert!(block_on(list.as_slice().validate_async_in(&directory)).is_ok());
}

#[test]
fn invalid_values_fail_through_every_wrapper() {
    let directory = Directory::new(&["root"]);
    let reference = &Account::named("root");
    let boxed = Box::new(Account::named("root"));
    let shared = Arc::new(Account::named("root"));
    let some = Some(Account::named("root"));

    assert!(block_on(reference.validate_async_in(&directory)).is_err());
    assert!(block_on(boxed.validate_all_async_in(&directory)).is_err());
    assert!(block_on(shared.validate_async_in(&directory)).is_err());
    assert!(block_on(some.validate_async_in(&directory)).is_err());
}

#[test]
fn option_none_passes_without_a_lookup() {
    let directory = Directory::new(&["root"]);
    let none: Option<Account> = None;

    let fast = block_on(none.validate_async_in(&directory));
    let all = block_on(none.validate_all_async_in(&directory));

    assert!(fast.is_ok());
    assert!(all.is_ok());
    assert_eq!(directory.lookups(), 0);
}

#[test]
fn nested_wrappers_prefix_the_path_once_per_level() {
    let directory = Directory::new(&["root"]);
    let nested = vec![vec![Account::named("a")], vec![Account::named("root")]];

    let error = block_on(nested.validate_async_in(&directory)).expect_err("inner is taken");

    assert_eq!(
        path_of(&error),
        [Segment::Index(1), Segment::Index(0), Segment::Field("name")]
    );
}

#[test]
fn returned_futures_are_send() {
    let directory = Directory::new(&[]);
    let account = Account::named("alice");
    let boxed = Box::new(Account::named("alice"));
    let shared = Arc::new(Account::named("alice"));
    let some = Some(Account::named("alice"));
    let list = names(&["alice"]);

    assert_send(&AsyncValidator::<str>::validate(&directory, "alice"));
    assert_send(&account.validate_async_in(&directory));
    assert_send(&account.validate_all_async_in(&directory));
    assert_send(&ValidateAsync::validate_async_in(&&account, &directory));
    assert_send(&boxed.validate_all_async_in(&directory));
    assert_send(&shared.validate_async_in(&directory));
    assert_send(&some.validate_async_in(&directory));
    assert_send(&list.validate_all_async_in(&directory));
    assert_send(&list.as_slice().validate_async_in(&directory));
}
