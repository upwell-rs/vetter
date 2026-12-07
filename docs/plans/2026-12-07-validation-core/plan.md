# Validation core: vetter, regex, derive and async

**Branch:** feat/core/validation-core

## Goal

Build the `vetter` workspace from the design doc "Validation system: rough design"
(<https://claude.ai/artifact/Eiq4MmMj5isf29WJQZVHJC>): phases 1, 2, 3 and 5. That is the core
crate (traits, error model, built-in rules, forwarding impls), the `regex` feature, the
`vetter-macros-core` / `vetter-macros` derive with static rule tables, and the `async` feature.
The aquifer `validate` feature, `vetter-upwell` and aquifer schema constraints get their own
plans once this API has settled.

## Acceptance criteria

- `#[derive(Validate)]` on the doc's `Server` and `CreateOrder` examples compiles and validates:
  fail-fast and collect-all, nested `Option`/`Vec`/map paths (`servers.web.port`, `items[3].name`).
- `Result<(), ValidationError<E>>` is pointer-sized, and validation that passes allocates
  nothing (test with a counting global allocator).
- `ValidationError` is `'static + Send + Sync`. Its `Display` and `Debug` never contain the
  validated value; a test feeds a sentinel value through every built-in rule and asserts it is
  absent from both.
- Custom codes are typed: `#[validate(with = f, code = OrderCode::PortReserved)]` reports
  `ErrorKind::Custom(OrderCode::PortReserved)`. Without `code`, the derive generates
  `<Type>Code::<FnName>`. A nested field's codes surface as a wrapper variant
  (`ServerCode::Tls(TlsCode::…)`), and its unavailable causes likewise.
- Each derived type exposes its static rule table through `RuleTable::RULES`.
- Rules work identically on `String`, `&str`, `Cow<str>`, `Box<str>`, `Arc<str>`. The derive
  supports generics and lifetimes (`struct Req<'a> { name: &'a str }`).
- `using = V` adds `C: Resolve<V>` to the impl, so validating with `()` fails to compile.
  `async_using` exists only with the `async` feature.
- Each `#[validate]` misuse has a trybuild compile-fail case with a spanned diagnostic.
- `just check` passes: fmt, clippy `-D warnings`, nextest, the feature matrix (none, `derive`,
  `regex`, `async`), doctests, rustdoc, `cargo deny`, packaging and the MSRV (1.91) build.

## Approach

The public contract is already written as a compiling skeleton (T1, done by the lead), so the
wave-1 tasks build against fixed signatures in parallel. Each implementer works in its own copy
of the worktree, because a half-written file would otherwise break the others' builds. The lead
merges the disjoint files back and runs the gates. Wave 2 (the derive) starts once wave 1 is
merged.

Decisions that refine or correct the doc. They are settled here, so implementers don't revisit them:

1. **`RuleTable` holds `type Errors` and `const RULES`, and `Validate<C>: RuleTable`.** The doc
   put `Errors` on `Validate<C>`. Then a parent's generated code enum couldn't name a nested
   type's codes without naming `C`.
2. **`Rule::kind(&self)` instead of `const KIND`.** A `with = f, code = X` rule carries its code
   per instance, so a const can't express it.
3. **`Outcome<E, C = NoCode>`.** The doc's `Outcome<E>` referred to a `Self::Code` it didn't have.
   `AsyncValidator` gets the same `Error` and `Code` associated types as `Validator`.
4. **Nested codes use generated wrapper variants** (user decision). The parent's `<Type>Code`
   gets one variant per nested field wrapping `<<Child as RuleTable>::Errors as ErrorSet>::Code`.
   The same goes for `<Type>Unavailable`. Conversion goes through `ValidationError::map_errors`.
5. **Map keys are copied on failure only** (user decision): `Segment::Key(Box<str>)` comes
   through `PathKey`, implemented for string types, integers, `char` and `bool`.
6. **Validator failures are typed per field.** A `using` field's unavailable variant wraps
   `Cause<V::Error>`, which is `Unresolved(ResolveError)` or `Failed(E)`. `ResolveError` boxes
   the DI container's source error: the one boxed cause, since the core can't name the
   container.
7. **The error stores copies of the entry's static parts** (kind, rule id, constraint), not a
   `&'static RuleEntry`. A reference can't survive `map_errors`, which changes the code type.
8. **Constraints are built in const context.** Stable Rust has no const trait methods, so each
   built-in rule has inherent `const fn` constructors, generated per primitive with
   `macro_rules!`, that compute its `Constraint`. `Rule::constraint` returns the stored copy.
9. **String length counts `char`s** (`Len for str`), with no allocation.
10. **`derive(Code)` implements `Clone, Copy, PartialEq, Eq, Hash, Debug` and `Code` itself**
    for a fieldless enum, matching the doc's bare `#[derive(vetter::Code)]` example.
11. **Structs only in phase 3.** Named and tuple structs are supported; enums and unions get a
    spanned "not supported yet" error.
12. **No serde feature for now; it may be added later.** Until then, error bodies on the wire
    are built by the integration that owns them (`vetter-upwell`) from the public accessors
    `kind()`, `path()` and `constraint()`. An additive `serde` feature can follow once there is a
    concrete consumer, and once the stable-wire-code question below is settled. Error types are hand-written, without thiserror. Approved
    dependencies: syn, quote, proc-macro2, `regex` (feature-only) and `trybuild` (dev).

13. **Async validation order** (user decision after the async-order experiment, write-up in
    `async-order-experiment.md` beside this plan). Sync rules run once over the whole value
    first. Fail-fast stops there on any sync failure, so no async work starts. Otherwise async
    checks run joined (concurrently), each only for a field or element whose own sync rules
    passed. That per-field guarantee is the documented contract; "all sync before any async" is
    not. Fail-fast returns the first async failure to finish and cancels the rest. Collect-all
    orders errors by position. A nested field (collection or struct) is a field like any other:
    in collect-all, when its own rules fail, its inner sync errors are still reported but nothing
    inside it gets an async check. Concurrency: vetter itself allows 64 async calls in flight per
    validation call, with nothing for a context to implement. A second entry point takes a
    number or the caller's own permit source (for example a runtime semaphore shared across
    requests). No `Concurrency` bound on contexts (user decision; a trait with a default const
    still needs an impl per context without specialization, and a global static couples
    unrelated requests). Joining allocates on the async path only; the sync path stays
    allocation-free.
14. **`io::Error` conversion** (T2): invalid input maps to `InvalidInput`, and `Unavailable` to
    `Other`, because a validator that couldn't run says nothing about the input.

PR split, for when the owner asks for commits: a GitHub stack of
(1) scaffold and error model (T1, T2), (2) measures, rules and forwarding (T4, T5, T6),
(3) macros (T3, T7), (4) async (T8). Each part must pass `just check` on its own.
15. **syn 3, hand-written parser** (user decision after the darling evaluation, write-up in
    `macro-parser-evaluation.md` beside this plan). darling 0.24 cut parser code by 7% but added
    ~1.5 s to the macro crates' clean build (5 → 10 crates), parsed slower, and weakened 3 of
    18 compile-fail diagnostics, so the parser stays hand-written. The workspace moves to syn 3
    now (no code change, same build time). `vetter-macros-core` exposes syn types, so aquifer's
    derive must move to syn 3 before it can call it.

## Rules check

- Rust skill / CLAUDE.md: tests in sibling `tests.rs`. Every task's tests go in
  `<module>/tests.rs` or `tests/`.
- Typed errors, no `anyhow`: hand-written `Display`/`Error` impls (T2).
- Never print values: T2's sentinel test and T4's rule tests enforce it.
- No new dependencies beyond those approved: briefs forbid editing `Cargo.toml`. The lead owns
  the manifests.
- Features only add API: the `async` and `regex` modules are cfg-gated at their declaration in
  `lib.rs` / `rule.rs`, already in place.
- Generated code never contains `cfg`: optional output is gated by vetter's features through
  `__private` macros such as `if_async!` (D6, review row R11); the macro crates have no `async`
  feature.
- One `use` per module and blank lines after blocks: rust-core style, checked by the review.
- PR size 500–1000 code lines: covered by the four-PR stack above.

## Files to touch

- `Cargo.toml`, `crates/*/Cargo.toml`, `justfile`, `.github/workflows/ci.yaml`, `deny.toml`,
  `CLAUDE.md`, `AGENTS.md` (T1, done)
- `src/lib.rs`, `src/validate.rs`, `src/validator.rs`, `src/resolve.rs`, `src/rule.rs`,
  `src/rule/definition.rs`, `src/measure.rs`, `src/error.rs` (T1 contract, done)
- `src/error/**` except `path_key.rs` (T2)
- `crates/vetter-macros-core/src/**` parsing (T3), expansion (T7)
- `src/measure/**`, `src/rule/{range,length,one_of,non_empty,custom}.rs` + their tests (T4)
- `src/forward.rs`, `src/forward/**`, `src/error/path_key.rs` (T5)
- `src/rule/pattern.rs` (T6)
- `src/asynchronous.rs`, `src/asynchronous/**` (T8)
- `src/__private.rs`, `crates/vetter-macros/src/lib.rs`, `tests/**` (T7)

## Open questions

- From the doc, for the owner, none blocking: stable numeric wire codes for `ErrorKind`; `Valid<T>` proof wrapper; whether
  a field can skip an unavailable validator.
- aquifer (and upwell) are on syn 2; aquifer must move to syn 3 before its derive can call
  `vetter-macros-core` (owner, in the aquifer integration plan).
- Release setup (release-plz, release-flow `version` job): left out of CI until the first release.
- Reserve the `vetter` name on crates.io before announcing (owner).

## Tasks

- [x] **T1 — Workspace scaffold and public contract** (lead) — workspace, tooling copied from
  aquifer, every public trait and type of the doc as a compiling skeleton.
- [x] **T2 — Error model** (never print values; typed errors) — files: `src/error/**` except
  `path_key.rs`. `Display` for `ErrorKind` (lowercase phrases: "length out of bounds"),
  `Constraint` (`between 1 and 65535`, `at most 64 characters`, `one of [a, b]`,
  `matching /re/`), `Segment`, and `Path` (`server.tls.port`, `items[3].name`; an identifier
  key joins with `.` inside a path, others show as `["…"]`). `Display`, `Debug` and `Error` for `ValidationError`: the message is
  `<path>: <kind> (<constraint>)`, and `source()` is the unavailable cause. The same for
  `ValidationErrors`, one line per error. Also `From<ValidationError<E>> for std::io::Error`
  (`InvalidInput`) and `ValidationErrors::first()`. Tests in `src/error/tests.rs` (split into
  `tests/` submodules if large): pointer-size assert, `Send + Sync + 'static` assert, display
  forms, `map_errors`, the path order through `at`, the io conversion. Done when: tests pass and
  `cargo clippy --workspace --all-targets --all-features -- -D warnings` is clean.
- [x] **T3 — Attribute model and parser** (proc macros keep user spans) — files:
  `crates/vetter-macros-core/src/**`. Parse a `syn::DeriveInput` into a model: container
  options `crate = path` and `schema = path` (repeatable), and per-field rules `range(min, max)`
  (expressions), `length(min, max, equal)`, `one_of(lit, …)`, `non_empty`, `pattern = "lit"`,
  `with = path` plus optional `code = path`, `using = Type`, `async_using = Type` (feature
  `async`, else a spanned error naming the feature), and `nested`. Several `#[validate]`
  attributes and several rules per attribute are allowed. Reject unknown keys, duplicates,
  empty `range()`/`length()`, `nested` combined with value rules on the same attribute, and
  enums or unions, each with a spanned `syn::Error`; errors are combined, not first-only.
  Expose `pub fn parse_validate(input: &syn::DeriveInput) -> syn::Result<model::Container>`, and
  `parse_code(input) -> syn::Result<model::CodeEnum>` (fieldless enums only). No codegen. Unit
  tests on token input in `tests.rs` files. Done when: tests pass, clippy clean.
- [x] **T4 — Measures and built-in rules** (owned and borrowed alike) — files:
  `src/measure/**`, `src/rule/{range,length,one_of,non_empty,custom}.rs`, their tests. `Len` for
  `str` (chars), `String`, `[T]`, `[T; N]`, `Vec`, `VecDeque`, `HashMap`, `BTreeMap`, `HashSet`,
  `BTreeSet`, forwarded through `&T`, `&mut T`, `Box`, `Rc`, `Arc`, `Cow`. `Compare<B>` for
  every primitive number with `B = Self`, for `str`/`String` against `&'static str`, and for
  `char` and `bool`, forwarded the same way. Rules: `Range<B>`, `Length`, `OneOf<A>`
  (`&'static [A]` plus `Literals`), `NonEmpty`, and `Custom<T: ?Sized, C>` (a `fn(&T) -> bool`,
  an `ErrorKind<C>` and the rule id, with constraint `Opaque`). Each has inherent `const fn`
  constructors that store their `Constraint` (per primitive via `macro_rules!` where it needs
  a widening cast), and implements `Rule<T>` for every `T: Compare<…>` / `Len`. `NonEmpty`
  reports `ErrorKind::Length` with `Length { min: Some(1), max: None }`. NaN fails every range.
  Done when: tests cover each rule on `String`, `&str`, `Cow<str>`, `Box<str>`, `Arc<str>`,
  plus numeric edges; clippy clean.
- [x] **T5 — Forwarding impls and path keys** — files: `src/forward.rs` (becomes a non-leaf
  module), `src/forward/**`, `src/error/path_key.rs`. `RuleTable` + `Validate<C>` for
  `&T`, `&mut T`, `Box<T>`, `Rc<T>`, `Arc<T>`, `Cow<'_, T>`, `Option<T>` (`None` passes),
  `[T]`, `[T; N]`, `Vec<T>`, `VecDeque<T>`, `BTreeSet<T>` (`Index` segments), and
  `HashMap<K, V>`, `BTreeMap<K, V>` where `K: PathKey` (`Key` segments). Each reuses the inner
  type's `Errors` and `RULES`. Fail-fast stops at the first element; collect-all walks them all.
  `PathKey` for `str`, `String`, `Box<str>`, `Arc<str>`, `Rc<str>`, `Cow<str>`, `&T`, all
  integers, `char`, `bool`. Tests use a hand-written `Validate` fixture. Done when: tests pass,
  including paths like `[3]` and `.web`; clippy clean.
- [x] **T6 — `pattern` rule** (feature `regex`) — tier: junior — files: `src/rule/pattern.rs`,
  `src/rule/pattern/tests.rs`. `Pattern { source: &'static str, regex: &'static LazyLock<Regex> }`
  with `const fn new(source, regex)`, `Rule<T>` for `T: AsRef<str> + ?Sized`, kind
  `ErrorKind::Pattern`, constraint `Constraint::Pattern(source)`. Done when: tests on `String`,
  `&str`, `Cow<str>` pass with `--features regex`, and `cargo clippy --workspace --all-targets
  --features regex -- -D warnings` is clean.
- [x] **T8 — Async validation** (no runtime, native AFIT) — files: `src/asynchronous.rs`
  (becomes a non-leaf module), `src/asynchronous/**`. Keep the trait signatures in the
  skeleton; add `Send`/`Sync` bounds only where the compiler requires them. Forward
  `ValidateAsync` through the same wrappers as T5, with the same path segments; sync rules run
  first. Tests drive futures with a tiny hand-written `block_on` (std `Waker::noop`) in the test
  module, so no runtime dependency. Done when: `--features async` tests pass and clippy is clean
  with and without the feature. (Its sequential forwarding was replaced by T9's joins.)
- [x] **T7 — Derive codegen** — tier: senior (generated error sets for generics and lifetimes,
  wrapper-variant composition and `Resolve` bounds stay open design) — depends on: T2–T6, T8 —
  files: `crates/vetter-macros-core/src/**` (expansion modules), `crates/vetter-macros/src/lib.rs`,
  `src/__private.rs`, `tests/**`. Expand T3's model into `RuleTable` (`<Type>Errors` marker,
  `<Type>Code`, `<Type>Unavailable` only when needed, else `vetter::Builtin`), `Validate<C>`
  (rule consts, direct calls, `C: Resolve<V>` bounds, schema fns, `Option` fields apply rules
  to `Some` only), `ValidateAsync<C>` under the macro crate's `async` feature, and
  `derive(Code)`. Done when: integration tests in `tests/` for the doc's `Server` and
  `CreateOrder`, generics and lifetimes, nested paths, and the zero-allocation success test all
  pass, trybuild cases in `tests/ui/` pass, and `just check` passes.
- [x] **T9 — Async strategy: sync once, then gated join** — tier: senior (limiter API and safe
  join design; landed as split trait `AsyncChecks`, safe joins, and a built-in
  `Limit` of 64 per call with `Permits` / `Unbounded` overrides) — depends on: T7, T8 — files: `src/asynchronous/**`, `src/__private.rs` (async
  helpers), `crates/vetter-macros-core/src/expand/asynchronous.rs`, async tests in `tests/`.
  Implements decision 13: an async-only walk on `ValidateAsync` (or a split trait), a safe join
  without new dependencies, the context limiter, and derive codegen through `ordered()`.
  Done when: tests show that sync-invalid input starts no async call in fail-fast mode, that
  collect-all is complete and ordered by position, that a limiter caps calls in flight across
  nested collections, that futures are `Send`, and that sync validation still allocates nothing;
  `just check` passes.
- [ ] **Review** — `workflow:review` passes on the whole change
