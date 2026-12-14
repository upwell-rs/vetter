# One violations walk, on established async crates

**Branch:** feat/core/violations

## Goal

The derive emits one walk instead of two. `Validate` gets a required `violations_in` that walks
every rule in declaration order and hands each violation to a sink, which may stop the walk;
`validate_in` (stop at the first) and `validate_all_in` (collect every one) become provided
methods over it. Callers get lazy, early-stopping access to violations (the first N, a count,
a filter) without collecting.

The async side stops hand-rolling its machinery: the joins and per-element wakers move onto
`futures-util`, the concurrency limit onto `async-lock`, and a new async walk yields violations
as they finish.

This is a breaking change to `Validate` (0.2.0). `dyn Validate` is not a goal.

### Why a sink and not an `Iterator`

The first idea was `violations_in` returning `impl Iterator` (a combinator chain, or a generated
state machine). Both break on recursive types, which validate fine today
(`struct Node { #[validate(nested)] children: Vec<Node> }`), probed in a scratch crate:

| Design | Recursive type |
|---|---|
| `impl Iterator` (chain or state machine) | `E0275: overflow evaluating the requirement impl Iterator == _`; a named state machine is an infinitely sized type. Needs a `Box` per nested value, so it allocates on the success path |
| sink as `impl FnMut` | `reached the recursion limit while instantiating`: each level wraps the sink in a new closure type |
| sink as `&mut dyn FnMut` | compiles; one virtual call per violation, none on success |

The `&mut dyn FnMut` sink keeps both of vetter's promises: static dispatch for every rule and
no allocation on success. The dynamic call happens only when a violation is reported. T2 measures
it against today's walks and against the iterator designs before anything changes.

## Acceptance criteria

- `async` uses `futures-util` (no default features, `alloc`) and `async-lock` (no default
  features); `slots.rs`, the `First`/`All` joins and the hand-written semaphore are gone, and the
  public async API (`Limit`, `Unbounded`, `Permits`, `DEFAULT_ASYNC_LIMIT`, `ValidateAsync`,
  `AsyncChecks`, `AsyncValidator`, `SyncPassed`) is unchanged.
- `deny.toml` bans `futures`, `futures-executor`, `tokio` and `async-trait`; CLAUDE.md and
  AGENTS.md say why.
- A divan benchmark suite (`benches/`, `just bench`) covers valid, fail-fast and collect-all
  inputs, flat and nested, sync and async.
- The spike's numbers are recorded in `docs/plans/2026-12-08-violations-walk/spike.md`, and the
  user has accepted the chosen design before T3 starts.
- `Validate::violations_in(&self, cx, sink) -> ControlFlow<()>` is the one required method;
  `validate_in` and `validate_all_in` are provided over it and return exactly what they return
  today (same errors, same order, same paths).
- The derive emits one sync walk. A field's `using` validators still run only when its value
  rules passed.
- A recursive type (`Vec<Self>`, `Option<Box<Self>>`) derives `Validate` and validates.
- Passing sync validation still allocates nothing (`tests/allocation.rs`).
- An async walk yields violations in completion order; `validate_all_async_in` returns them in
  declaration order, as today.
- Every gate in `just check` passes on every PR of the stack.
- Every PR targets `release/violations-walk`; nothing lands on `master` until the owner
  squash-merges the release branch.

## Approach

All of it lands on the release branch **`release/violations-walk`**, cut from `master` at
`475b0f4` and pushed when T1's PR is opened. The PRs target it, never `master`. Three PRs in one
GitHub stack whose trunk is that branch (`gh stack init --base release/violations-walk`), bottom
first:

1. **`refactor/async/established-crates`** (T1): swap the async machinery. No public API change,
   no macro change: `__private::{first2, all2}` keep their names and signatures and become thin
   wrappers over `futures_util::future::{try_join, join}`, so generated code is untouched.
   Title: `refactor(async): build the joins and the limit on futures-util and async-lock`.
2. **`feat/core/violations`** (T2–T4): benches and the spike, then the trait change and the
   single derived walk. Title: `feat(core)!: derive one violations walk that validate_in and
   validate_all_in are built on`.
3. **`feat/async/violations-stream`** (T5): the async walk in completion order. Title:
   `feat(async): yield async violations as they finish`.

### The sync walk (T3)

```rust
/// Where a walk reports its violations; `Break` stops the walk.
pub type Sink<'a, E> = dyn FnMut(ValidationError<E>) -> ControlFlow<()> + 'a;

pub trait Validate<C: ?Sized = ()>: RuleTable {
    fn violations_in(&self, cx: &C, sink: &mut Sink<'_, Self::Errors>) -> ControlFlow<()>;

    fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> { /* first */ }
    fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> { /* all */ }
}
```

- `validate_in`: a sink that stores the violation and breaks. `validate_all_in`: a sink that
  pushes and continues. Both are documented as not meant to be overridden.
- `ValidateExt` gains `violations(&self, sink)` with `&()`, like `validate`/`validate_all`.
- Generated code reports with `sink(error)?;` (`ControlFlow` implements `Try`). A nested field
  passes `&mut |e| sink(e.map_errors(code, unavailable).at(Segment::Field(name)))`.
- Per field: `let mut failed = false;`, set when a value rule fails; the `using` validators run
  only `if !failed`. This keeps today's collect-all gating and is a no-op for fail-fast, which has
  already stopped.
- Forward impls: pointers and `Option` delegate; sequences and maps loop with
  `try_for_each`, wrapping the sink with `e.at(segment)`. `forward::walk::{first, all}` collapse
  into one helper.
- `checks.rs`'s `Walk` gains a `Visit` mode (`report` emits `#sink(#error)?;`). The sync derive
  uses only `Visit`; the async expansion keeps `First`/`All` until T5.

### The async walk (T5)

`violations_async_in(&self, cx, permits) -> impl Stream<Item = ValidationError<E>> + Send`
(`futures_core::Stream`, re-exported by `futures-util`). It runs the sync phase as
`ordered_all` does today (sync rules first, field by field; async checks only for fields whose
own checks passed), then pushes the async units into a `FuturesUnordered` and yields each
unit's violations as the unit finishes. Each unit carries its declaration index;
`validate_all_async_in` collects `(index, errors)` and stable-sorts by index, which reproduces
today's order. `validate_async_in` stays a fail-fast walk (sync fail-fast, then the first async
failure), equal to the stream's first item.

### Compatibility

- Hand-written `Validate` impls must implement `violations_in` instead of the two methods. The
  crate docs (`src/lib.rs`, "Implementing `Validate` by hand") carry the migration. The
  changelog is generated from the `!` title; never edit it.
- Version: nothing sets it by hand. *Release* on `release/violations-walk` with `pre: pre`
  publishes `0.2.0-pre.N` (the `!` commit makes it 0.2.0) whenever the owner wants a pre-release.
  The stable 0.2.0 comes from squash-merging the release branch into `master`, which
  release-flow's `publish` turns into `chore: release v0.2.0`. The owner does both.

## Rules check

- CLAUDE.md, features only add API: `async = ["dep:futures-util", "dep:async-lock"]` adds
  dependencies only; no signature changes under any feature combination.
- CLAUDE.md, core synchronous and runtime-agnostic: `futures-util` and `async-lock` need no
  runtime; `tokio` stays banned.
- CLAUDE.md, generated code never contains `cfg`: the derive changes emit none; async output
  stays inside `__private::if_async!`.
- CLAUDE.md, never print values: sinks receive errors that already hold no values; no new
  `Display`/`Debug`.
- CLAUDE.md, generated code names vetter through `#krate`, keeps user spans, and uses
  `Span::mixed_site()` locals (`local("__sink")`).
- CLAUDE.md, tests in a sibling `tests.rs`; integration tests in `tests/`; compile-fail cases
  in `tests/ui/` with updated `.stderr`.
- CLAUDE.md, files around 400 lines split; non-leaf modules hold only `mod` and re-exports.
- Rust skill, ask before any dependency: `futures-util`, `async-lock` and `divan` (dev) were
  approved on 2026-12-08; `cargo deny check` must pass.
- Rust skill, no `unsafe`: none needed.
- pr-size.md: each PR's code-line count goes in its body; T1 is mostly deletion.
- github-stacks.md: the three PRs form one `gh stack` on `release/violations-walk`, registered
  with `--base` and verified.
- CLAUDE.md, while a release branch is open PRs target it: every PR's base is
  `release/violations-walk`; the release branch reaches `master` by squash merge only.
- CLAUDE.md, never merge: the owner merges.
- Commits through `mise exec -- git`.

## Files to touch

- `Cargo.toml` (workspace deps `futures-util`, `async-lock`, `divan`; the `async` feature;
  `[[bench]]` entries)
- `deny.toml`, `CLAUDE.md`, `AGENTS.md`, `justfile` (`bench` recipe)
- `src/asynchronous/{join.rs,slots.rs,limit.rs,forward.rs,traits.rs,mod.rs}`,
  `src/asynchronous/limit/tests.rs`, `src/asynchronous/tests/*`
- `src/__private/asynchronous.rs`
- `src/validate.rs`, `src/forward/{walk,sequences,maps,option,pointers}.rs`,
  `src/forward/tests.rs`, `src/lib.rs`, `README.md`
- `crates/vetter-macros-core/src/expand/{validate.rs,checks.rs,asynchronous.rs}`
- `benches/{validate.rs,spike.rs}`
- `tests/recursive.rs` (new), `tests/allocation.rs`, `tests/concurrency/*`, `tests/ui/*.stderr`
  where spans move
- `docs/plans/2026-12-08-violations-walk/spike.md`

## Open questions

None. Settled by the user on 2026-12-08:

- **event-listener without `std`:** if its `no_std` backend is weaker than today's semaphore
  (fairness, wakeups, the concurrency tests), enable `async-lock`'s `std` feature, which adds
  `parking`. T1 checks and reports which it chose.
- **The spike:** the user sees the T2 numbers whatever they are; the lead reports them and
  waits for the user's go before T3.

## Tasks

- [x] **T1 — Async machinery on futures-util and async-lock** (features only add API; no
  runtime; no `cfg` in generated code) — branch: `refactor/async/established-crates`; files:
  `Cargo.toml`, `deny.toml`, `CLAUDE.md`, `AGENTS.md`, `src/asynchronous/*`,
  `src/__private/asynchronous.rs`; reuse: `futures_util::stream::{FuturesUnordered,
  FuturesOrdered}`, `futures_util::future::{try_join, join}`, `async_lock::Semaphore`.
  - Dependencies: `futures-util = { version = "0.3.34", default-features = false,
    features = ["alloc"] }`, `async-lock = { version = "3.5", default-features = false }`,
    both workspace deps, optional in vetter; `async = ["dep:futures-util", "dep:async-lock"]`.
  - `First` (fail-fast over a collection): `FuturesUnordered`, return the first `Err`, drop the
    rest. `All` (collect-all): `FuturesOrdered`, so errors stay in position order. Delete
    `slots.rs`. `first2`/`all2` keep their names and signatures over `try_join`/`join`.
  - `Limit` wraps `async_lock::Semaphore` plus its `NonZeroUsize` size (for `Debug`); `Limit::new`
    stays `const fn`; `Permits::permit` returns the semaphore guard. `Unbounded` unchanged.
  - `limit/tests.rs`: keep the tests of observable behaviour (never more than N at once, a shared
    limit counts across validations, unbounded never waits, default size, threads contending);
    drop those of removed internals (ticket order, waker-under-lock) and list them in the report.
  - `deny.toml`: ban `futures`, `futures-executor`, `tokio`, `async-trait` (comment: no runtime,
    no facade). CLAUDE.md and AGENTS.md (kept identical): replace "no `futures`" with "no runtime
    and no `futures` facade: `futures-util` and `async-lock` only, without default features".
  - Report the event-listener `no_std` finding (see Open questions).
  - Done when: `just check` passes; `tests/concurrency*` and `tests/allocation.rs` pass
    unchanged; `cargo tree -p vetter -e normal --all-features` shows exactly the eight new crates
    named in the plan (`futures-util`, `futures-core`, `futures-task`, `slab`,
    `pin-project-lite`, `async-lock`, `event-listener`, `event-listener-strategy`).
- [x] **T2 — Benchmarks and the walk spike** (divan, dev only) — branch: `feat/core/violations`;
  depends on: T1; files: `Cargo.toml` (`divan` dev-dep, `[[bench]] name = "validate"` and
  `"spike"`, `harness = false`, `required-features = ["derive", "async"]`), `justfile`
  (`bench: cargo bench --all-features`), `benches/validate.rs`, `benches/spike.rs`,
  `docs/plans/2026-12-08-violations-walk/spike.md`; reuse: the fixtures of `tests/server.rs`
  (flat) and `tests/order.rs` (nested `Vec`).
  - `benches/validate.rs` (permanent): `validate`/`validate_all` and their async forms (driven by
    a `Waker::noop` `block_on`) on valid, one-failure and many-failure inputs, flat and nested.
  - `benches/spike.rs` (removed in T4): for the same fixtures, hand-written walks of five
    designs: today's derive output (`cargo expand` of the fixture), `&mut dyn FnMut` sink,
    `impl FnMut` sink, combinator-chain `impl Iterator`, hand-written state-machine `Iterator`;
    each measured as first-violation and collect-all.
  - `spike.md`: the table of results (median, with divan's output attached), the recursive-type
    compile results from the Goal section reproduced in `benches/spike.rs` as a commented-out
    case, and a one-line verdict against the 10% threshold.
  - Done when: `just bench` runs both suites; `spike.md` is written; the lead has shown it to
    the user and recorded the decision in it.
- [x] **T3 — `violations_in` and the single derived walk** (no `cfg`; spans; never print values;
  file size) — branch: `feat/core/violations`; depends on: T2 and the user's decision; files:
  `src/validate.rs`, `src/forward/*.rs`, `src/forward/tests.rs`, `src/lib.rs`, `README.md`,
  `src/asynchronous/tests/{mod,forward}.rs`,
  `crates/vetter-macros-core/src/expand/{validate.rs,checks.rs}`, `tests/recursive.rs`,
  `tests/ui/*.stderr`; reuse: `checks.rs`'s `own_checks`, `nested_check`, `schema_checks`,
  `report`, `unwrap_optional`.
  - Implement the trait, `Sink`, the provided methods and `ValidateExt::violations` as in
    Approach. Migrate every hand-written impl (forward impls, test impls) to `violations_in`.
  - `expand/validate.rs` emits only `violations_in`, from one `steps(Walk::Visit)`.
  - `tests/recursive.rs`: `Node { children: Vec<Node> }` and `List { next: Option<Box<List>> }`;
    valid, fail-fast and collect-all with the expected paths. A test that a sink returning
    `Break` after two violations sees exactly two.
  - Docs: the trait docs, "Implementing `Validate` by hand" with a before/after, README.
  - Done when: `just check` passes; every existing test passes without changes to its expected
    errors; `tests/allocation.rs` still reports zero allocations; `tests/recursive.rs` passes.
- [x] **T4 — Bench the result and drop the spike** — tier: junior; branch:
  `feat/core/violations`; depends on: T3; files: `benches/spike.rs` (delete), `Cargo.toml`
  (its `[[bench]]`), `spike.md` (append); done when: `just bench` runs `validate` alone, and
  `spike.md` gains the before (T2) and after (T3) numbers of `benches/validate.rs`.
- [x] **T5 — Async violations in completion order** (no runtime; `Send` futures; no `cfg`) —
  tier: senior, because it reshapes `ordered_all` and the `AsyncChecks` trait; branch:
  `feat/async/violations-stream`; depends on: T4; files: `src/asynchronous/{traits,forward}.rs`,
  `crates/vetter-macros-core/src/expand/{asynchronous.rs,checks.rs}`, `tests/concurrency/*`,
  `src/lib.rs`; reuse: `ordered_all`'s two phases, `FuturesUnordered`.
  - `violations_async_in` as in Approach, yielding `futures_core::Stream`; every async unit tags
    its declaration index; `validate_all_async_in` = collect, stable-sort by index.
  - Drop `Walk::First`/`Walk::All` if nothing uses them any more.
  - Tests: a fixture whose second field's validator finishes before the first's yields the
    second's violation first from the stream, while `validate_all_async_in` returns declaration
    order; fail-fast returns the first to finish, as today.
  - Done when: `just check` passes; `tests/concurrency*` pass; the new ordering tests pass; the
    async benches in `benches/validate.rs` run.
- [x] **Review** — `workflow:review-gate` passes on each PR of the stack before it is pushed

## Deviations

- **T2 runs beside T1, on its own branch.** The spike needs nothing from T1, so T2 was built in
  the worktree `.claude/worktrees/feat+core+violations` (branch `feat/core/violations`, cut from
  `master`) at the same time as T1, against today's async machinery. When the work is committed,
  `feat/core/violations` is restacked onto `refactor/async/established-crates`, and the async
  benches are rerun on T1's crates. Its `spike.md` lives in that worktree's copy of this
  directory.
- **T1 is a hybrid: no `async-lock`** (the user's choice, 2026-12-08). With
  `async_lock::Semaphore` (even with `std`), a newly polled check takes a free permit ahead of
  one already waiting. Fail-fast under `Limit::new(4)` then started 66 checks instead of 4, so
  validator calls whose result can no longer matter still run. vetter keeps its own FIFO `Limit`
  (`limit.rs` and its tests unchanged), and only the joins move to `futures-util`. Its
  `FuturesUnordered` makes the future re-poll itself after a poll budget (fail-fast: 44
  top-level polls instead of 2). That costs CPU only, so the concurrency and join tests now
  assert bounds and behaviour instead of exact poll counts. The acceptance criterion naming
  `async-lock` is superseded by this.
- **Size-scaling benchmarks** (the user asked for them before weighing the swap):
  `benches/scaling.rs` (T2's branch) runs xsmall, small, medium, large and extreme sizes (1 to
  10 000 elements), for async and sync. It is run against today's machinery, the full swap and
  the hybrid, with results in `scaling.md` beside `spike.md`.
- **T1 is now: order fixed, then the full swap** (the user's choice, 2026-12-08, after the scaling
  benchmarks; T3 waits until T1 is settled). The three-way medians are in the scratchpad
  (`variants/time-median3.md`). The full swap and the hybrid are 25–85% slower than today on
  valid and fail-fast input, and both start 66–87 checks instead of 4 on the nested fail-fast
  test. The cause is `FuturesUnordered::poll_next` (futures-util 0.3.34 `stream/futures_unordered/mod.rs:556`):
  after two children wake themselves it stops the pass early, so nested sets ask for permits
  interleaved instead of in declaration order. The user wants `futures-util` and `async-lock`
  both (not to own the concurrency), with that order problem solved. T1 goes to a senior
  implementer with those targets.
- **T1 is dropped: vetter keeps its own joins and FIFO `Limit`** (the user's choice,
  2026-12-08). The ordered full swap could not meet either target. Every join built on
  `futures-util` was slower on valid and fail-fast input: +17% to +84% without glue, +62% to
  +183% with the ordering glue. The glue also lost the collect-all gain. `async-lock` still broke
  permit order in nested shapes: fail-fast at `k02` under `Limit(1)` started 76 checks against
  our 3, with 1 170 to 1 631 start-order inversions at limits 1 to 4. No dependency is added;
  `deny.toml` and CLAUDE.md stay as on `master`. T1's last diff and every variant are kept as
  patches in the scratchpad (`variants/*.patch`). The acceptance criteria about
  `futures-util`/`async-lock` and the narrowed ban are void. T1 is ticked as settled, not built.
- **The stack is now two PRs:** `feat/core/violations` (T2–T4) and
  `feat/async/violations-stream` (T5), both on `release/violations-walk`. This plan moved to
  `feat/core/violations`, the bottom branch, and `refactor/async/established-crates` was removed.
- **T2 decision:** the user picked the `&mut dyn FnMut` sink after the spike. T3 starts now that
  T1 is settled, as the user asked.
- **Benches kept:** `benches/scaling.rs` (async, 1 to 10 000 elements) stays as a permanent
  suite. T4 also removes `benches/scaling_sync.rs`, which compares against the spike's
  hand-written sink and becomes moot once the derive is that sink.
- **T5 builds its stream on vetter's own joins.** Which `Stream` trait it exposes
  (`futures-core`, +1 crate, or vetter's own `poll_next` trait) is open for the user, before T5.
- **Correction: the derive does not support recursive types, before or after this change.** The
  Goal says recursive types "validate fine today". That holds only for hand-written impls: the
  derive rejects a `nested` field of the type's own type ("not supported yet",
  `expand/error_set/nested.rs`, `tests/ui/recursive_nested.stderr`), because a derived error set
  would contain itself. The sink still matters: with it, hand-written recursive impls keep
  working (an `impl Iterator` design would have broken them), and the walk would not block
  derive support later. `tests/recursive.rs` therefore uses hand-written impls of `Node` and
  `List`. The acceptance criterion "a recursive type derives `Validate`" is replaced by "a
  hand-written recursive type validates". Derive support for recursion is a separate design
  question about error sets, out of scope here.
- **T3 touched `src/asynchronous/forward.rs`.** Its collect-all walk called the removed
  `walk::all`; it now uses `walk::each` with a pushing sink. T5 reworks this file anyway.
- **No version is assumed.** Where this plan says "0.2.0", read "the next release". release-plz
  decides the version from the `!` commit, as a minor or a major bump. Docs, the README and
  rustdoc name no future version (review finding F9, the user's call).
- **T5's `Stream` is `futures_core::Stream`** (the user, 2026-12-08). `futures-core` is added
  as a dependency of the `async` feature only. The `futures` facade stays banned in `deny.toml`.
  The joins and the FIFO `Limit` stay vetter's own.
- **The review gate runs per PR.** PR 1 (T2–T4) passed on 2026-12-08: fixed 24 · deferred 0 ·
  rejected 1 (divan's dev-only transitive deps). **Review** is ticked after T5's gate.
- **Bench layout (2026-12-08).** `benches/validate.rs` and `benches/scaling.rs` became the shared
  suites `benches/suites/{validate,scaling}.rs`, included by the targets `timing`, `alloc` and
  `overview`. "`benches/scaling.rs` stays" now means the scaling suite in all three targets.
- **T5, as built (2026-12-08).** `ValidateAsync::violations_async_in(&self, cx, permits) -> impl
  Stream + Send` over a new provided `AsyncChecks::check_each_async_in`; its default yields
  `check_all_async_in`'s result at the end, so hand-written impls compile unchanged. The derive
  and the forwarding impls stream each check as it finishes, through vetter's own `Merge` and
  `Slots` (permits still asked for in position order). `pin-project-lite` (already approved) pins
  the merges without `Box` or `unsafe`. `expand/asynchronous.rs` became a directory module.
  **Departure:** `validate_all_async_in` still runs on the ordered `All`/`all2` join, not on
  collect-and-sort over the stream, because removing them would delete the join's order and
  wakeup tests and change a derive token assertion, which the brief forbade without asking.
  Taken to the user.
- **One async collect-all walk (the user, 2026-12-08).** `validate_all_async_in` collects the
  stream and stable-sorts by position; `All`/`all2` go. Their order and wakeup tests are ported
  to the stream's `Merge`/`Slots`, not dropped; the derive token assertion is updated. Re-bench.
- **T5 single walk, as built.** Every unit takes a position from one counter in declaration
  order, depth-first; `stream::collected` stable-sorts `(usize, error)` by it, so
  `validate_all_async_in` keeps `validate_all_in`'s order. `check_each_async_in(cx, permits,
  first) -> (stream, next)` is `#[doc(hidden)]`; `check_all_async_in` stays required. `All` and
  `all2` are gone; `Walk::All` stays (the generated collecting setup pushes through it). The
  join's `All` tests are ported to `collected`/`Merge`, and the derive assertion now checks
  `check_each_async_in (… , __position)`. **Found on the way:** `all2`, an `async fn` nesting
  `both`, made the collect-all future 117 200 B for `Server` (4 888 B for `CreateOrder`); now
  1 112 B and 568 B. `validate_all_async` dropped from 7–11 µs to 0.15–4.6 µs. `first2` uses
  the same `async fn` chain, so fail-fast could grow the same way with many async fields; that
  is left for a follow-up.
- **PR size.** T5 is +1 132 / −488 code lines, about 330 of each being the move of
  `expand/asynchronous.rs` into a directory module.
- **Bench tooling (the user, 2026-12-08).** On `feat/core/violations` (uncommitted): bench targets
  `timing` (system allocator), `alloc` (`divan::AllocProfiler`) and `overview` (both suites, all
  metrics), sharing `benches/suites/`; recipes `bench [target]`, `bench-save`, `bench-diff`
  (POSIX sh + awk, never Python); then `profile` (samply), `bench-counters` (perf stat) and
  `llvm-lines`, with samply, cargo-llvm-lines and shellcheck pinned in `mise.toml`. Future sizes
  per async walk, with a guard test, go on this branch after T5's review, because T5 changes
  them (117 KB to 1 KB). T5's `benches/validate.rs` edit (the `violations_async` bench) moves into
  `benches/suites/validate.rs` when this branch is rebased.
- **T5 stays one PR (the user, 2026-12-08).** The move of `expand/asynchronous.rs` into a
  directory module is not split out. Its ~330 moved lines aren't held strictly against the size
  guide, and the PR body notes the count with and without the move.
- **PR 3: fail-fast future size (the user, 2026-12-08).** The T5 bug review measured the
  fail-fast future (`first2`, an `async fn` over `both`) at 301 KB for its probe struct and
  127 MB for a 13-field one. This was already in 0.1.0. A third PR in the stack rebuilds `first2`
  as a plain struct, like `Merge`, and adds the future-size report and guard tests for every
  async walk. No 0.1.x patch.
- **Async output order (the user, 2026-12-08), replacing "collect-all sorts to declaration
  order".** Sync violations come first and in order, because every sync rule runs before any
  async check starts. Async checks run concurrently behind `&impl Permits` (`Limit`, `Unbounded`
  or the user's own), and their violations come in completion order, from both the stream and
  `validate_all_async_in`. Declaration order is opt-in, through a separate sorted method, so
  positions stay internal. The stream's G10 tie-breaking (sorted batches, stop after each yield)
  is reverted, which also clears N3 (fail-fast changed) and N4 (sort per violation). Kept: permits
  requested in position order, and G9's poll savings. Breaking for `validate_all_async_in`, under
  the series' `!`.
- **Async output order as built.** "Sync violations first" did not hold by itself: a check that
  finishes on its first poll came out before a later field's sync violation. Each item's key now
  marks sync or async (position × 2, + 1 for a check; the item type and generated code are
  unchanged); `violations_async_in` wraps the walk in `SyncFirst`, which holds async items back
  until the walk first waits or ends, and `collected` inserts first-pass sync violations ahead of
  async ones. The opt-in methods are `validate_all_async_sorted_in` and
  `validate_all_async_sorted_limited_in`. `Slots` is HEAD's loop again (fail-fast unchanged);
  `Unordered` drains each woken stream and hands items out in wake order. A nested type with a
  hand-written `check_all_async_in` counts as one async check, so its sync violations come when it
  finishes (documented). Validator polls equal HEAD's in every measured case; scaling collect-all
  is 1.04× valid at 10k (was 2.7×).
- **Correction to "as built".** Validator polls equal HEAD's only when no sync violation follows
  a pending async unit in the same struct; otherwise one extra poll per such check on the first
  pass (n=1000: 1130 / 3006 against 1066 / 2004). Under review as F5.
- **Sync units first in each struct's merge tree (F5, the user).** The derive merges a struct's
  own-rule and schema units ahead of its async checks and nested walks (positions unchanged).
  Nested walks stay with the checks: they can wait, and they take permits when first polled.
  No validator is re-polled without a wakeup on the first pass (pinned by
  `tests/concurrency/polls.rs`). `collected` holds early async violations in a side list and
  appends them at the first wait: linear.
- **PR 3 as built (fail-fast future size).** `__private::first2` keeps its name and returns a
  plain `First2` struct (pin-project-lite, `Option` sides dropped in place, a `PinnedDrop` that
  keeps the old drop order); `both` is gone and the derive's tokens are unchanged. The `Option`
  forwarding impl had the same doubling (`async move { match … c.await }`) and now uses an
  `Optional` future. `tests/future_size.rs` measures every async walk's future by type and
  asserts linear bounds; `just future-sizes` prints the report. The 14-field fixture's
  `validate_async_in` future went from 848 MB to 3 KB. Also in scope: `collected`/`sorted` held
  the walk twice (an `async fn` taking it by value, then `pin!`), so collect-all futures were
  about 2× the stream's; they are now plain `Collected`/`Sorted` futures at the stream's size
  plus at most 256 B, guarded by `collecting_walks_hold_their_stream_once`.
- **Stack numbering (2026-12-08).** PR 1 was split at its commit seam to fit the size guide, so
  the stack is #15 (sync walk), #16 (bench targets and tooling), #18 (async stream), then the
  fail-fast future size. "PR 3" above means that fourth PR.
