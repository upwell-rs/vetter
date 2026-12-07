//! A passing validation allocates nothing: a counting global allocator watches each walk.

#![cfg(feature = "derive")]
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::sync::Arc;

use vetter::{
    ErrorKind, NoCode, Outcome, Resolve, ResolveError, Validate, ValidateExt, ValidationError,
    Validator,
};

/// The system allocator, counting the allocations made on each thread.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call forwards to `System` unchanged; counting touches only a const-initialised
// thread-local `Cell`, which neither allocates nor unwinds.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));

        // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract, which `System` shares.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System` through this allocator, with this `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));

        // SAFETY: the caller upholds `GlobalAlloc::realloc`'s contract, which `System` shares.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The allocations `run` makes on this thread.
fn allocations(run: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.with(Cell::get);

    run();

    ALLOCATIONS.with(Cell::get) - before
}

/// Never fails to run.
#[derive(Debug)]
struct Never;

impl Display for Never {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("never")
    }
}

impl Error for Never {}

/// Accepts short names.
struct Short;

impl Validator<String> for Short {
    type Error = Never;
    type Code = NoCode;

    fn validate(&self, name: &String) -> Result<(), Outcome<Never>> {
        match name.len() < 16 {
            true => Ok(()),
            false => Err(Outcome::Invalid(ErrorKind::Other)),
        }
    }
}

/// Hands out [`Short`].
struct Cx;

impl Resolve<Short> for Cx {
    fn resolve(&self) -> Result<Short, ResolveError> {
        Ok(Short)
    }
}

/// A leaf exercising every built-in rule and a `with` function.
#[derive(Validate)]
struct Leaf {
    #[validate(length(min = 1, max = 32), one_of("api", "web"), non_empty)]
    name: String,
    #[validate(range(min = 1, max = 65535), one_of(80, 443))]
    port: u16,
    #[validate(with = positive)]
    weight: i32,
}

/// Leaves behind a sequence, a map and an option, plus a context validator.
#[derive(Validate)]
struct Tree {
    #[validate(nested)]
    list: Vec<Leaf>,
    #[validate(nested)]
    map: BTreeMap<String, Leaf>,
    #[validate(nested)]
    maybe: Option<Leaf>,
    #[validate(using = Short)]
    label: String,
}

/// Pointers to leaves and string types behind them, plus a cross-field `schema` check.
#[derive(Validate)]
#[validate(schema = coherent)]
struct Wrapped {
    #[validate(nested)]
    boxed: Box<Leaf>,
    #[validate(nested)]
    shared: Arc<Leaf>,
    #[validate(length(min = 1), one_of("a", "b"))]
    label: Box<str>,
    #[validate(length(min = 1))]
    tag: Arc<str>,
}

/// A `schema` function that accepts everything.
fn coherent(_wrapped: &Wrapped) -> Result<(), ValidationError<WrappedErrors>> {
    Ok(())
}

/// A string checked by a `pattern`, which compiles its regex on first use.
#[cfg(feature = "regex")]
#[derive(Validate)]
struct Slug {
    #[validate(pattern = "^[a-z]+$")]
    slug: String,
}

fn positive(weight: &i32) -> bool {
    *weight > 0
}

fn leaf(name: &str) -> Leaf {
    Leaf {
        name: name.to_owned(),
        port: 443,
        weight: 1,
    }
}

fn wrapped() -> Wrapped {
    Wrapped {
        boxed: Box::new(leaf("api")),
        shared: Arc::new(leaf("web")),
        label: "a".into(),
        tag: "t".into(),
    }
}

fn tree() -> Tree {
    Tree {
        list: vec![leaf("api"), leaf("web")],
        map: BTreeMap::from([("a".to_owned(), leaf("api"))]),
        maybe: Some(leaf("web")),
        label: "root".to_owned(),
    }
}

#[test]
fn passing_validation_does_not_allocate() {
    let tree = tree();
    let leaf = leaf("api");

    assert_eq!(allocations(|| assert!(tree.validate_in(&Cx).is_ok())), 0);
    assert_eq!(
        allocations(|| assert!(tree.validate_all_in(&Cx).is_ok())),
        0
    );
    assert_eq!(allocations(|| assert!(leaf.validate().is_ok())), 0);
}

#[test]
fn pointers_string_types_and_schema_do_not_allocate() {
    let wrapped = wrapped();

    assert_eq!(allocations(|| assert!(wrapped.validate().is_ok())), 0);
    assert_eq!(allocations(|| assert!(wrapped.validate_all().is_ok())), 0);
}

/// The first use of a `pattern` compiles its regex, which allocates once; every later passing
/// check allocates nothing.
#[cfg(feature = "regex")]
#[test]
fn pattern_allocates_only_on_first_use() {
    let slug = Slug {
        slug: "release".to_owned(),
    };

    let first = allocations(|| assert!(slug.validate().is_ok()));
    let second = allocations(|| assert!(slug.validate().is_ok()));
    let collecting = allocations(|| assert!(slug.validate_all().is_ok()));

    assert!(first > 0, "the first use compiles the regex");
    assert_eq!((second, collecting), (0, 0));
}

#[test]
fn the_counter_sees_allocations() {
    let leaf = leaf("nope");

    assert!(allocations(|| assert!(leaf.validate_all().is_err())) > 0);
}

/// Without an async check anywhere, the async walk joins nothing and allocates nothing.
#[cfg(feature = "async")]
#[test]
fn passing_async_validation_without_async_checks_does_not_allocate() {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use vetter::ValidateAsync;

    fn ready<F: Future<Output = bool>>(future: F) -> bool {
        let mut cx = Context::from_waker(Waker::noop());

        matches!(pin!(future).poll(&mut cx), Poll::Ready(true))
    }

    let tree = tree();

    let fast = allocations(|| assert!(ready(async { tree.validate_async_in(&Cx).await.is_ok() })));
    let all = allocations(|| {
        assert!(ready(async {
            tree.validate_all_async_in(&Cx).await.is_ok()
        }));
    });

    assert_eq!((fast, all), (0, 0));
}
