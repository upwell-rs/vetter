//! The forwarding impls beyond `Vec`, `Option` and the thread-safe pointers.

use std::borrow::Cow;
use std::cmp;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

use super::*;

/// Collects every failure of `value` and returns their paths.
fn failed_paths<T: ValidateAsync<Directory> + ?Sized>(value: &T, cx: &Directory) -> Vec<String> {
    block_on(value.validate_all_async_in(cx))
        .err()
        .map(|errors| {
            errors
                .iter()
                .map(|error| error.path().to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn maps_check_values_under_key_segments() {
    let directory = Directory::new(&["root"]);
    let btree = BTreeMap::from([("web", Account::named("root")), ("api", Account::named(""))]);
    let hash = HashMap::from([(8080_u16, Account::named("root"))]);

    let first = block_on(btree.validate_async_in(&directory)).expect_err("empty name");

    assert_eq!(first.path().to_string(), "api.name");
    assert_eq!(failed_paths(&btree, &directory), ["api.name", "web.name"]);
    assert_eq!(failed_paths(&hash, &directory), [r#"["8080"].name"#]);
}

#[test]
fn every_sequence_checks_elements_under_index_segments() {
    let directory = Directory::new(&["root"]);
    let expected = ["[1].name"];
    let array = [Account::named("a"), Account::named("root")];
    let deque = VecDeque::from(names(&["a", "root"]));
    let set: BTreeSet<_> = [("a", 0), ("root", 1)]
        .into_iter()
        .map(|(name, rank)| Ranked(rank, Account::named(name)))
        .collect();

    assert_eq!(failed_paths(&array, &directory), expected);
    assert_eq!(failed_paths(&deque, &directory), expected);
    assert_eq!(failed_paths(&set, &directory), expected);
    assert_eq!(failed_paths(&array[..], &directory), expected);
}

#[test]
fn pointers_forward_without_a_segment() {
    let directory = Directory::new(&["root"]);
    let mut unique = Account::named("root");
    let shared = Rc::new(Account::named("root"));
    let cow: Cow<'_, [Account]> = Cow::Owned(names(&["root"]));

    let passed = SyncPassed::check(&shared, &directory).expect("the name is not empty");

    assert_eq!(failed_paths(&&mut unique, &directory), ["name"]);
    assert_eq!(
        block_on(shared.check_async_in(&directory, &Unbounded, passed))
            .map_err(|error| error.path().to_string()),
        Err("name".to_owned())
    );
    assert_eq!(failed_paths(&cow, &directory), ["[0].name"]);
    const { assert!(!<Option<Vec<Account>> as AsyncChecks<Directory>>::EMPTY) };
}

/// Orders accounts in a set by rank.
struct Ranked(u8, Account);

impl PartialEq for Ranked {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for Ranked {}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ranked {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl RuleTable for Ranked {
    type Errors = AccountErrors;

    const RULES: &'static [RuleEntry<NoCode>] = Account::RULES;
}

impl Validate<Directory> for Ranked {
    fn validate_in(&self, cx: &Directory) -> Result<(), ValidationError<AccountErrors>> {
        self.1.validate_in(cx)
    }

    fn validate_all_in(&self, cx: &Directory) -> Result<(), ValidationErrors<AccountErrors>> {
        self.1.validate_all_in(cx)
    }
}

impl AsyncChecks<Directory> for Ranked {
    fn check_async_in(
        &self,
        cx: &Directory,
        permits: &impl Permits,
        passed: SyncPassed,
    ) -> impl Future<Output = Result<(), ValidationError<AccountErrors>>> + Send {
        self.1.check_async_in(cx, permits, passed)
    }

    fn check_all_async_in(
        &self,
        cx: &Directory,
        permits: &impl Permits,
    ) -> impl Future<Output = Result<(), ValidationErrors<AccountErrors>>> + Send {
        self.1.check_all_async_in(cx, permits)
    }
}
