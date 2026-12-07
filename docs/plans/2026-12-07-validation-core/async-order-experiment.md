# Async validation ordering: experiment and recommendation

Date: 2026-12-07. Scope: `ValidateAsync` ordering in `vetter` (plan decision 13). Nothing here
ships. The harness lives in this disposable copy at `examples/async_order/`.

**Reproduce:** from this directory, `cargo run --release --example async_order --features async`.
It prints every table in Appendix A as Markdown. All numbers in this document come from that
output. The headline tables below are rows copied from it by script, not retyped.

## What was measured, and how

Fixtures are hand-written, in the shape the derive (T7) would generate:

- `Order<I>` (the `CreateOrder` stand-in) has sync rules `customer` length 1..=16, `name` length
  1..=64 and `qty >= 1`, an async "customer exists" check on `customer`, and nested `items: I`.
- `LineItem` has sync rules `sku` length 1..=12 and `qty >= 1`, and an async "SKU exists" check on
  `sku`. A `lookup` flag turns the check off per item, for the mixed scenario.
- `I` is `Vec<LineItem>`, or `Vec<Vec<LineItem>>` for the deep scenarios.
- The fake `AsyncValidator` counts calls and records which key it saw. Each call is a leaf future
  that returns `Pending` K times before it resolves (K=1 unless the scenario says otherwise). It
  can be down for a key (`Unavailable(Down)`), can not know a key (`Invalid`), and it "misbehaves"
  on keys that are empty or longer than 64 bytes by answering `Unavailable(Rejected)` instead of
  a verdict.
- A counting `#[global_allocator]` counts allocations and reallocations while the validation future
  runs.
- `block_on` uses `Waker::noop` and counts top-level polls. That count is the latency proxy:
  sequential strategies pay the sum of the K values, joins pay the max.
- A determinism check reruns every case under 16 jittered latency schedules. Each call gets 0..=3
  extra polls from a hash of its key and a seed. The check then compares the errors, and their
  order, with the uniform run.

Every counter is bumped at the leaves: a sync rule predicate, a validator call, a leaf poll. The
numbers therefore don't depend on how a strategy is written. Self-checks in the harness assert
three things. Every valid input checks every key exactly once under every strategy. No key is
checked twice in one run. Every completed call was also started.

Definitions:

- **Wasted async calls, fail-fast**: calls made on a request that fails whatever they return,
  because a sync rule somewhere fails or another key's async check fails. This is an oracle
  measure. When the request fails only asynchronously, no strategy can reach 0 without knowing
  the future. The sequential strategies' 5 in the "unknown SKUs at 3 and 7" row is that floor.
- **Wasted async calls, collect-all**: calls on a value that already failed its own field's sync
  rules. Their result can't change that field's verdict.
- **Calls that saw a value failing its own field's sync rules**: the per-field guarantee. In
  these fixtures, only the "malformed keys" scenario has such values.

## Strategies

| # | Name | Order | Where |
|---|---|---|---|
| 1 | PerElement | Each struct runs its own sync rules, then its own async checks, then its nested values. Today's `ValidateAsync`, and plan decision 13. | `strategies/per_element.rs` (crate's existing `Vec` forwarding) |
| 2 | SyncThenAsync | Full sync `Validate` pass first. If it passes, an async-only walk runs async checks without re-running sync rules. Collect-all gates the whole walk: any sync error means no async call. | `strategies/two_phase.rs` (`ValidateAsyncOnly`) |
| 3 | SyncThenAsync joined | As 2, but siblings are joined (`try_join2`/`join2`) and collection elements go through a hand-rolled slab join. Measured unbounded and with a per-collection bound of 4. | `strategies/joined.rs`, `exec.rs` |
| 4 | AsyncFirst | Async-only walk, then the sync pass (naive baseline). | `strategies/async_first.rs` |
| 5a | PerFieldGated, sequential | Fields in declaration order. A field's async check runs right after that field's own sync rules, and only if they passed. No ordering against other fields or elements. | `strategies/per_field.rs` |
| 5b | PerFieldGated, joined | 5a's per-field chains, with every field chain and element joined (unbounded). | `strategies/per_field_joined.rs` |
| 6 | Unordered, joined | No gating. 3's joined async walk and the sync pass run side by side, async polled first. | `strategies/unordered.rs` |

Field order matters for 1 and 5. `customer` (async) is declared before `name` and `qty`, and
`sku` (async) before `qty`.

## Headline results

### Latency (top-level polls; lower is better)

**Top-level polls until completion (fail-fast)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=10 | 12 | 12 | 2 | 4 | 12 | 12 | 2 | 2 |
| valid, N=1000 | 1002 | 1002 | 2 | 251 | 1002 | 1002 | 2 | 2 |
| expensive async (K=20), valid, N=10 | 221 | 221 | 21 | 61 | 221 | 221 | 21 | 21 |
| expensive async (K=20), last malformed, N=10 | 201 | 1 | 1 | 1 | 221 | 221 | 1 | 1 |
| deep Vec<Vec<_>> 10x10, valid | 102 | 102 | 2 | 10 | 102 | 102 | 2 | 2 |


**Top-level polls until completion (collect-all)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| expensive async (K=20), valid, N=10 | 221 | 221 | 21 | 61 | 221 | 221 | 21 | 21 |
| expensive async (K=20), last malformed, N=10 | 201 | 1 | 1 | 1 | 221 | 221 | 21 | 21 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 11 | 1 | 1 | 1 | 12 | 12 | 2 | 2 |


### Wasted work

**Wasted async calls (fail-fast)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| last malformed (items[9].qty=0), N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| last malformed (items[999].qty=0), N=1000 | 1000 | 0 | 0 | 0 | 1001 | 1001 | 1001 | 1001 |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 11 | 1 | 1 | 11 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 3 | 0 | 0 | 0 | 5 | 3 | 3 | 5 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 100 | 0 | 0 | 0 | 101 | 101 | 101 | 101 |
| validator down for items[0], N=10 | 1 | 1 | 10 | 4 | 1 | 1 | 10 | 10 |
| unknown SKUs at items[3] and items[7], N=10 | 5 | 5 | 11 | 8 | 5 | 5 | 11 | 11 |


**Async validator calls (fail-fast)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| last malformed (items[9].qty=0), N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 (0 done) | 11 (0 done) |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 11 | 1 | 1 (0 done) | 11 (0 done) |
| unknown SKUs at items[3] and items[7], N=10 | 5 | 5 | 11 (5 done) | 8 (5 done) | 5 | 5 | 11 (5 done) | 11 (5 done) |


In the joined columns, `(0 done)` means the calls were started, polled once and cancelled when the
sync error completed in the same poll. With a real client, the first poll is usually where the
request goes out, so a started call costs real work. That last point is an assumption: the
harness can't measure it.

Collect-all wasted calls were 0 for every strategy except 4 and 6, and only in the malformed-keys
scenario:

**Wasted async calls (collect-all)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 2 |


### The per-field guarantee

**Async calls that saw a value failing its own field's sync rules (fail-fast)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 2 |


**Async calls that saw a value failing its own field's sync rules (collect-all)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 2 |


What breaking it does to the result (from Appendix A, "full error lists"):

- AsyncFirst, fail-fast, returns `customer: validator unavailable [backend rejected the key]`.
  Every other strategy returns `customer: length out of bounds`. An invalid-input error turns into
  an unavailable one, which decision 14 maps to `io::ErrorKind::Other` rather than `InvalidInput`.
- AsyncFirst and Unordered, collect-all, return 4 errors for 2 bad fields: each field's
  `length out of bounds` plus a `validator unavailable [backend rejected the key]`.

### Completeness of collect-all

**Errors returned (collect-all)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| items[1].qty=0 and unknown SKU at items[3], N=10 | 2: `items[1].qty: value out of range`, ... | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 2: `items[3].sku: invalid value`, ... | 2: `items[1].qty: value out of range`, ... | 2: `items[1].qty: value out of range`, ... | 2: `items[1].qty: value out of range`, ... |


Strategies 2 and 3 drop the unknown-SKU finding because their collect-all gate skips every async
check once any sync rule failed. Strategies 1, 5a, 5b and 6 report both errors (4 does too, async
error first).

### Cost of concurrency

**Heap allocations (fail-fast)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1000 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| deep Vec<Vec<_>> 10x10, valid | 0 | 0 | 11 | 11 | 0 | 0 | 11 | 11 |


**Most validator calls in flight at once (fail-fast)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1000 | 1 | 1 | 1001 | 5 | 1 | 1 | 1001 | 1001 |
| deep Vec<Vec<_>> 10x10, valid | 1 | 1 | 101 | 17 | 1 | 1 | 101 | 101 |


**Deterministic under latency jitter (fail-fast)**

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| unknown SKUs at items[3] and items[7], N=10 | yes | yes | **NO**, 5/16: `items[7].sku: invalid value` | **NO**, 1/16: `items[7].sku: invalid value` | yes | yes | **NO**, 5/16: `items[7].sku: invalid value` | **NO**, 5/16: `items[7].sku: invalid value` |


Collect-all stayed deterministic under all 16 schedules for every strategy, because the joins merge
errors by position rather than by completion. Fail-fast joins return whichever error completes
first.

### Sync rule evaluations

Collect-all evaluates every rule exactly once under every strategy: 23 for N=10, 2003 for N=1000,
203 for the 10x10 deep input (Appendix A). The two-phase strategies use a separate async-only walk,
so they don't run sync rules twice, which was decision 13's worry. Fail-fast counts differ only
where an async error stops a walk early.

## What each strategy guarantees and costs

| # | Guarantees (measured over these scenarios) | Costs (measured) |
|---|---|---|
| 1 PerElement | Per-field guarantee holds. No async call on a struct whose own rules failed. | Fail-fast still makes async calls before a later element's sync error: 10 for last-of-10, 1000 for last-of-1000, 100 for deep [9][9]. Latency is the sum (221 at K=20, N=10). |
| 2 SyncThenAsync | No async call at all on a sync-invalid request (0 wasted fail-fast in every sync-invalid scenario). Sync rules run once. | Latency is the sum, same as 1 on valid input. Collect-all gate drops async findings on partly-invalid requests (1 error instead of 2). Needs a new async-only method. |
| 3 Joined | All of 2's guarantees. Latency is the max: 21 instead of 221 at K=20, N=10, and 2 instead of 1002 at N=1000. | One allocation per collection join (1 for N=1000, 11 for 10x10). Unbounded fan-out: 1001 calls in flight for N=1000, 101 for 10x10. The bound is per collection and compounds: bound 4 gave 17 in flight on 10x10. Fail-fast error differs under jitter (5/16 schedules unbounded, 1/16 bounded). Fail-fast starts more doomed calls when the failure is async (11 vs 5). Needs a join primitive with an `unsafe` pin projection (or one `Box::pin` per element; not measured). |
| 4 AsyncFirst | None. | Sends malformed keys to the backend (1 fail-fast, 2 collect-all). Turns invalid-input errors into unavailable ones. Wastes every call on sync-invalid requests (11 for last-of-10). |
| 5a PerFieldGated seq | Per-field guarantee (0). Collect-all is complete (checks `items[1].sku` even though `items[1].qty` failed). | Fail-fast wastes slightly more than 1 (11 vs 10 for last-of-10), because a field's async check runs before later fields' sync rules. Latency is the sum. Same trait shape as today. |
| 5b PerFieldGated joined | Per-field guarantee (0). Complete collect-all. Latency is the max. Same trait shape as today, plus a limit. | Fail-fast on a sync-invalid request starts every call whose own field passed, then cancels them in the first poll: 11 started and 0 completed for last-of-10, 1001 and 0 for last-of-1000. Collect-all on a partly-invalid request pays full async latency (21 vs 1 at K=20). Same fan-out, allocation and fail-fast nondeterminism as 3. |
| 6 Unordered | None beyond 5b's latency. | Every 4 problem plus 5b's fan-out: 11 calls started on top-level-malformed requests, and the misbehaving-backend errors above. |

## API change each would need

Today:

```rust
pub trait ValidateAsync<C: ?Sized = ()>: Validate<C> {
    fn validate_async_in(&self, cx: &C)
        -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send;
    fn validate_all_async_in(&self, cx: &C)
        -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send;
}
```

- **1 PerElement, 5a PerFieldGated (seq):** none. Only the generated bodies differ. `ValidatePerField`
  in the harness has exactly today's signature.
- **2 SyncThenAsync:** an async-only walk that nested types and collections forward to. The
  harness compiled it as a separate trait, and the public entry points became free functions.
  The same methods could instead be added to `ValidateAsync` (then implemented by every forwarding
  impl and the derive).

  ```rust
  pub trait ValidateAsyncOnly<C: ?Sized = ()>: Validate<C> {
      /// Async checks of `self` and everything nested, without sync rules.
      fn validate_async_only_in(&self, cx: &C)
          -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send;
      fn validate_all_async_only_in(&self, cx: &C)
          -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send;
  }

  pub async fn validate<T: ValidateAsyncOnly<C> + ?Sized, C: ?Sized>(value: &T, cx: &C)
      -> Result<(), ValidationError<T::Errors>>
  {
      value.validate_in(cx)?;
      value.validate_async_only_in(cx).await
  }
  ```

  Making `validate_async_in` a provided method with this body would need `Self: Sync` and
  `C: Sync` for the default future to be `Send`. That variant was not compiled.
- **3 joined, 5b joined:** as 2 (for 3) or as today (for 5b), plus a concurrency limit. The
  harness passes `limit: Limit` (`Unbounded | Bounded(NonZeroUsize)`) as an extra argument.
  Alternatives that keep today's signatures, none of them tried here: a limit the context
  provides (`C: Concurrency`), a crate-wide default, or a per-field attribute. vetter also needs
  a runtime-free join in `__private`, with a small `unsafe` structural-pinning projection
  (`exec::join`), and a two-way or k-way join for siblings.
- **4 AsyncFirst, 6 Unordered:** driver functions over 2's or 3's walk. No new trait.

A practical snag the harness hit: a closure that builds per-element futures inside a `Send`
async trait method fails with rustc's "implementation of `FnOnce` is not general enough". The
workaround is a named function that returns `impl ExactSizeIterator<Item = impl Future + Send> +
Send` (see `fail_fast_checks` in `strategies/joined.rs`). Forwarding impls and generated code
will need the same pattern.

## What derive codegen would need to emit

- **1 PerElement (today's plan for T7):** per struct, all direct-field sync rules (fail-fast or
  collecting), then each `async_using` field's check if they passed, then each `nested` field's
  `validate_async_in` / `validate_all_async_in` with the field segment.
- **2 SyncThenAsync:** `Validate` as today, plus `validate_async_only_in` / `validate_all_async_only_in`
  that call only the async checks and the nested fields' async-only methods. `validate_async_in`
  becomes "sync pass, then the async-only walk".
- **3 joined:** as 2, but the async-only methods put the struct's async checks and nested
  async-only futures into one k-way join, emitted as nested `try_join2`/`join2` or through a
  `__private` join macro. Collections use the slab join.
- **5a PerFieldGated seq:** one chain per field, in declaration order:
  `gated(field_sync_rules, field_async_check)`. Sync-only fields emit just their rules. Nested
  fields call the nested method. Same trait methods as today.
- **5b PerFieldGated joined:** 5a's chains as separate futures, joined. Collect-all merges per
  field and index order. Fail-fast returns the first chain to fail.
- **4, 6:** no new codegen beyond 2's or 3's walk.

## Recommendation

Weighing latency, wasted work, the per-field guarantee and API simplicity:

1. **Make the per-field guarantee the contract, not "all sync before any async".** It is what
   stops misbehaving backends from rewriting the error report. AsyncFirst and Unordered broke it
   and returned `validator unavailable` errors in place of `length out of bounds`. Strategies 1,
   2, 3, 5a and 5b all hold it.
2. **Fail-fast: strategy 3, a sync pass and then a joined async-only walk.** It is the only
   option measured at both 0 wasted calls on sync-invalid requests and join latency on valid
   ones: 21 vs 221 polls at K=20, and 2 vs 1002 at N=1000. 5b matches the latency, but on a
   sync-invalid request it starts every async call whose own field passed before the sync error
   cancels them: 1001 started on the last-of-1000 input. 1 and 5a don't start those calls up
   front, but they still make one per element before reaching the bad one (1000 and 1001
   respectively) and pay the summed latency.
3. **Collect-all: strategy 5b, per-field gated chains joined.** Collect-all exists for complete
   reports (forms, config reloads). The gate in 2/3 dropped a real async finding in the measured
   case. 5b reports it, keeps the per-field guarantee (0 calls on bad values), and keeps join
   latency. Its cost is the async calls on the well-formed fields of a partly-invalid request:
   21 polls instead of 1 at K=20.
4. **API:** the combination keeps both entry points' signatures. `ValidateAsync` gains one
   async-only fail-fast method for nested forwarding (or a split trait, the user's call), and
   vetter gains a private join. If API simplicity outweighs fail-fast waste, 5b alone needs no
   new method. The price is the started-then-cancelled calls in the fail-fast table.

The concurrency defaults are not settled by this data. See the next section.

## Choices that are still the user's

- **Concurrency on by default?** Measured: on is roughly N times faster on valid input (2 vs 1002
  polls at N=1000). It costs one allocation per collection (0 to 1 for N=1000, 0 to 11 for
  10x10), and fail-fast errors under async failures depend on timing (5/16 schedules returned
  `items[7]` instead of `items[3]`). Sequential keeps 0 allocations and a deterministic first
  error.
- **Unbounded joins?** Measured: unbounded put 1001 calls in flight for N=1000 and 101 for 10x10.
  A per-collection bound of 4 kept N=1000 at 5 in flight (customer plus 4) but compounded to 17
  on 10x10. It cost latency: 251 polls vs 2 at N=1000, 61 vs 21 at K=20. A true global bound
  would need a shared limiter in the context. Not implemented here.
- **Where the limit lives:** an argument (signature change), the context type, or a crate
  default.
- **Collect-all policy:** complete (5b, more async calls) or gated (2/3, fewer calls, missing
  async findings when any sync rule fails).
- **Fail-fast determinism:** accept "first to complete" or pay to wait for lower indices first.
  Waiting was not implemented, so its latency cost is unmeasured.
- **Trait shape for the async-only walk:** an extra method on `ValidateAsync` or a split trait.

## Limits of this experiment

- Polls are a proxy for latency on one thread with a no-op waker and busy polling. There is no
  real I/O, so wall-clock time and real backend behaviour were not measured.
- `exec::join` re-polls every pending child each round instead of tracking per-child wakers. Here
  that cost nothing extra: leaf polls are equal across strategies on valid input. With real wakers
  and large N it would be O(N) per wake. A `FuturesUnordered`-style ready queue was not built.
- One fixture shape and one field order were tested. Results for 1, 5a and 5b depend on where
  async fields sit relative to sync-only ones.
- Bounded joins were measured for 3 only. 5b and 6 ran unbounded.
- The wasted-call metric for fail-fast is an oracle. It counts calls that no strategy could have
  known were doomed when the failure is purely async.


---

# Appendix A: every measured table

Copied unchanged from the harness output (headings demoted by one level).

Generated by `cargo run --release --example async_order --features async`. Bounded join width 4; jitter seeds 1..=16. Every number below is a count from a deterministic run under uniform latency; the jittered runs feed only the determinism table.

### Wasted work

#### Wasted async calls

fail-fast: calls made although the request fails whatever they return (a sync rule somewhere fails, or another key's async check fails). Collect-all: calls on a value that already failed its own field's sync rules, whose result cannot change that field's verdict. A cost, not a correctness violation.

##### Wasted async calls (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| valid, N=1000 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| first malformed (items[0].qty=0), N=10 | 1 | 0 | 0 | 0 | 11 | 2 | 2 | 11 |
| last malformed (items[9].qty=0), N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| last malformed (items[999].qty=0), N=1000 | 1000 | 0 | 0 | 0 | 1001 | 1001 | 1001 | 1001 |
| every other malformed (odd qty=0), N=10 | 2 | 0 | 0 | 0 | 11 | 3 | 3 | 11 |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 11 | 1 | 1 | 11 |
| validator down for items[0], N=10 | 1 | 1 | 10 | 4 | 1 | 1 | 10 | 10 |
| slow validator (K=5), valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| slow validator (K=5), last malformed, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| expensive async (K=20), valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| expensive async (K=20), last malformed, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 3 | 0 | 0 | 0 | 5 | 3 | 3 | 5 |
| deep Vec<Vec<_>> 10x10, valid | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 100 | 0 | 0 | 0 | 101 | 101 | 101 | 101 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 11 |
| unknown SKUs at items[3] and items[7], N=10 | 5 | 5 | 11 | 8 | 5 | 5 | 11 | 11 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 2 | 0 | 0 | 0 | 5 | 3 | 3 | 11 |

##### Wasted async calls (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| valid, N=1000 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| first malformed (items[0].qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| last malformed (items[9].qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| last malformed (items[999].qty=0), N=1000 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| every other malformed (odd qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| validator down for items[0], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| slow validator (K=5), valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| slow validator (K=5), last malformed, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| expensive async (K=20), valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| expensive async (K=20), last malformed, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| deep Vec<Vec<_>> 10x10, valid | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 2 |
| unknown SKUs at items[3] and items[7], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

#### Async calls that saw a value failing its own field's sync rules

calls whose key fails the sync rules of the field it came from (empty or overlong). PerFieldGated is meant to drive this to 0.

##### Async calls that saw a value failing its own field's sync rules (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| valid, N=1000 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| first malformed (items[0].qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| last malformed (items[9].qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| last malformed (items[999].qty=0), N=1000 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| every other malformed (odd qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| validator down for items[0], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| slow validator (K=5), valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| slow validator (K=5), last malformed, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| expensive async (K=20), valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| expensive async (K=20), last malformed, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| deep Vec<Vec<_>> 10x10, valid | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 2 |
| unknown SKUs at items[3] and items[7], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

##### Async calls that saw a value failing its own field's sync rules (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| valid, N=1000 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| first malformed (items[0].qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| last malformed (items[9].qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| last malformed (items[999].qty=0), N=1000 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| every other malformed (odd qty=0), N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| validator down for items[0], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| slow validator (K=5), valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| slow validator (K=5), last malformed, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| expensive async (K=20), valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| expensive async (K=20), last malformed, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| deep Vec<Vec<_>> 10x10, valid | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 2 |
| unknown SKUs at items[3] and items[7], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

### Work

#### Sync rule evaluations

every evaluation of a sync rule predicate.

##### Sync rule evaluations (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| valid, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| valid, N=1000 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 |
| first malformed (items[0].qty=0), N=10 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| last malformed (items[9].qty=0), N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| last malformed (items[999].qty=0), N=1000 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 |
| every other malformed (odd qty=0), N=10 | 7 | 7 | 7 | 7 | 7 | 7 | 7 | 7 |
| top-level malformed (qty=0), items fine, N=10 | 3 | 3 | 3 | 3 | 3 | 3 | 3 | 3 |
| validator down for items[0], N=10 | 5 | 23 | 23 | 23 | 0 | 4 | 23 | 23 |
| slow validator (K=5), valid, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| slow validator (K=5), last malformed, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| expensive async (K=20), valid, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| expensive async (K=20), last malformed, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 15 |
| deep Vec<Vec<_>> 10x10, valid | 203 | 203 | 203 | 203 | 203 | 203 | 203 | 203 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 203 | 203 | 203 | 203 | 203 | 203 | 203 | 203 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 1 | 1 | 1 | 1 | 0 | 1 | 1 | 1 |
| unknown SKUs at items[3] and items[7], N=10 | 11 | 23 | 23 | 23 | 0 | 10 | 23 | 23 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 7 | 7 | 7 | 7 | 0 | 7 | 7 | 7 |

##### Sync rule evaluations (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| valid, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| valid, N=1000 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 |
| first malformed (items[0].qty=0), N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| last malformed (items[9].qty=0), N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| last malformed (items[999].qty=0), N=1000 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 | 2003 |
| every other malformed (odd qty=0), N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| top-level malformed (qty=0), items fine, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| validator down for items[0], N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| slow validator (K=5), valid, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| slow validator (K=5), last malformed, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| expensive async (K=20), valid, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| expensive async (K=20), last malformed, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| deep Vec<Vec<_>> 10x10, valid | 203 | 203 | 203 | 203 | 203 | 203 | 203 | 203 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 203 | 203 | 203 | 203 | 203 | 203 | 203 | 203 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| unknown SKUs at items[3] and items[7], N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 23 | 23 | 23 | 23 | 23 | 23 | 23 | 23 |

#### Async validator calls

calls started; `(c done)` when only c of them completed and the rest were cancelled by a fail-fast join.

##### Async validator calls (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 |
| valid, N=10 | 11 | 11 | 11 | 11 | 11 | 11 | 11 | 11 |
| valid, N=1000 | 1001 | 1001 | 1001 | 1001 | 1001 | 1001 | 1001 | 1001 |
| first malformed (items[0].qty=0), N=10 | 1 | 0 | 0 | 0 | 11 | 2 | 2 (0 done) | 11 (0 done) |
| last malformed (items[9].qty=0), N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 (0 done) | 11 (0 done) |
| last malformed (items[999].qty=0), N=1000 | 1000 | 0 | 0 | 0 | 1001 | 1001 | 1001 (0 done) | 1001 (0 done) |
| every other malformed (odd qty=0), N=10 | 2 | 0 | 0 | 0 | 11 | 3 | 3 (0 done) | 11 (0 done) |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 11 | 1 | 1 (0 done) | 11 (0 done) |
| validator down for items[0], N=10 | 2 | 2 | 11 (2 done) | 5 (2 done) | 2 | 2 | 11 (2 done) | 11 (2 done) |
| slow validator (K=5), valid, N=10 | 11 | 11 | 11 | 11 | 11 | 11 | 11 | 11 |
| slow validator (K=5), last malformed, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 (0 done) | 11 (0 done) |
| expensive async (K=20), valid, N=10 | 11 | 11 | 11 | 11 | 11 | 11 | 11 | 11 |
| expensive async (K=20), last malformed, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 (0 done) | 11 (0 done) |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 3 | 0 | 0 | 0 | 5 | 3 | 3 (0 done) | 5 (0 done) |
| deep Vec<Vec<_>> 10x10, valid | 101 | 101 | 101 | 101 | 101 | 101 | 101 | 101 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 100 | 0 | 0 | 0 | 101 | 101 | 101 (0 done) | 101 (0 done) |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 11 (0 done) |
| unknown SKUs at items[3] and items[7], N=10 | 5 | 5 | 11 (5 done) | 8 (5 done) | 5 | 5 | 11 (5 done) | 11 (5 done) |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 2 | 0 | 0 | 0 | 5 | 3 | 3 (0 done) | 11 (0 done) |

##### Async validator calls (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 |
| valid, N=10 | 11 | 11 | 11 | 11 | 11 | 11 | 11 | 11 |
| valid, N=1000 | 1001 | 1001 | 1001 | 1001 | 1001 | 1001 | 1001 | 1001 |
| first malformed (items[0].qty=0), N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| last malformed (items[9].qty=0), N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| last malformed (items[999].qty=0), N=1000 | 1000 | 0 | 0 | 0 | 1001 | 1001 | 1001 | 1001 |
| every other malformed (odd qty=0), N=10 | 6 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| top-level malformed (qty=0), items fine, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| validator down for items[0], N=10 | 11 | 11 | 11 | 11 | 11 | 11 | 11 | 11 |
| slow validator (K=5), valid, N=10 | 11 | 11 | 11 | 11 | 11 | 11 | 11 | 11 |
| slow validator (K=5), last malformed, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| expensive async (K=20), valid, N=10 | 11 | 11 | 11 | 11 | 11 | 11 | 11 | 11 |
| expensive async (K=20), last malformed, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 5 | 0 | 0 | 0 | 5 | 5 | 5 | 5 |
| deep Vec<Vec<_>> 10x10, valid | 101 | 101 | 101 | 101 | 101 | 101 | 101 | 101 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 100 | 0 | 0 | 0 | 101 | 101 | 101 | 101 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 9 | 0 | 0 | 0 | 11 | 9 | 9 | 11 |
| unknown SKUs at items[3] and items[7], N=10 | 11 | 11 | 11 | 11 | 11 | 11 | 11 | 11 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |

#### Async calls before the first error is known

calls already started when the first failure (sync rule or validator) was observed; `-` when nothing failed.

##### Async calls before the first error is known (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | - | - | - | - | - | - | - | - |
| valid, N=10 | - | - | - | - | - | - | - | - |
| valid, N=1000 | - | - | - | - | - | - | - | - |
| first malformed (items[0].qty=0), N=10 | 1 | 0 | 0 | 0 | 11 | 2 | 2 | 11 |
| last malformed (items[9].qty=0), N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| last malformed (items[999].qty=0), N=1000 | 1000 | 0 | 0 | 0 | 1001 | 1001 | 1001 | 1001 |
| every other malformed (odd qty=0), N=10 | 2 | 0 | 0 | 0 | 11 | 3 | 3 | 11 |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 11 | 1 | 1 | 11 |
| validator down for items[0], N=10 | 2 | 2 | 11 | 5 | 2 | 2 | 11 | 11 |
| slow validator (K=5), valid, N=10 | - | - | - | - | - | - | - | - |
| slow validator (K=5), last malformed, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| expensive async (K=20), valid, N=10 | - | - | - | - | - | - | - | - |
| expensive async (K=20), last malformed, N=10 | 10 | 0 | 0 | 0 | 11 | 11 | 11 | 11 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | - | - | - | - | - | - | - | - |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 3 | 0 | 0 | 0 | 5 | 3 | 3 | 5 |
| deep Vec<Vec<_>> 10x10, valid | - | - | - | - | - | - | - | - |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 100 | 0 | 0 | 0 | 101 | 101 | 101 | 101 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 11 |
| unknown SKUs at items[3] and items[7], N=10 | 5 | 5 | 11 | 8 | 5 | 5 | 11 | 11 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 2 | 0 | 0 | 0 | 5 | 3 | 3 | 11 |

### Latency

#### Top-level polls until completion

latency proxy: each validator call is Pending K times (K=1 unless the scenario says otherwise); sequential strategies pay the sum, joins the max.

##### Top-level polls until completion (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 3 | 3 | 2 | 2 | 3 | 3 | 2 | 2 |
| valid, N=10 | 12 | 12 | 2 | 4 | 12 | 12 | 2 | 2 |
| valid, N=1000 | 1002 | 1002 | 2 | 251 | 1002 | 1002 | 2 | 2 |
| first malformed (items[0].qty=0), N=10 | 2 | 1 | 1 | 1 | 12 | 3 | 1 | 1 |
| last malformed (items[9].qty=0), N=10 | 11 | 1 | 1 | 1 | 12 | 12 | 1 | 1 |
| last malformed (items[999].qty=0), N=1000 | 1001 | 1 | 1 | 1 | 1002 | 1002 | 1 | 1 |
| every other malformed (odd qty=0), N=10 | 3 | 1 | 1 | 1 | 12 | 4 | 1 | 1 |
| top-level malformed (qty=0), items fine, N=10 | 1 | 1 | 1 | 1 | 12 | 2 | 1 | 1 |
| validator down for items[0], N=10 | 3 | 3 | 2 | 2 | 3 | 3 | 2 | 2 |
| slow validator (K=5), valid, N=10 | 56 | 56 | 6 | 16 | 56 | 56 | 6 | 6 |
| slow validator (K=5), last malformed, N=10 | 51 | 1 | 1 | 1 | 56 | 56 | 1 | 1 |
| expensive async (K=20), valid, N=10 | 221 | 221 | 21 | 61 | 221 | 221 | 21 | 21 |
| expensive async (K=20), last malformed, N=10 | 201 | 1 | 1 | 1 | 221 | 221 | 1 | 1 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 6 | 6 | 2 | 2 | 6 | 6 | 2 | 2 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 4 | 1 | 1 | 1 | 6 | 4 | 1 | 1 |
| deep Vec<Vec<_>> 10x10, valid | 102 | 102 | 2 | 10 | 102 | 102 | 2 | 2 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 101 | 1 | 1 | 1 | 102 | 102 | 1 | 1 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 1 | 1 | 1 | 1 | 2 | 1 | 1 | 1 |
| unknown SKUs at items[3] and items[7], N=10 | 6 | 6 | 2 | 2 | 6 | 6 | 2 | 2 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 3 | 1 | 1 | 1 | 6 | 4 | 1 | 1 |

##### Top-level polls until completion (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 3 | 3 | 2 | 2 | 3 | 3 | 2 | 2 |
| valid, N=10 | 12 | 12 | 2 | 4 | 12 | 12 | 2 | 2 |
| valid, N=1000 | 1002 | 1002 | 2 | 251 | 1002 | 1002 | 2 | 2 |
| first malformed (items[0].qty=0), N=10 | 11 | 1 | 1 | 1 | 12 | 12 | 2 | 2 |
| last malformed (items[9].qty=0), N=10 | 11 | 1 | 1 | 1 | 12 | 12 | 2 | 2 |
| last malformed (items[999].qty=0), N=1000 | 1001 | 1 | 1 | 1 | 1002 | 1002 | 2 | 2 |
| every other malformed (odd qty=0), N=10 | 7 | 1 | 1 | 1 | 12 | 12 | 2 | 2 |
| top-level malformed (qty=0), items fine, N=10 | 11 | 1 | 1 | 1 | 12 | 12 | 2 | 2 |
| validator down for items[0], N=10 | 12 | 12 | 2 | 4 | 12 | 12 | 2 | 2 |
| slow validator (K=5), valid, N=10 | 56 | 56 | 6 | 16 | 56 | 56 | 6 | 6 |
| slow validator (K=5), last malformed, N=10 | 51 | 1 | 1 | 1 | 56 | 56 | 6 | 6 |
| expensive async (K=20), valid, N=10 | 221 | 221 | 21 | 61 | 221 | 221 | 21 | 21 |
| expensive async (K=20), last malformed, N=10 | 201 | 1 | 1 | 1 | 221 | 221 | 21 | 21 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 6 | 6 | 2 | 2 | 6 | 6 | 2 | 2 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 6 | 1 | 1 | 1 | 6 | 6 | 2 | 2 |
| deep Vec<Vec<_>> 10x10, valid | 102 | 102 | 2 | 10 | 102 | 102 | 2 | 2 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 101 | 1 | 1 | 1 | 102 | 102 | 2 | 2 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 10 | 1 | 1 | 1 | 12 | 10 | 2 | 2 |
| unknown SKUs at items[3] and items[7], N=10 | 12 | 12 | 2 | 4 | 12 | 12 | 2 | 2 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 11 | 1 | 1 | 1 | 12 | 12 | 2 | 2 |

#### Leaf polls

polls of the validators' leaf futures: CPU work, not latency.

##### Leaf polls (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 |
| valid, N=10 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 |
| valid, N=1000 | 2002 | 2002 | 2002 | 2002 | 2002 | 2002 | 2002 | 2002 |
| first malformed (items[0].qty=0), N=10 | 2 | 0 | 0 | 0 | 22 | 4 | 2 | 11 |
| last malformed (items[9].qty=0), N=10 | 20 | 0 | 0 | 0 | 22 | 22 | 11 | 11 |
| last malformed (items[999].qty=0), N=1000 | 2000 | 0 | 0 | 0 | 2002 | 2002 | 1001 | 1001 |
| every other malformed (odd qty=0), N=10 | 4 | 0 | 0 | 0 | 22 | 6 | 3 | 11 |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 22 | 2 | 1 | 11 |
| validator down for items[0], N=10 | 4 | 4 | 13 | 7 | 4 | 4 | 13 | 13 |
| slow validator (K=5), valid, N=10 | 66 | 66 | 66 | 66 | 66 | 66 | 66 | 66 |
| slow validator (K=5), last malformed, N=10 | 60 | 0 | 0 | 0 | 66 | 66 | 11 | 11 |
| expensive async (K=20), valid, N=10 | 231 | 231 | 231 | 231 | 231 | 231 | 231 | 231 |
| expensive async (K=20), last malformed, N=10 | 210 | 0 | 0 | 0 | 231 | 231 | 11 | 11 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 6 | 0 | 0 | 0 | 10 | 6 | 3 | 5 |
| deep Vec<Vec<_>> 10x10, valid | 202 | 202 | 202 | 202 | 202 | 202 | 202 | 202 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 200 | 0 | 0 | 0 | 202 | 202 | 101 | 101 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 11 |
| unknown SKUs at items[3] and items[7], N=10 | 10 | 10 | 16 | 13 | 10 | 10 | 16 | 16 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 4 | 0 | 0 | 0 | 10 | 6 | 3 | 11 |

##### Leaf polls (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 |
| valid, N=10 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 |
| valid, N=1000 | 2002 | 2002 | 2002 | 2002 | 2002 | 2002 | 2002 | 2002 |
| first malformed (items[0].qty=0), N=10 | 20 | 0 | 0 | 0 | 22 | 22 | 22 | 22 |
| last malformed (items[9].qty=0), N=10 | 20 | 0 | 0 | 0 | 22 | 22 | 22 | 22 |
| last malformed (items[999].qty=0), N=1000 | 2000 | 0 | 0 | 0 | 2002 | 2002 | 2002 | 2002 |
| every other malformed (odd qty=0), N=10 | 12 | 0 | 0 | 0 | 22 | 22 | 22 | 22 |
| top-level malformed (qty=0), items fine, N=10 | 20 | 0 | 0 | 0 | 22 | 22 | 22 | 22 |
| validator down for items[0], N=10 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 |
| slow validator (K=5), valid, N=10 | 66 | 66 | 66 | 66 | 66 | 66 | 66 | 66 |
| slow validator (K=5), last malformed, N=10 | 60 | 0 | 0 | 0 | 66 | 66 | 66 | 66 |
| expensive async (K=20), valid, N=10 | 231 | 231 | 231 | 231 | 231 | 231 | 231 | 231 |
| expensive async (K=20), last malformed, N=10 | 210 | 0 | 0 | 0 | 231 | 231 | 231 | 231 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 10 | 0 | 0 | 0 | 10 | 10 | 10 | 10 |
| deep Vec<Vec<_>> 10x10, valid | 202 | 202 | 202 | 202 | 202 | 202 | 202 | 202 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 200 | 0 | 0 | 0 | 202 | 202 | 202 | 202 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 18 | 0 | 0 | 0 | 22 | 18 | 18 | 22 |
| unknown SKUs at items[3] and items[7], N=10 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 20 | 0 | 0 | 0 | 22 | 22 | 22 | 22 |

#### Most validator calls in flight at once

peak concurrency against the backends: what a connection pool would see.

##### Most validator calls in flight at once (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 1 | 1 | 2 | 2 | 1 | 1 | 2 | 2 |
| valid, N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| valid, N=1000 | 1 | 1 | 1001 | 5 | 1 | 1 | 1001 | 1001 |
| first malformed (items[0].qty=0), N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 2 | 11 |
| last malformed (items[9].qty=0), N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| last malformed (items[999].qty=0), N=1000 | 1 | 0 | 0 | 0 | 1 | 1 | 1001 | 1001 |
| every other malformed (odd qty=0), N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 3 | 11 |
| top-level malformed (qty=0), items fine, N=10 | 0 | 0 | 0 | 0 | 1 | 1 | 1 | 11 |
| validator down for items[0], N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| slow validator (K=5), valid, N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| slow validator (K=5), last malformed, N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| expensive async (K=20), valid, N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| expensive async (K=20), last malformed, N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 1 | 1 | 5 | 5 | 1 | 1 | 5 | 5 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 3 | 5 |
| deep Vec<Vec<_>> 10x10, valid | 1 | 1 | 101 | 17 | 1 | 1 | 101 | 101 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 1 | 0 | 0 | 0 | 1 | 1 | 101 | 101 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 11 |
| unknown SKUs at items[3] and items[7], N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 3 | 11 |

##### Most validator calls in flight at once (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 1 | 1 | 2 | 2 | 1 | 1 | 2 | 2 |
| valid, N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| valid, N=1000 | 1 | 1 | 1001 | 5 | 1 | 1 | 1001 | 1001 |
| first malformed (items[0].qty=0), N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| last malformed (items[9].qty=0), N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| last malformed (items[999].qty=0), N=1000 | 1 | 0 | 0 | 0 | 1 | 1 | 1001 | 1001 |
| every other malformed (odd qty=0), N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| top-level malformed (qty=0), items fine, N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| validator down for items[0], N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| slow validator (K=5), valid, N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| slow validator (K=5), last malformed, N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| expensive async (K=20), valid, N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| expensive async (K=20), last malformed, N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 1 | 1 | 5 | 5 | 1 | 1 | 5 | 5 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 5 | 5 |
| deep Vec<Vec<_>> 10x10, valid | 1 | 1 | 101 | 17 | 1 | 1 | 101 | 101 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 1 | 0 | 0 | 0 | 1 | 1 | 101 | 101 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 9 | 11 |
| unknown SKUs at items[3] and items[7], N=10 | 1 | 1 | 11 | 5 | 1 | 1 | 11 | 11 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 1 | 0 | 0 | 0 | 1 | 1 | 11 | 11 |

### Memory

#### Heap allocations

allocations and reallocations while the validation future ran, from the counting global allocator (error construction included).

##### Heap allocations (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| valid, N=10 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| valid, N=1000 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| first malformed (items[0].qty=0), N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 |
| last malformed (items[9].qty=0), N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 |
| last malformed (items[999].qty=0), N=1000 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 |
| every other malformed (odd qty=0), N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 |
| top-level malformed (qty=0), items fine, N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 3 |
| validator down for items[0], N=10 | 2 | 2 | 3 | 3 | 2 | 2 | 3 | 3 |
| slow validator (K=5), valid, N=10 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| slow validator (K=5), last malformed, N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 |
| expensive async (K=20), valid, N=10 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| expensive async (K=20), last malformed, N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 |
| deep Vec<Vec<_>> 10x10, valid | 0 | 0 | 11 | 11 | 0 | 0 | 11 | 11 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 2 | 2 | 2 | 2 | 2 | 2 | 13 | 13 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 3 |
| unknown SKUs at items[3] and items[7], N=10 | 2 | 2 | 3 | 3 | 2 | 2 | 3 | 3 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 |

##### Heap allocations (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| valid, N=10 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| valid, N=1000 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| first malformed (items[0].qty=0), N=10 | 5 | 5 | 5 | 5 | 6 | 5 | 8 | 7 |
| last malformed (items[9].qty=0), N=10 | 5 | 5 | 5 | 5 | 6 | 5 | 8 | 7 |
| last malformed (items[999].qty=0), N=1000 | 5 | 5 | 5 | 5 | 6 | 5 | 8 | 7 |
| every other malformed (odd qty=0), N=10 | 18 | 18 | 18 | 18 | 19 | 18 | 22 | 20 |
| top-level malformed (qty=0), items fine, N=10 | 3 | 3 | 3 | 3 | 4 | 3 | 5 | 5 |
| validator down for items[0], N=10 | 5 | 5 | 7 | 7 | 6 | 5 | 8 | 8 |
| slow validator (K=5), valid, N=10 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| slow validator (K=5), last malformed, N=10 | 5 | 5 | 5 | 5 | 6 | 5 | 8 | 7 |
| expensive async (K=20), valid, N=10 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| expensive async (K=20), last malformed, N=10 | 5 | 5 | 5 | 5 | 6 | 5 | 8 | 7 |
| mixed: async on items 0,3,6,9 only, valid, N=10 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 5 | 5 | 5 | 5 | 6 | 5 | 8 | 7 |
| deep Vec<Vec<_>> 10x10, valid | 0 | 0 | 11 | 11 | 0 | 0 | 11 | 11 |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 6 | 6 | 6 | 6 | 7 | 6 | 20 | 18 |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 7 | 7 | 7 | 7 | 15 | 7 | 11 | 18 |
| unknown SKUs at items[3] and items[7], N=10 | 8 | 8 | 10 | 10 | 9 | 8 | 11 | 11 |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 8 | 5 | 5 | 5 | 11 | 8 | 11 | 13 |

### Errors

#### Errors returned

count, then the first error as displayed (`[cause]` added for unavailable errors).

##### Errors returned (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | ok | ok | ok | ok | ok | ok | ok | ok |
| valid, N=10 | ok | ok | ok | ok | ok | ok | ok | ok |
| valid, N=1000 | ok | ok | ok | ok | ok | ok | ok | ok |
| first malformed (items[0].qty=0), N=10 | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` |
| last malformed (items[9].qty=0), N=10 | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` |
| last malformed (items[999].qty=0), N=1000 | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` |
| every other malformed (odd qty=0), N=10 | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` |
| top-level malformed (qty=0), items fine, N=10 | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` |
| validator down for items[0], N=10 | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` |
| slow validator (K=5), valid, N=10 | ok | ok | ok | ok | ok | ok | ok | ok |
| slow validator (K=5), last malformed, N=10 | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` |
| expensive async (K=20), valid, N=10 | ok | ok | ok | ok | ok | ok | ok | ok |
| expensive async (K=20), last malformed, N=10 | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` |
| mixed: async on items 0,3,6,9 only, valid, N=10 | ok | ok | ok | ok | ok | ok | ok | ok |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` |
| deep Vec<Vec<_>> 10x10, valid | ok | ok | ok | ok | ok | ok | ok | ok |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 1: `customer: length out of bounds` | 1: `customer: length out of bounds` | 1: `customer: length out of bounds` | 1: `customer: length out of bounds` | 1: `customer: validator unavailable [backend rejected the key]` | 1: `customer: length out of bounds` | 1: `customer: length out of bounds` | 1: `customer: length out of bounds` |
| unknown SKUs at items[3] and items[7], N=10 | 1: `items[3].sku: invalid value` | 1: `items[3].sku: invalid value` | 1: `items[3].sku: invalid value` | 1: `items[3].sku: invalid value` | 1: `items[3].sku: invalid value` | 1: `items[3].sku: invalid value` | 1: `items[3].sku: invalid value` | 1: `items[3].sku: invalid value` |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[3].sku: invalid value` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` |

##### Errors returned (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | ok | ok | ok | ok | ok | ok | ok | ok |
| valid, N=10 | ok | ok | ok | ok | ok | ok | ok | ok |
| valid, N=1000 | ok | ok | ok | ok | ok | ok | ok | ok |
| first malformed (items[0].qty=0), N=10 | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` | 1: `items[0].qty: value out of range` |
| last malformed (items[9].qty=0), N=10 | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` |
| last malformed (items[999].qty=0), N=1000 | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` | 1: `items[999].qty: value out of range` |
| every other malformed (odd qty=0), N=10 | 5: `items[1].qty: value out of range`, ... | 5: `items[1].qty: value out of range`, ... | 5: `items[1].qty: value out of range`, ... | 5: `items[1].qty: value out of range`, ... | 5: `items[1].qty: value out of range`, ... | 5: `items[1].qty: value out of range`, ... | 5: `items[1].qty: value out of range`, ... | 5: `items[1].qty: value out of range`, ... |
| top-level malformed (qty=0), items fine, N=10 | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` | 1: `qty: value out of range` |
| validator down for items[0], N=10 | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` | 1: `items[0].sku: validator unavailable [backend down]` |
| slow validator (K=5), valid, N=10 | ok | ok | ok | ok | ok | ok | ok | ok |
| slow validator (K=5), last malformed, N=10 | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` |
| expensive async (K=20), valid, N=10 | ok | ok | ok | ok | ok | ok | ok | ok |
| expensive async (K=20), last malformed, N=10 | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` | 1: `items[9].qty: value out of range` |
| mixed: async on items 0,3,6,9 only, valid, N=10 | ok | ok | ok | ok | ok | ok | ok | ok |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` | 1: `items[5].qty: value out of range` |
| deep Vec<Vec<_>> 10x10, valid | ok | ok | ok | ok | ok | ok | ok | ok |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` | 1: `items[9][9].qty: value out of range` |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | 2: `customer: length out of bounds`, ... | 2: `customer: length out of bounds`, ... | 2: `customer: length out of bounds`, ... | 2: `customer: length out of bounds`, ... | 4: `customer: validator unavailable [backend rejected the key]`, ... | 2: `customer: length out of bounds`, ... | 2: `customer: length out of bounds`, ... | 4: `customer: length out of bounds`, ... |
| unknown SKUs at items[3] and items[7], N=10 | 2: `items[3].sku: invalid value`, ... | 2: `items[3].sku: invalid value`, ... | 2: `items[3].sku: invalid value`, ... | 2: `items[3].sku: invalid value`, ... | 2: `items[3].sku: invalid value`, ... | 2: `items[3].sku: invalid value`, ... | 2: `items[3].sku: invalid value`, ... | 2: `items[3].sku: invalid value`, ... |
| items[1].qty=0 and unknown SKU at items[3], N=10 | 2: `items[1].qty: value out of range`, ... | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 1: `items[1].qty: value out of range` | 2: `items[3].sku: invalid value`, ... | 2: `items[1].qty: value out of range`, ... | 2: `items[1].qty: value out of range`, ... | 2: `items[1].qty: value out of range`, ... |

#### Deterministic under latency jitter

the run is repeated under 16 jittered latency schedules (each call gets 0..=3 extra polls from a hash of its key and the seed, so calls complete out of start order). `yes` when all 16 return the same errors in the same order as the uniform run; otherwise how many differ and one example.

##### Deterministic under latency jitter (fail-fast)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | yes | yes | yes | yes | yes | yes | yes | yes |
| valid, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| valid, N=1000 | yes | yes | yes | yes | yes | yes | yes | yes |
| first malformed (items[0].qty=0), N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| last malformed (items[9].qty=0), N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| last malformed (items[999].qty=0), N=1000 | yes | yes | yes | yes | yes | yes | yes | yes |
| every other malformed (odd qty=0), N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| top-level malformed (qty=0), items fine, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| validator down for items[0], N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| slow validator (K=5), valid, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| slow validator (K=5), last malformed, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| expensive async (K=20), valid, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| expensive async (K=20), last malformed, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| mixed: async on items 0,3,6,9 only, valid, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| deep Vec<Vec<_>> 10x10, valid | yes | yes | yes | yes | yes | yes | yes | yes |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | yes | yes | yes | yes | yes | yes | yes | yes |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| unknown SKUs at items[3] and items[7], N=10 | yes | yes | **NO**, 5/16: `items[7].sku: invalid value` | **NO**, 1/16: `items[7].sku: invalid value` | yes | yes | **NO**, 5/16: `items[7].sku: invalid value` | **NO**, 5/16: `items[7].sku: invalid value` |
| items[1].qty=0 and unknown SKU at items[3], N=10 | yes | yes | yes | yes | yes | yes | yes | yes |

##### Deterministic under latency jitter (collect-all)

| Scenario | 1 PerElement | 2 SyncThenAsync | 3 Joined (unbounded) | 3 Joined (bound 4) | 4 AsyncFirst | 5a PerFieldGated (seq) | 5b PerFieldGated (joined) | 6 Unordered (joined) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| valid, N=1 | yes | yes | yes | yes | yes | yes | yes | yes |
| valid, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| valid, N=1000 | yes | yes | yes | yes | yes | yes | yes | yes |
| first malformed (items[0].qty=0), N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| last malformed (items[9].qty=0), N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| last malformed (items[999].qty=0), N=1000 | yes | yes | yes | yes | yes | yes | yes | yes |
| every other malformed (odd qty=0), N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| top-level malformed (qty=0), items fine, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| validator down for items[0], N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| slow validator (K=5), valid, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| slow validator (K=5), last malformed, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| expensive async (K=20), valid, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| expensive async (K=20), last malformed, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| mixed: async on items 0,3,6,9 only, valid, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| mixed: async on items 0,3,6,9 only, items[5].qty=0, N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| deep Vec<Vec<_>> 10x10, valid | yes | yes | yes | yes | yes | yes | yes | yes |
| deep Vec<Vec<_>> 10x10, [9][9].qty=0 | yes | yes | yes | yes | yes | yes | yes | yes |
| malformed keys (customer "", items[2].sku 200 chars), N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| unknown SKUs at items[3] and items[7], N=10 | yes | yes | yes | yes | yes | yes | yes | yes |
| items[1].qty=0 and unknown SKU at items[3], N=10 | yes | yes | yes | yes | yes | yes | yes | yes |

### Appendix: full error lists where strategies disagree

**malformed keys (customer "", items[2].sku 200 chars), N=10** (fail-fast)

- 1 PerElement, 2 SyncThenAsync, 3 Joined (unbounded), 3 Joined (bound 4), 5a PerFieldGated (seq), 5b PerFieldGated (joined), 6 Unordered (joined): `customer: length out of bounds`
- 4 AsyncFirst: `customer: validator unavailable [backend rejected the key]`

**items[1].qty=0 and unknown SKU at items[3], N=10** (fail-fast)

- 1 PerElement, 2 SyncThenAsync, 3 Joined (unbounded), 3 Joined (bound 4), 5a PerFieldGated (seq), 5b PerFieldGated (joined), 6 Unordered (joined): `items[1].qty: value out of range`
- 4 AsyncFirst: `items[3].sku: invalid value`

**malformed keys (customer "", items[2].sku 200 chars), N=10** (collect-all)

- 1 PerElement, 2 SyncThenAsync, 3 Joined (unbounded), 3 Joined (bound 4), 5a PerFieldGated (seq), 5b PerFieldGated (joined): `customer: length out of bounds`, `items[2].sku: length out of bounds`
- 4 AsyncFirst: `customer: validator unavailable [backend rejected the key]`, `items[2].sku: validator unavailable [backend rejected the key]`, `customer: length out of bounds`, `items[2].sku: length out of bounds`
- 6 Unordered (joined): `customer: length out of bounds`, `items[2].sku: length out of bounds`, `customer: validator unavailable [backend rejected the key]`, `items[2].sku: validator unavailable [backend rejected the key]`

**items[1].qty=0 and unknown SKU at items[3], N=10** (collect-all)

- 1 PerElement, 5a PerFieldGated (seq), 5b PerFieldGated (joined), 6 Unordered (joined): `items[1].qty: value out of range`, `items[3].sku: invalid value`
- 2 SyncThenAsync, 3 Joined (unbounded), 3 Joined (bound 4): `items[1].qty: value out of range`
- 4 AsyncFirst: `items[3].sku: invalid value`, `items[1].qty: value out of range`

