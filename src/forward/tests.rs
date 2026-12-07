use std::borrow::Cow;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use crate::error::{
    Builtin, ErrorKind, ErrorSet, RuleEntry, Segment, ValidationError, ValidationErrors,
};
use crate::validate::{RuleTable, Validate, ValidateExt};

/// Fails when its number is odd.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Even(u32);

impl RuleTable for Even {
    type Errors = Builtin;

    const RULES: &'static [RuleEntry<<Builtin as ErrorSet>::Code>] = &[];
}

impl Validate<()> for Even {
    fn validate_in(&self, _cx: &()) -> Result<(), ValidationError<Builtin>> {
        if self.0.is_multiple_of(2) {
            return Ok(());
        }

        Err(ValidationError::invalid(ErrorKind::Range, "odd"))
    }

    fn validate_all_in(&self, cx: &()) -> Result<(), ValidationErrors<Builtin>> {
        self.validate_in(cx).map_err(Into::into)
    }
}

fn evens(values: &[u32]) -> Vec<Even> {
    values.iter().copied().map(Even).collect()
}

fn paths<E: ErrorSet>(errors: &ValidationErrors<E>) -> Vec<Vec<Segment>> {
    errors
        .iter()
        .map(|error| error.path().segments().cloned().collect())
        .collect()
}

fn path<E: ErrorSet>(error: &ValidationError<E>) -> Vec<Segment> {
    error.path().segments().cloned().collect()
}

/// Validates through `T` itself, so a pointer impl runs rather than auto-deref.
fn fail_fast<T: Validate<()>>(value: &T) -> Result<(), ValidationError<T::Errors>> {
    value.validate_in(&())
}

fn key(name: &str) -> Segment {
    Segment::Key(name.into())
}

#[test]
fn rules_are_forwarded_with_the_error_set() {
    fn same_errors<T: RuleTable<Errors = Builtin>>() {}

    same_errors::<Box<Even>>();
    same_errors::<Option<Vec<Even>>>();
    same_errors::<HashMap<String, Even>>();
    same_errors::<[Even; 2]>();
    same_errors::<Cow<'static, [Even]>>();
    assert!(<Vec<Even> as RuleTable>::RULES.is_empty());
}

#[test]
fn pointers_forward_without_a_segment() {
    let mut value = Even(3);
    let odd_box = Box::new(Even(3));
    let odd_rc = Rc::new(Even(3));
    let odd_arc = Arc::new(Even(3));
    let even_box = Box::new(Even(2));
    let even_arc = Arc::new(Even(2));

    let boxed = odd_box.validate().expect_err("odd");
    let rc = odd_rc.validate().expect_err("odd");
    let arc = odd_arc.validate().expect_err("odd");
    let borrowed = fail_fast(&&Even(3)).expect_err("odd");
    let unique = fail_fast(&&mut value).expect_err("odd");
    let cow = Cow::Owned::<Even>(Even(3)).validate().expect_err("odd");
    let all = odd_box.validate_all().expect_err("odd");

    for error in [boxed, rc, arc, borrowed, unique, cow] {
        assert_eq!(error.kind(), ErrorKind::Range);
        assert!(error.path().is_empty());
    }

    assert_eq!(all.len(), 1);
    assert!(even_box.validate().is_ok());
    assert!(even_arc.validate_all().is_ok());
    assert!(Cow::Borrowed(&Even(2)).validate().is_ok());
}

#[test]
fn option_validates_some_and_passes_none() {
    let none: Option<Even> = None;

    assert!(none.validate().is_ok());
    assert!(none.validate_all().is_ok());
    assert!(Some(Even(2)).validate().is_ok());
    assert!(Some(Even(2)).validate_all().is_ok());
    assert!(Some(Even(1)).validate().is_err());
    assert_eq!(Some(Even(1)).validate_all().expect_err("odd").len(), 1);
}

#[test]
fn sequences_report_the_index_of_the_first_failure() {
    let vec = evens(&[2, 4, 3, 5]);
    let deque: VecDeque<Even> = vec.iter().cloned().collect();
    let set: BTreeSet<Even> = vec.iter().cloned().collect();
    let array = [Even(2), Even(3)];

    assert_eq!(path(&vec.validate().expect_err("odd")), [Segment::Index(2)]);
    assert_eq!(
        path(&vec[..].validate().expect_err("odd")),
        [Segment::Index(2)]
    );
    assert_eq!(
        path(&deque.validate().expect_err("odd")),
        [Segment::Index(2)]
    );
    assert_eq!(
        path(&array.validate().expect_err("odd")),
        [Segment::Index(1)]
    );
    assert_eq!(path(&set.validate().expect_err("odd")), [Segment::Index(1)]);
}

#[test]
fn sequences_collect_every_failure_in_order() {
    let vec = evens(&[1, 2, 3, 4, 5]);
    let array = [Even(1), Even(2), Even(3)];
    let indexes = |values: &[usize]| -> Vec<Vec<Segment>> {
        values.iter().map(|i| vec![Segment::Index(*i)]).collect()
    };

    assert_eq!(
        paths(&vec.validate_all().expect_err("odd")),
        indexes(&[0, 2, 4])
    );
    assert_eq!(
        paths(&array.validate_all().expect_err("odd")),
        indexes(&[0, 2])
    );
    assert!(evens(&[2, 4]).validate_all().is_ok());
    assert!(Vec::<Even>::new().validate().is_ok());
}

#[test]
fn nesting_prefixes_outer_segments_first() {
    let nested = vec![evens(&[2]), evens(&[2, 3])];
    let optional = Some(Box::new(nested));

    let first = optional.validate().expect_err("odd");
    let all = optional.validate_all().expect_err("odd");

    assert_eq!(path(&first), [Segment::Index(1), Segment::Index(1)]);
    assert_eq!(paths(&all), [vec![Segment::Index(1), Segment::Index(1)]]);
}

#[test]
fn maps_report_the_key_of_failing_values() {
    let btree: BTreeMap<String, Even> = [("web", 2), ("api", 3), ("db", 5)]
        .into_iter()
        .map(|(name, n)| (name.to_owned(), Even(n)))
        .collect();
    let hash: HashMap<u16, Even> = [(1, Even(2)), (80, Even(3))].into_iter().collect();

    let first = btree.validate().expect_err("odd");
    let all = btree.validate_all().expect_err("odd");

    assert_eq!(path(&first), [key("api")]);
    assert_eq!(first.path().to_string(), "api");
    assert_eq!(paths(&all), [vec![key("api")], vec![key("db")]]);
    assert_eq!(path(&hash.validate().expect_err("odd")), [key("80")]);
    assert_eq!(
        paths(&hash.validate_all().expect_err("odd")),
        [vec![key("80")]]
    );
}

#[test]
fn maps_pass_without_failures() {
    let map: HashMap<&str, Even> = [("a", Even(2))].into_iter().collect();

    assert!(map.validate().is_ok());
    assert!(map.validate_all().is_ok());
    assert!(BTreeMap::<String, Even>::new().validate_all().is_ok());
}

#[test]
fn maps_inside_sequences_build_the_full_path() {
    let servers: Vec<BTreeMap<&str, Even>> =
        vec![BTreeMap::new(), BTreeMap::from([("web", Even(1))])];

    let error = servers.validate().expect_err("odd");

    assert_eq!(path(&error), [Segment::Index(1), key("web")]);
    assert_eq!(error.path().to_string(), "[1].web");
}

/// Fails when its number is odd, counting every visit.
struct Visited<'a>(u32, &'a Cell<usize>);

impl RuleTable for Visited<'_> {
    type Errors = Builtin;

    const RULES: &'static [RuleEntry<<Builtin as ErrorSet>::Code>] = &[];
}

impl Validate<()> for Visited<'_> {
    fn validate_in(&self, _cx: &()) -> Result<(), ValidationError<Builtin>> {
        self.1.set(self.1.get() + 1);

        if self.0.is_multiple_of(2) {
            return Ok(());
        }

        Err(ValidationError::invalid(ErrorKind::Range, "odd"))
    }

    fn validate_all_in(&self, cx: &()) -> Result<(), ValidationErrors<Builtin>> {
        self.validate_in(cx).map_err(Into::into)
    }
}

#[test]
fn fail_fast_visits_nothing_after_the_first_failure() {
    let visits = Cell::new(0);
    let sequence: Vec<Visited> = [2, 3, 4, 5, 6].map(|n| Visited(n, &visits)).into();
    let map: BTreeMap<u8, Visited> = [(1, 2), (2, 3), (3, 4), (4, 5)]
        .into_iter()
        .map(|(key, n)| (key, Visited(n, &visits)))
        .collect();

    assert!(sequence.validate().is_err());
    assert_eq!(visits.get(), 2);

    visits.set(0);

    assert!(map.validate().is_err());
    assert_eq!(visits.get(), 2);

    visits.set(0);

    assert_eq!(sequence.validate_all().expect_err("odd").len(), 2);
    assert_eq!(visits.get(), 5);
}
