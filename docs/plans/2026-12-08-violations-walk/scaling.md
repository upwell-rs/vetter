# Violations walk: size-scaling benches (async machinery variants)

> **2026-12-08.** `benches/scaling_sync.rs` was removed in T4: the derive now is the sink walk, so
> the section "Sync: derive against the sink walk" and the notes on `scaling_sync.rs` are history,
> and the derive and the sink are no longer different code. The hybrid variant was run: its time
> and counts columns are filled from the medians of 3 interleaved runs. The async swap was dropped
> (see plan.md Deviations); the existing numbers below are kept as measured.

Plan: [`plan.md`](plan.md) (T1, T2, Deviations). Benches: `benches/scaling.rs` (async, public API
only) and `benches/scaling_sync.rs` (sync, this branch only). Purpose: weigh swapping the
hand-rolled joins and `Limit` for `futures-util` and `async-lock`, with numbers.

## Setup

- Machine: AMD Ryzen 7 5800H (16 threads), Linux 7.3.5 (CachyOS), rustc 1.100.1, divan 0.1.21,
  `bench` profile, `--all-features`. Timer precision 20 ns.
- Variants (scratch copies, not committed): **master** is today's hand-rolled joins and `Limit`
  (commit 475b0f4); **fullswap** is `futures-util` joins plus `async_lock::Semaphore` behind `Limit`
  (`async-lock` with `std`); **hybrid** is `futures-util` joins plus vetter's own FIFO `Limit`
  (`refactor/async/established-crates`), run with `variants/run-scaling.sh <tree> hybrid`.
- Command: `variants/run-scaling.sh <tree> <label>`: copies the tree, adds `benches/scaling.rs`, the
  `[[bench]]` entry and the divan dev-dependency, then `cargo bench --all-features --bench scaling`.
  One run per variant, master then fullswap, back to back; the numbers are divan's median of 100
  samples, except the 10 000-element collect-all rows (master 20 to 28 samples, fullswap 43 for unbounded).
- Noise: a single run each on a shared machine (load average 2 to 4 at the start, other agents
  active). Within a run the fastest sample is usually within 2% to 5% of the median, and the
  slowest is often 2 to 10 times the median at small sizes (outliers). The 1-element rows
  (200 to 1 000 ns) are a few timer ticks apart. A second run was not made, so run-to-run spread
  is not measured; treat differences under about 10% as noise.
- Fixture (`benches/scaling/fixture.rs`): `Batch { items: Vec<Item> }`, derived, `items` is
  `nested` with `length(min = 1)`. `Item` has `sku` (`length(min = 3)` plus `async_using = Lookup`)
  and `quantity` (`range(1..=100)`). `Lookup` returns `Pending` once, waking itself, then `Ready`,
  and counts itself as started on its first poll. Sizes 1, 10, 100, 1 000, 10 000.
- Inputs: *valid*; *fail-fast*: element `n/2` fails its async validator (`validate_async`);
  *collect-all*: `max(1, n/10)` async failures plus, from 10 elements up, three sync failures
  (`validate_all_async`; the sync-failed elements still run their async validator, see Counts).
- Permit sources, built fresh for each call inside the timed closure: `Unbounded`,
  `Limit::default()` (64), `Limit::new(4)`.
- Executor: a std-only `block_on` that parks on `Pending` and unparks from the waker (`Wake` impl),
  so a self-wake costs a real unpark/park round. It counts top-level polls of the validation future.
- Per element = median / n.

## Time

Median per call, then per element. Percent is fullswap against master (positive is slower).
The hybrid column is the median of three interleaved runs, with its percent against master from
the same three-run set; the other columns are the single run above.

| input | permits | n | master | fullswap | swap vs master | master / elem | fullswap / elem | hybrid |
|---|---|---:|---:|---:|---:|---:|---:|---|
| valid | unbounded | 1 | 182 ns | 293 ns | +61% | 182 ns | 293 ns | 268 ns (+50%) |
| valid | unbounded | 10 | 730 ns | 1.42 µs | +94% | 73 ns | 142 ns | 1.33 µs (+89%) |
| valid | unbounded | 100 | 8.84 µs | 13.3 µs | +51% | 88.4 ns | 133 ns | 12.9 µs (+46%) |
| valid | unbounded | 1000 | 81.7 µs | 130 µs | +59% | 81.7 ns | 130 ns | 129 µs (+59%) |
| valid | unbounded | 10000 | 820 µs | 1.31 ms | +60% | 82 ns | 131 ns | 1.3 ms (+63%) |
| valid | limit_64 | 1 | 201 ns | 270 ns | +34% | 201 ns | 270 ns | 263 ns (+29%) |
| valid | limit_64 | 10 | 871 ns | 1.59 µs | +83% | 87.1 ns | 159 ns | 1.42 µs (+69%) |
| valid | limit_64 | 100 | 12.1 µs | 17.7 µs | +46% | 121 ns | 177 ns | 15.6 µs (+30%) |
| valid | limit_64 | 1000 | 155 µs | 215 µs | +39% | 155 ns | 215 ns | 178 µs (+17%) |
| valid | limit_64 | 10000 | 1.67 ms | 2.3 ms | +38% | 167 ns | 230 ns | 1.91 ms (+17%) |
| valid | limit_4 | 1 | 198 ns | 268 ns | +35% | 198 ns | 268 ns | 258 ns (+23%) |
| valid | limit_4 | 10 | 1.14 µs | 1.96 µs | +72% | 114 ns | 196 ns | 1.64 µs (+43%) |
| valid | limit_4 | 100 | 15.3 µs | 22 µs | +43% | 154 ns | 220 ns | 17.7 µs (+14%) |
| valid | limit_4 | 1000 | 159 µs | 223 µs | +40% | 159 ns | 223 ns | 184 µs (+16%) |
| valid | limit_4 | 10000 | 1.67 ms | 2.31 ms | +38% | 167 ns | 231 ns | 2.97 ms (+80%) |
| fail-fast | unbounded | 1 | 251 ns | 341 ns | +36% | 251 ns | 341 ns | 340 ns (+31%) |
| fail-fast | unbounded | 10 | 781 ns | 1.37 µs | +76% | 78.1 ns | 137 ns | 1.32 µs (+87%) |
| fail-fast | unbounded | 100 | 8.56 µs | 12.8 µs | +50% | 85.6 ns | 128 ns | 12.3 µs (+45%) |
| fail-fast | unbounded | 1000 | 78.7 µs | 127 µs | +62% | 78.7 ns | 127 ns | 121 µs (+50%) |
| fail-fast | unbounded | 10000 | 799 µs | 1.26 ms | +57% | 79.9 ns | 126 ns | 1.24 ms (+59%) |
| fail-fast | limit_64 | 1 | 270 ns | 341 ns | +26% | 270 ns | 341 ns | 321 ns (+10%) |
| fail-fast | limit_64 | 10 | 871 ns | 1.49 µs | +71% | 87.1 ns | 149 ns | 1.33 µs (+56%) |
| fail-fast | limit_64 | 100 | 10.5 µs | 14.8 µs | +41% | 105 ns | 148 ns | 13 µs (+24%) |
| fail-fast | limit_64 | 1000 | 136 µs | 182 µs | +34% | 136 ns | 182 ns | 150 µs (+8%) |
| fail-fast | limit_64 | 10000 | 1.49 ms | 1.95 ms | +30% | 149 ns | 195 ns | 1.64 ms (+11%) |
| fail-fast | limit_4 | 1 | 271 ns | 341 ns | +26% | 271 ns | 341 ns | 311 ns (+11%) |
| fail-fast | limit_4 | 10 | 1.08 µs | 1.96 µs | +82% | 108 ns | 196 ns | 1.54 µs (+42%) |
| fail-fast | limit_4 | 100 | 13.4 µs | 18.7 µs | +40% | 134 ns | 187 ns | 15.1 µs (+11%) |
| fail-fast | limit_4 | 1000 | 140 µs | 187 µs | +34% | 140 ns | 187 ns | 154 µs (+10%) |
| fail-fast | limit_4 | 10000 | 1.49 ms | 1.96 ms | +32% | 149 ns | 196 ns | 2.73 ms (+85%) |
| collect-all | unbounded | 1 | 852 ns | 962 ns | +13% | 852 ns | 962 ns | 882 ns (+0%) |
| collect-all | unbounded | 10 | 5.38 µs | 5.06 µs | -6% | 538 ns | 506 ns | 4.77 µs (-10%) |
| collect-all | unbounded | 100 | 52.6 µs | 42.4 µs | -19% | 526 ns | 424 ns | 40.2 µs (-23%) |
| collect-all | unbounded | 1000 | 524 µs | 427 µs | -18% | 524 ns | 427 ns | 420 µs (-19%) |
| collect-all | unbounded | 10000 | 10.8 ms | 6.88 ms | -36% | 1.08 µs | 688 ns | 12.7 ms (+19%) |
| collect-all | limit_64 | 1 | 896 ns | 967 ns | +8% | 896 ns | 967 ns | 931 ns (+7%) |
| collect-all | limit_64 | 10 | 5.54 µs | 5.27 µs | -5% | 554 ns | 527 ns | 5.13 µs (-6%) |
| collect-all | limit_64 | 100 | 56.5 µs | 48.3 µs | -14% | 565 ns | 483 ns | 45.3 µs (-21%) |
| collect-all | limit_64 | 1000 | 631 µs | 538 µs | -15% | 631 ns | 538 ns | 505 µs (-20%) |
| collect-all | limit_64 | 10000 | 14.6 ms | 8.39 ms | -43% | 1.46 µs | 839 ns | 15.9 ms (+4%) |
| collect-all | limit_4 | 1 | 891 ns | 892 ns | +0% | 891 ns | 892 ns | 931 ns (+11%) |
| collect-all | limit_4 | 10 | 6.06 µs | 5.5 µs | -9% | 606 ns | 550 ns | 5.48 µs (-7%) |
| collect-all | limit_4 | 100 | 61.3 µs | 56 µs | -9% | 613 ns | 560 ns | 47.8 µs (-23%) |
| collect-all | limit_4 | 1000 | 639 µs | 560 µs | -12% | 639 ns | 560 ns | 1.03 ms (+64%) |
| collect-all | limit_4 | 10000 | 14.9 ms | 8.62 ms | -42% | 1.49 µs | 862 ns | 17.2 ms (+10%) |

Reading it:

- **Valid and fail-fast, fullswap is slower: +26% to +94%**, mostly +35% to +60% from 100 elements up.
  The gap is steady per element (about +40 to +50 ns per element unbounded, +60 ns at limit 64
  and 4), so it is a constant factor, not a different growth rate. With n = 1 to 10 the
  absolute difference is 70 to 800 ns.
- **Collect-all, fullswap is faster from 10 elements up: -5% to -43%**, and the advantage grows with
  n. At 1 element it is +0% to +13% (noise range).
- **Superlinear growth in collect-all, both variants**, at 10 000 elements only. Per element,
  master unbounded: 538, 526, 524 ns (10, 100, 1 000) then 1 080 ns at 10 000 (2.1x); limit 64
  likewise 631 to 1 460 ns (2.3x), limit 4 639 to 1 490 ns (2.3x). Fullswap grows less: unbounded 424,
  427 then 688 ns (1.6x), limit 4 560 then 862 ns (1.5x). Valid and fail-fast stay flat per element
  to 10 000, so the growth is in collecting the 1 003 errors (the `ValidationErrors` path and
  possibly cache effects at that size), not in the join or the permits. It was not profiled,
  so the cause is open. Master grows more than fullswap, so part of it is in the join, not only in
  vetter's error collection.
- A bounded `Limit` roughly doubles the valid-input cost per element in master (82 ns unbounded,
  155 to 167 ns at limit 64 and 4, from 1 000 elements) and adds 65% to 75% in fullswap (130 ns,
  215 to 231 ns).
- Sync-failing elements still run their async validator (started = n in collect-all), so
  sync failures do not save async work.

## Counts

One untimed call per row. *polls*: top-level polls of the validation future; *started*: async
validators polled at least once (a call with `started` above what the result needs is wasted work).
*errors* is the number of violations reported (1 for fail-fast). The hybrid columns are from the three-run set of the hybrid variant.

| n | input | permits | polls master | polls fullswap | polls hybrid | started master | started fullswap | started hybrid | errors |
|---:|---|---|---:|---:|---|---:|---:|---|---:|
| 1 | valid | unbounded | 2 | 2 | 2 | 1 | 1 | 1 | 0 |
| 1 | valid | limit-64 | 2 | 2 | 2 | 1 | 1 | 1 | 0 |
| 1 | valid | limit-4 | 2 | 2 | 2 | 1 | 1 | 1 | 0 |
| 1 | fail-fast | unbounded | 2 | 2 | 2 | 1 | 1 | 1 | 1 |
| 1 | fail-fast | limit-64 | 2 | 2 | 2 | 1 | 1 | 1 | 1 |
| 1 | fail-fast | limit-4 | 2 | 2 | 2 | 1 | 1 | 1 | 1 |
| 1 | collect-all | unbounded | 2 | 2 | 2 | 1 | 1 | 1 | 1 |
| 1 | collect-all | limit-64 | 2 | 2 | 2 | 1 | 1 | 1 | 1 |
| 1 | collect-all | limit-4 | 2 | 2 | 2 | 1 | 1 | 1 | 1 |
| 10 | valid | unbounded | 2 | 6 | 6 | 10 | 10 | 10 | 0 |
| 10 | valid | limit-64 | 2 | 6 | 6 | 10 | 10 | 10 | 0 |
| 10 | valid | limit-4 | 9 | 4 | 4 | 10 | 10 | 10 | 0 |
| 10 | fail-fast | unbounded | 2 | 6 | 6 | 10 | 10 | 10 | 1 |
| 10 | fail-fast | limit-64 | 2 | 6 | 6 | 10 | 10 | 10 | 1 |
| 10 | fail-fast | limit-4 | 5 | 4 | 4 | 7 | 7 | 7 | 1 |
| 10 | collect-all | unbounded | 2 | 6 | 6 | 10 | 10 | 10 | 4 |
| 10 | collect-all | limit-64 | 2 | 6 | 6 | 10 | 10 | 10 | 4 |
| 10 | collect-all | limit-4 | 9 | 4 | 4 | 10 | 10 | 10 | 4 |
| 100 | valid | unbounded | 2 | 51 | 51 | 100 | 100 | 100 | 0 |
| 100 | valid | limit-64 | 39 | 34 | 34 | 100 | 100 | 100 | 0 |
| 100 | valid | limit-4 | 99 | 4 | 4 | 100 | 100 | 100 | 0 |
| 100 | fail-fast | unbounded | 2 | 51 | 51 | 100 | 100 | 100 | 1 |
| 100 | fail-fast | limit-64 | 2 | 33 | 33 | 64 | 64 | 64 | 1 |
| 100 | fail-fast | limit-4 | 50 | 4 | 4 | 52 | 52 | 52 | 1 |
| 100 | collect-all | unbounded | 2 | 51 | 51 | 100 | 100 | 100 | 13 |
| 100 | collect-all | limit-64 | 39 | 34 | 34 | 100 | 100 | 100 | 13 |
| 100 | collect-all | limit-4 | 99 | 4 | 4 | 100 | 100 | 100 | 13 |
| 1000 | valid | unbounded | 2 | 501 | 501 | 1000 | 1000 | 1000 | 0 |
| 1000 | valid | limit-64 | 939 | 34 | 34 | 1000 | 1000 | 1000 | 0 |
| 1000 | valid | limit-4 | 999 | 4 | 4 | 1000 | 1000 | 1000 | 0 |
| 1000 | fail-fast | unbounded | 2 | 501 | 501 | 1000 | 1000 | 1000 | 1 |
| 1000 | fail-fast | limit-64 | 440 | 34 | 34 | 502 | 502 | 502 | 1 |
| 1000 | fail-fast | limit-4 | 500 | 4 | 4 | 502 | 502 | 502 | 1 |
| 1000 | collect-all | unbounded | 2 | 501 | 501 | 1000 | 1000 | 1000 | 103 |
| 1000 | collect-all | limit-64 | 939 | 34 | 34 | 1000 | 1000 | 1000 | 103 |
| 1000 | collect-all | limit-4 | 999 | 4 | 4 | 1000 | 1000 | 1000 | 103 |
| 10000 | valid | unbounded | 2 | 5001 | 5001 | 10000 | 10000 | 10000 | 0 |
| 10000 | valid | limit-64 | 9939 | 34 | 34 | 10000 | 10000 | 10000 | 0 |
| 10000 | valid | limit-4 | 9999 | 4 | 4 | 10000 | 10000 | 10000 | 0 |
| 10000 | fail-fast | unbounded | 2 | 5001 | 5001 | 10000 | 10000 | 10000 | 1 |
| 10000 | fail-fast | limit-64 | 4940 | 34 | 34 | 5002 | 5002 | 5002 | 1 |
| 10000 | fail-fast | limit-4 | 5000 | 4 | 4 | 5002 | 5002 | 5002 | 1 |
| 10000 | collect-all | unbounded | 2 | 5001 | 5001 | 10000 | 10000 | 10000 | 1003 |
| 10000 | collect-all | limit-64 | 9939 | 34 | 34 | 10000 | 10000 | 10000 | 1003 |
| 10000 | collect-all | limit-4 | 9999 | 4 | 4 | 10000 | 10000 | 10000 | 1003 |

Reading it:

- **Wasted calls on fail-fast** (the failing element is at n/2, so the minimum needed is about
  n/2 + 1): `Unbounded` starts all n validators in both variants, since they are all polled in
  the first pass. `limit-64` starts 64 at n = 100 and about n/2 + 2 for larger n (502 of 1 000,
  5 002 of 10 000) in both variants; `limit-4` starts n/2 + 2 as well. `started` is identical
  between master and fullswap in every row, so the swap does not change doomed calls.
- **Top-level polls differ a lot.** Master: unbounded 2 polls at every size; limit 64 about n - 61
  (939 of 1 000, 9 939 of 10 000); limit 4 about n - 1. Each wake of a bounded validation re-polls
  the whole future, and with one slot freed per poll that is roughly one poll per element.
  Fullswap: unbounded about n/2 + 1 (5 001 at 10 000); limit 64 constant 34; limit 4 constant 4.
  Fullswap's time is not lower for it, so the poll count is a poor proxy for time here. It would
  matter more on an executor that charges per wake.
- Poll counts are as the self-waking validator and the parking `block_on` produce them; a real
  executor with a waker per task and real I/O gives other counts.

## Sync: derive against the sink walk

Median per call; `sink` is the `&mut dyn FnMut` walk of `benches/spike/nested.rs`, extended to any
length (`benches/scaling_sync.rs`, a built-in `agree` check against the derive at startup).
*failing* has 10% of the elements failing the quantity rule (the first failure is at index 5 or
earlier of the first stride, so the fail-fast walk stops early and is flat). Percent is sink against derive
(negative is faster). This branch only: the variants lack the violations API.

| input | walk | n | derive | sink | sink vs derive |
|---|---|---:|---:|---:|---:|
| valid | first | 1 | 4.16 ns | 4.64 ns | +12% |
| valid | first | 10 | 29 ns | 31.8 ns | +10% |
| valid | first | 100 | 275 ns | 300 ns | +9% |
| valid | first | 1000 | 2.69 µs | 2.94 µs | +9% |
| valid | first | 10000 | 27.1 µs | 29.5 µs | +9% |
| valid | all | 1 | 11.2 ns | 7.38 ns | -34% |
| valid | all | 10 | 47.8 ns | 40.3 ns | -16% |
| valid | all | 100 | 428 ns | 376 ns | -12% |
| valid | all | 1000 | 4.19 µs | 3.69 µs | -12% |
| valid | all | 10000 | 42.1 µs | 36.9 µs | -13% |
| failing_10_percent | first | 1 | 52.3 ns | 53.9 ns | +3% |
| failing_10_percent | first | 10 | 62.4 ns | 65.2 ns | +5% |
| failing_10_percent | first | 100 | 62.1 ns | 120 ns | +93% |
| failing_10_percent | first | 1000 | 59.9 ns | 61.7 ns | +3% |
| failing_10_percent | first | 10000 | 59.2 ns | 60.5 ns | +2% |
| failing_10_percent | all | 1 | 118 ns | 69.3 ns | -41% |
| failing_10_percent | all | 10 | 142 ns | 88.3 ns | -38% |
| failing_10_percent | all | 100 | 1.24 µs | 851 ns | -31% |
| failing_10_percent | all | 1000 | 11.6 µs | 7.82 µs | -33% |
| failing_10_percent | all | 10000 | 115 µs | 84.3 µs | -27% |

Reading it: valid rows are linear per element (collect-all 4.2 ns derive, 3.7 ns sink, at
10 000). The sink is +9% to +12% on valid fail-fast and 12% to 16% faster on valid collect-all from
10 elements. With 10% failing, collect-all is 27% to 41% faster with the sink (the derive builds an
error set per element). The fail-fast failing rows are flat at about 60 ns because the walk stops at
the first failure; the +93% at 100 elements is an outlier (fastest sample 64 ns, median 120 ns).
Absolute differences at 1 to 10 elements are a few ns, near the 20 ns timer precision.

## Surprises

- Fullswap is slower on the success paths (+35% to +60%) yet faster collecting failures (-5% to -43%).
- Superlinear per-element cost at 10 000 elements on collect-all in both variants (above); nothing
  else grows beyond linear. Master's bounded joins re-poll with n-1 top-level polls but that did
  not show as superlinear time up to 10 000 on valid input (limit 4: 159 ns per element at 1 000,
  167 ns at 10 000).
- `scaling_sync.rs` exists apart from `scaling.rs` because the sink walk needs the violations API,
  which the variant trees lack; `scaling.rs` alone is copied to them.
- `started` is the same for master and fullswap in every row, but the top-level poll counts are not.
- `max_time = 0.3` cut sampling short only for the 10 000-element collect-all rows, so those
  medians rest on 20 to 43 samples.

## Appendix: raw output

### master

```text
counts (one untimed call each)
size          n input        permits         polls  started  errors
xsmall        1 valid        unbounded           2        1       0
xsmall        1 valid        limit-64            2        1       0
xsmall        1 valid        limit-4             2        1       0
xsmall        1 fail-fast    unbounded           2        1       1
xsmall        1 fail-fast    limit-64            2        1       1
xsmall        1 fail-fast    limit-4             2        1       1
xsmall        1 collect-all  unbounded           2        1       1
xsmall        1 collect-all  limit-64            2        1       1
xsmall        1 collect-all  limit-4             2        1       1
small        10 valid        unbounded           2       10       0
small        10 valid        limit-64            2       10       0
small        10 valid        limit-4             9       10       0
small        10 fail-fast    unbounded           2       10       1
small        10 fail-fast    limit-64            2       10       1
small        10 fail-fast    limit-4             5        7       1
small        10 collect-all  unbounded           2       10       4
small        10 collect-all  limit-64            2       10       4
small        10 collect-all  limit-4             9       10       4
medium      100 valid        unbounded           2      100       0
medium      100 valid        limit-64           39      100       0
medium      100 valid        limit-4            99      100       0
medium      100 fail-fast    unbounded           2      100       1
medium      100 fail-fast    limit-64            2       64       1
medium      100 fail-fast    limit-4            50       52       1
medium      100 collect-all  unbounded           2      100      13
medium      100 collect-all  limit-64           39      100      13
medium      100 collect-all  limit-4            99      100      13
large      1000 valid        unbounded           2     1000       0
large      1000 valid        limit-64          939     1000       0
large      1000 valid        limit-4           999     1000       0
large      1000 fail-fast    unbounded           2     1000       1
large      1000 fail-fast    limit-64          440      502       1
large      1000 fail-fast    limit-4           500      502       1
large      1000 collect-all  unbounded           2     1000     103
large      1000 collect-all  limit-64          939     1000     103
large      1000 collect-all  limit-4           999     1000     103
extreme   10000 valid        unbounded           2    10000       0
extreme   10000 valid        limit-64         9939    10000       0
extreme   10000 valid        limit-4          9999    10000       0
extreme   10000 fail-fast    unbounded           2    10000       1
extreme   10000 fail-fast    limit-64         4940     5002       1
extreme   10000 fail-fast    limit-4          5000     5002       1
extreme   10000 collect-all  unbounded           2    10000    1003
extreme   10000 collect-all  limit-64         9939    10000    1003
extreme   10000 collect-all  limit-4          9999    10000    1003

scaling            fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ limit_4                       │               │               │               │         │
│  ├─ collect_all                │               │               │               │         │
│  │  ├─ 1         841.7 ns      │ 7.032 µs      │ 890.7 ns      │ 959.9 ns      │ 100     │ 100
│  │  │            1.188 Mitem/s │ 142.1 Kitem/s │ 1.122 Mitem/s │ 1.041 Mitem/s │         │
│  │  ├─ 10        5.9 µs        │ 9.105 µs      │ 6.056 µs      │ 6.108 µs      │ 100     │ 100
│  │  │            1.694 Mitem/s │ 1.098 Mitem/s │ 1.651 Mitem/s │ 1.637 Mitem/s │         │
│  │  ├─ 100       60.45 µs      │ 80.82 µs      │ 61.26 µs      │ 62.25 µs      │ 100     │ 100
│  │  │            1.654 Mitem/s │ 1.237 Mitem/s │ 1.632 Mitem/s │ 1.606 Mitem/s │         │
│  │  ├─ 1000      614.6 µs      │ 853 µs        │ 639.2 µs      │ 652.4 µs      │ 100     │ 100
│  │  │            1.626 Mitem/s │ 1.172 Mitem/s │ 1.564 Mitem/s │ 1.532 Mitem/s │         │
│  │  ╰─ 10000     14.18 ms      │ 16.55 ms      │ 14.92 ms      │ 15.26 ms      │ 20      │ 20
│  │               705.1 Kitem/s │ 603.8 Kitem/s │ 669.8 Kitem/s │ 655.2 Kitem/s │         │
│  ├─ fail_fast                  │               │               │               │         │
│  │  ├─ 1         249.7 ns      │ 2.654 µs      │ 270.7 ns      │ 304.6 ns      │ 100     │ 100
│  │  │            4.004 Mitem/s │ 376.6 Kitem/s │ 3.693 Mitem/s │ 3.282 Mitem/s │         │
│  │  ├─ 10        1.011 µs      │ 2.965 µs      │ 1.081 µs      │ 1.126 µs      │ 100     │ 100
│  │  │            9.883 Mitem/s │ 3.371 Mitem/s │ 9.244 Mitem/s │ 8.877 Mitem/s │         │
│  │  ├─ 100       13.18 µs      │ 19.42 µs      │ 13.39 µs      │ 13.57 µs      │ 100     │ 100
│  │  │            7.585 Mitem/s │ 5.147 Mitem/s │ 7.465 Mitem/s │ 7.369 Mitem/s │         │
│  │  ├─ 1000      137.5 µs      │ 153.4 µs      │ 139.7 µs      │ 140.6 µs      │ 100     │ 100
│  │  │            7.269 Mitem/s │ 6.518 Mitem/s │ 7.157 Mitem/s │ 7.107 Mitem/s │         │
│  │  ╰─ 10000     1.456 ms      │ 1.871 ms      │ 1.49 ms       │ 1.503 ms      │ 100     │ 100
│  │               6.865 Mitem/s │ 5.343 Mitem/s │ 6.71 Mitem/s  │ 6.65 Mitem/s  │         │
│  ╰─ valid                      │               │               │               │         │
│     ├─ 1         186.9 ns      │ 223.3 ns      │ 198.2 ns      │ 199.7 ns      │ 100     │ 1600
│     │            5.349 Mitem/s │ 4.478 Mitem/s │ 5.044 Mitem/s │ 5.007 Mitem/s │         │
│     ├─ 10        1.086 µs      │ 1.432 µs      │ 1.141 µs      │ 1.148 µs      │ 100     │ 200
│     │            9.201 Mitem/s │ 6.982 Mitem/s │ 8.758 Mitem/s │ 8.704 Mitem/s │         │
│     ├─ 100       15.12 µs      │ 22.85 µs      │ 15.35 µs      │ 15.53 µs      │ 100     │ 100
│     │            6.61 Mitem/s  │ 4.376 Mitem/s │ 6.511 Mitem/s │ 6.436 Mitem/s │         │
│     ├─ 1000      155.7 µs      │ 176.8 µs      │ 159.4 µs      │ 160.8 µs      │ 100     │ 100
│     │            6.421 Mitem/s │ 5.655 Mitem/s │ 6.271 Mitem/s │ 6.217 Mitem/s │         │
│     ╰─ 10000     1.61 ms       │ 2.109 ms      │ 1.67 ms       │ 1.684 ms      │ 100     │ 100
│                  6.207 Mitem/s │ 4.74 Mitem/s  │ 5.985 Mitem/s │ 5.934 Mitem/s │         │
├─ limit_64                      │               │               │               │         │
│  ├─ collect_all                │               │               │               │         │
│  │  ├─ 1         860.7 ns      │ 8.414 µs      │ 896.2 ns      │ 985.2 ns      │ 100     │ 100
│  │  │            1.161 Mitem/s │ 118.8 Kitem/s │ 1.115 Mitem/s │ 1.014 Mitem/s │         │
│  │  ├─ 10        5.389 µs      │ 7.493 µs      │ 5.54 µs       │ 5.562 µs      │ 100     │ 100
│  │  │            1.855 Mitem/s │ 1.334 Mitem/s │ 1.804 Mitem/s │ 1.797 Mitem/s │         │
│  │  ├─ 100       55.91 µs      │ 88.04 µs      │ 56.51 µs      │ 57.39 µs      │ 100     │ 100
│  │  │            1.788 Mitem/s │ 1.135 Mitem/s │ 1.769 Mitem/s │ 1.742 Mitem/s │         │
│  │  ├─ 1000      601.9 µs      │ 709.5 µs      │ 631 µs        │ 636.1 µs      │ 100     │ 100
│  │  │            1.661 Mitem/s │ 1.409 Mitem/s │ 1.584 Mitem/s │ 1.571 Mitem/s │         │
│  │  ╰─ 10000     13.95 ms      │ 16.05 ms      │ 14.59 ms      │ 14.63 ms      │ 21      │ 21
│  │               716.5 Kitem/s │ 622.7 Kitem/s │ 685.2 Kitem/s │ 683.4 Kitem/s │         │
│  ├─ fail_fast                  │               │               │               │         │
│  │  ├─ 1         239.7 ns      │ 3.015 µs      │ 269.7 ns      │ 300.5 ns      │ 100     │ 100
│  │  │            4.171 Mitem/s │ 331.5 Kitem/s │ 3.707 Mitem/s │ 3.326 Mitem/s │         │
│  │  ├─ 10        821.7 ns      │ 26.88 µs      │ 870.7 ns      │ 1.146 µs      │ 100     │ 100
│  │  │            12.16 Mitem/s │ 371.8 Kitem/s │ 11.48 Mitem/s │ 8.724 Mitem/s │         │
│  │  ├─ 100       10.32 µs      │ 17.24 µs      │ 10.52 µs      │ 10.71 µs      │ 100     │ 100
│  │  │            9.68 Mitem/s  │ 5.799 Mitem/s │ 9.497 Mitem/s │ 9.329 Mitem/s │         │
│  │  ├─ 1000      134.9 µs      │ 161.9 µs      │ 136.4 µs      │ 138.4 µs      │ 100     │ 100
│  │  │            7.409 Mitem/s │ 6.175 Mitem/s │ 7.33 Mitem/s  │ 7.222 Mitem/s │         │
│  │  ╰─ 10000     1.441 ms      │ 1.805 ms      │ 1.493 ms      │ 1.506 ms      │ 100     │ 100
│  │               6.936 Mitem/s │ 5.539 Mitem/s │ 6.697 Mitem/s │ 6.638 Mitem/s │         │
│  ╰─ valid                      │               │               │               │         │
│     ├─ 1         190.1 ns      │ 540.7 ns      │ 201.3 ns      │ 204.3 ns      │ 100     │ 1600
│     │            5.259 Mitem/s │ 1.849 Mitem/s │ 4.965 Mitem/s │ 4.894 Mitem/s │         │
│     ├─ 10        836.2 ns      │ 919 ns        │ 871.2 ns      │ 873.5 ns      │ 100     │ 400
│     │            11.95 Mitem/s │ 10.88 Mitem/s │ 11.47 Mitem/s │ 11.44 Mitem/s │         │
│     ├─ 100       11.9 µs       │ 23.19 µs      │ 12.12 µs      │ 12.38 µs      │ 100     │ 100
│     │            8.402 Mitem/s │ 4.311 Mitem/s │ 8.245 Mitem/s │ 8.077 Mitem/s │         │
│     ├─ 1000      152.6 µs      │ 182.9 µs      │ 155.1 µs      │ 156.6 µs      │ 100     │ 100
│     │            6.549 Mitem/s │ 5.464 Mitem/s │ 6.446 Mitem/s │ 6.385 Mitem/s │         │
│     ╰─ 10000     1.64 ms       │ 2.192 ms      │ 1.673 ms      │ 1.706 ms      │ 100     │ 100
│                  6.096 Mitem/s │ 4.56 Mitem/s  │ 5.974 Mitem/s │ 5.859 Mitem/s │         │
╰─ unbounded                     │               │               │               │         │
   ├─ collect_all                │               │               │               │         │
   │  ├─ 1         811.7 ns      │ 8.134 µs      │ 851.7 ns      │ 937.2 ns      │ 100     │ 100
   │  │            1.231 Mitem/s │ 122.9 Kitem/s │ 1.174 Mitem/s │ 1.066 Mitem/s │         │
   │  ├─ 10        5.289 µs      │ 9.616 µs      │ 5.379 µs      │ 5.453 µs      │ 100     │ 100
   │  │            1.89 Mitem/s  │ 1.039 Mitem/s │ 1.858 Mitem/s │ 1.833 Mitem/s │         │
   │  ├─ 100       52.16 µs      │ 58.71 µs      │ 52.59 µs      │ 52.86 µs      │ 100     │ 100
   │  │            1.916 Mitem/s │ 1.703 Mitem/s │ 1.901 Mitem/s │ 1.891 Mitem/s │         │
   │  ├─ 1000      505.1 µs      │ 587.3 µs      │ 523.6 µs      │ 526.4 µs      │ 100     │ 100
   │  │            1.979 Mitem/s │ 1.702 Mitem/s │ 1.909 Mitem/s │ 1.899 Mitem/s │         │
   │  ╰─ 10000     10.34 ms      │ 12.16 ms      │ 10.81 ms      │ 11.01 ms      │ 28      │ 28
   │               966.9 Kitem/s │ 822.1 Kitem/s │ 924.8 Kitem/s │ 907.8 Kitem/s │         │
   ├─ fail_fast                  │               │               │               │         │
   │  ├─ 1         239.7 ns      │ 3.085 µs      │ 250.7 ns      │ 290.9 ns      │ 100     │ 100
   │  │            4.171 Mitem/s │ 324 Kitem/s   │ 3.988 Mitem/s │ 3.436 Mitem/s │         │
   │  ├─ 10        731.7 ns      │ 2.413 µs      │ 781.2 ns      │ 800.6 ns      │ 100     │ 100
   │  │            13.66 Mitem/s │ 4.142 Mitem/s │ 12.8 Mitem/s  │ 12.49 Mitem/s │         │
   │  ├─ 100       8.284 µs      │ 15.29 µs      │ 8.56 µs       │ 8.665 µs      │ 100     │ 100
   │  │            12.07 Mitem/s │ 6.536 Mitem/s │ 11.68 Mitem/s │ 11.54 Mitem/s │         │
   │  ├─ 1000      77.84 µs      │ 96.36 µs      │ 78.67 µs      │ 80.29 µs      │ 100     │ 100
   │  │            12.84 Mitem/s │ 10.37 Mitem/s │ 12.71 Mitem/s │ 12.45 Mitem/s │         │
   │  ╰─ 10000     785.4 µs      │ 1.113 ms      │ 799.1 µs      │ 809.8 µs      │ 100     │ 100
   │               12.73 Mitem/s │ 8.978 Mitem/s │ 12.51 Mitem/s │ 12.34 Mitem/s │         │
   ╰─ valid                      │               │               │               │         │
      ├─ 1         172.5 ns      │ 192.6 ns      │ 181.9 ns      │ 182.2 ns      │ 100     │ 1600
      │            5.795 Mitem/s │ 5.191 Mitem/s │ 5.496 Mitem/s │ 5.487 Mitem/s │         │
      ├─ 10        708.5 ns      │ 766.2 ns      │ 729.8 ns      │ 730.7 ns      │ 100     │ 400
      │            14.11 Mitem/s │ 13.05 Mitem/s │ 13.7 Mitem/s  │ 13.68 Mitem/s │         │
      ├─ 100       8.665 µs      │ 13.86 µs      │ 8.836 µs      │ 8.928 µs      │ 100     │ 100
      │            11.53 Mitem/s │ 7.212 Mitem/s │ 11.31 Mitem/s │ 11.2 Mitem/s  │         │
      ├─ 1000      81.19 µs      │ 102.2 µs      │ 81.73 µs      │ 82.68 µs      │ 100     │ 100
      │            12.31 Mitem/s │ 9.781 Mitem/s │ 12.23 Mitem/s │ 12.09 Mitem/s │         │
      ╰─ 10000     802.6 µs      │ 882.3 µs      │ 820.2 µs      │ 822.3 µs      │ 100     │ 100
                   12.45 Mitem/s │ 11.33 Mitem/s │ 12.19 Mitem/s │ 12.15 Mitem/s │         │
```

### fullswap

```text
counts (one untimed call each)
size          n input        permits         polls  started  errors
xsmall        1 valid        unbounded           2        1       0
xsmall        1 valid        limit-64            2        1       0
xsmall        1 valid        limit-4             2        1       0
xsmall        1 fail-fast    unbounded           2        1       1
xsmall        1 fail-fast    limit-64            2        1       1
xsmall        1 fail-fast    limit-4             2        1       1
xsmall        1 collect-all  unbounded           2        1       1
xsmall        1 collect-all  limit-64            2        1       1
xsmall        1 collect-all  limit-4             2        1       1
small        10 valid        unbounded           6       10       0
small        10 valid        limit-64            6       10       0
small        10 valid        limit-4             4       10       0
small        10 fail-fast    unbounded           6       10       1
small        10 fail-fast    limit-64            6       10       1
small        10 fail-fast    limit-4             4        7       1
small        10 collect-all  unbounded           6       10       4
small        10 collect-all  limit-64            6       10       4
small        10 collect-all  limit-4             4       10       4
medium      100 valid        unbounded          51      100       0
medium      100 valid        limit-64           34      100       0
medium      100 valid        limit-4             4      100       0
medium      100 fail-fast    unbounded          51      100       1
medium      100 fail-fast    limit-64           33       64       1
medium      100 fail-fast    limit-4             4       52       1
medium      100 collect-all  unbounded          51      100      13
medium      100 collect-all  limit-64           34      100      13
medium      100 collect-all  limit-4             4      100      13
large      1000 valid        unbounded         501     1000       0
large      1000 valid        limit-64           34     1000       0
large      1000 valid        limit-4             4     1000       0
large      1000 fail-fast    unbounded         501     1000       1
large      1000 fail-fast    limit-64           34      502       1
large      1000 fail-fast    limit-4             4      502       1
large      1000 collect-all  unbounded         501     1000     103
large      1000 collect-all  limit-64           34     1000     103
large      1000 collect-all  limit-4             4     1000     103
extreme   10000 valid        unbounded        5001    10000       0
extreme   10000 valid        limit-64           34    10000       0
extreme   10000 valid        limit-4             4    10000       0
extreme   10000 fail-fast    unbounded        5001    10000       1
extreme   10000 fail-fast    limit-64           34     5002       1
extreme   10000 fail-fast    limit-4             4     5002       1
extreme   10000 collect-all  unbounded        5001    10000    1003
extreme   10000 collect-all  limit-64           34    10000    1003
extreme   10000 collect-all  limit-4             4    10000    1003

scaling            fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ limit_4                       │               │               │               │         │
│  ├─ collect_all                │               │               │               │         │
│  │  ├─ 1         841.7 ns      │ 5.108 µs      │ 891.7 ns      │ 947.8 ns      │ 100     │ 100
│  │  │            1.187 Mitem/s │ 195.7 Kitem/s │ 1.121 Mitem/s │ 1.055 Mitem/s │         │
│  │  ├─ 10        5.279 µs      │ 10.38 µs      │ 5.505 µs      │ 5.582 µs      │ 100     │ 100
│  │  │            1.894 Mitem/s │ 962.5 Kitem/s │ 1.816 Mitem/s │ 1.791 Mitem/s │         │
│  │  ├─ 100       54.21 µs      │ 81.32 µs      │ 55.99 µs      │ 57.42 µs      │ 100     │ 100
│  │  │            1.844 Mitem/s │ 1.229 Mitem/s │ 1.785 Mitem/s │ 1.741 Mitem/s │         │
│  │  ├─ 1000      525.8 µs      │ 612.7 µs      │ 560.1 µs      │ 558.6 µs      │ 100     │ 100
│  │  │            1.901 Mitem/s │ 1.631 Mitem/s │ 1.785 Mitem/s │ 1.789 Mitem/s │         │
│  │  ╰─ 10000     8.23 ms       │ 9.579 ms      │ 8.623 ms      │ 8.663 ms      │ 35      │ 35
│  │               1.215 Mitem/s │ 1.043 Mitem/s │ 1.159 Mitem/s │ 1.154 Mitem/s │         │
│  ├─ fail_fast                  │               │               │               │         │
│  │  ├─ 1         320.7 ns      │ 3.455 µs      │ 340.7 ns      │ 380.4 ns      │ 100     │ 100
│  │  │            3.117 Mitem/s │ 289.3 Kitem/s │ 2.934 Mitem/s │ 2.628 Mitem/s │         │
│  │  ├─ 10        1.873 µs      │ 3.475 µs      │ 1.963 µs      │ 1.982 µs      │ 100     │ 100
│  │  │            5.336 Mitem/s │ 2.877 Mitem/s │ 5.092 Mitem/s │ 5.044 Mitem/s │         │
│  │  ├─ 100       18.39 µs      │ 44.55 µs      │ 18.73 µs      │ 19.23 µs      │ 100     │ 100
│  │  │            5.436 Mitem/s │ 2.244 Mitem/s │ 5.336 Mitem/s │ 5.199 Mitem/s │         │
│  │  ├─ 1000      183.2 µs      │ 207.5 µs      │ 187.1 µs      │ 188.7 µs      │ 100     │ 100
│  │  │            5.456 Mitem/s │ 4.817 Mitem/s │ 5.344 Mitem/s │ 5.297 Mitem/s │         │
│  │  ╰─ 10000     1.888 ms      │ 2.257 ms      │ 1.961 ms      │ 1.974 ms      │ 100     │ 100
│  │               5.295 Mitem/s │ 4.429 Mitem/s │ 5.098 Mitem/s │ 5.063 Mitem/s │         │
│  ╰─ valid                      │               │               │               │         │
│     ├─ 1         261.5 ns      │ 284 ns        │ 267.7 ns      │ 268.7 ns      │ 100     │ 800
│     │            3.824 Mitem/s │ 3.521 Mitem/s │ 3.734 Mitem/s │ 3.721 Mitem/s │         │
│     ├─ 10        1.872 µs      │ 2.453 µs      │ 1.963 µs      │ 1.994 µs      │ 100     │ 100
│     │            5.339 Mitem/s │ 4.075 Mitem/s │ 5.092 Mitem/s │ 5.013 Mitem/s │         │
│     ├─ 100       21.61 µs      │ 27.41 µs      │ 21.96 µs      │ 22.12 µs      │ 100     │ 100
│     │            4.627 Mitem/s │ 3.648 Mitem/s │ 4.553 Mitem/s │ 4.519 Mitem/s │         │
│     ├─ 1000      218.5 µs      │ 245.8 µs      │ 222.7 µs      │ 223.6 µs      │ 100     │ 100
│     │            4.574 Mitem/s │ 4.066 Mitem/s │ 4.488 Mitem/s │ 4.472 Mitem/s │         │
│     ╰─ 10000     2.204 ms      │ 2.452 ms      │ 2.308 ms      │ 2.307 ms      │ 100     │ 100
│                  4.536 Mitem/s │ 4.077 Mitem/s │ 4.332 Mitem/s │ 4.333 Mitem/s │         │
├─ limit_64                      │               │               │               │         │
│  ├─ collect_all                │               │               │               │         │
│  │  ├─ 1         900.7 ns      │ 9.246 µs      │ 966.7 ns      │ 1.06 µs       │ 100     │ 100
│  │  │            1.11 Mitem/s  │ 108.1 Kitem/s │ 1.034 Mitem/s │ 943.1 Kitem/s │         │
│  │  ├─ 10        5.078 µs      │ 9.777 µs      │ 5.268 µs      │ 5.337 µs      │ 100     │ 100
│  │  │            1.968 Mitem/s │ 1.022 Mitem/s │ 1.897 Mitem/s │ 1.873 Mitem/s │         │
│  │  ├─ 100       47.56 µs      │ 59.69 µs      │ 48.34 µs      │ 49.41 µs      │ 100     │ 100
│  │  │            2.102 Mitem/s │ 1.675 Mitem/s │ 2.068 Mitem/s │ 2.023 Mitem/s │         │
│  │  ├─ 1000      523.1 µs      │ 594.7 µs      │ 538.1 µs      │ 540.7 µs      │ 100     │ 100
│  │  │            1.911 Mitem/s │ 1.681 Mitem/s │ 1.858 Mitem/s │ 1.849 Mitem/s │         │
│  │  ╰─ 10000     8.048 ms      │ 9.563 ms      │ 8.389 ms      │ 8.451 ms      │ 36      │ 36
│  │               1.242 Mitem/s │ 1.045 Mitem/s │ 1.192 Mitem/s │ 1.183 Mitem/s │         │
│  ├─ fail_fast                  │               │               │               │         │
│  │  ├─ 1         320.7 ns      │ 3.746 µs      │ 340.7 ns      │ 383.3 ns      │ 100     │ 100
│  │  │            3.117 Mitem/s │ 266.8 Kitem/s │ 2.934 Mitem/s │ 2.608 Mitem/s │         │
│  │  ├─ 10        1.432 µs      │ 2.223 µs      │ 1.492 µs      │ 1.509 µs      │ 100     │ 100
│  │  │            6.979 Mitem/s │ 4.496 Mitem/s │ 6.699 Mitem/s │ 6.623 Mitem/s │         │
│  │  ├─ 100       14.61 µs      │ 21.43 µs      │ 14.83 µs      │ 15.02 µs      │ 100     │ 100
│  │  │            6.841 Mitem/s │ 4.664 Mitem/s │ 6.739 Mitem/s │ 6.657 Mitem/s │         │
│  │  ├─ 1000      179.3 µs      │ 246 µs        │ 182.3 µs      │ 185 µs        │ 100     │ 100
│  │  │            5.576 Mitem/s │ 4.064 Mitem/s │ 5.485 Mitem/s │ 5.403 Mitem/s │         │
│  │  ╰─ 10000     1.868 ms      │ 2.177 ms      │ 1.947 ms      │ 1.952 ms      │ 100     │ 100
│  │               5.352 Mitem/s │ 4.591 Mitem/s │ 5.134 Mitem/s │ 5.122 Mitem/s │         │
│  ╰─ valid                      │               │               │               │         │
│     ├─ 1         264 ns        │ 305.3 ns      │ 270.2 ns      │ 279.4 ns      │ 100     │ 800
│     │            3.787 Mitem/s │ 3.274 Mitem/s │ 3.7 Mitem/s   │ 3.578 Mitem/s │         │
│     ├─ 10        1.557 µs      │ 4.072 µs      │ 1.592 µs      │ 1.619 µs      │ 100     │ 200
│     │            6.421 Mitem/s │ 2.455 Mitem/s │ 6.278 Mitem/s │ 6.176 Mitem/s │         │
│     ├─ 100       17.33 µs      │ 21 µs         │ 17.68 µs      │ 17.74 µs      │ 100     │ 100
│     │            5.769 Mitem/s │ 4.759 Mitem/s │ 5.655 Mitem/s │ 5.634 Mitem/s │         │
│     ├─ 1000      213.3 µs      │ 232.4 µs      │ 214.9 µs      │ 216.6 µs      │ 100     │ 100
│     │            4.686 Mitem/s │ 4.301 Mitem/s │ 4.651 Mitem/s │ 4.616 Mitem/s │         │
│     ╰─ 10000     2.19 ms       │ 2.632 ms      │ 2.301 ms      │ 2.305 ms      │ 100     │ 100
│                  4.566 Mitem/s │ 3.798 Mitem/s │ 4.344 Mitem/s │ 4.337 Mitem/s │         │
╰─ unbounded                     │               │               │               │         │
   ├─ collect_all                │               │               │               │         │
   │  ├─ 1         890.7 ns      │ 8.815 µs      │ 961.7 ns      │ 1.05 µs       │ 100     │ 100
   │  │            1.122 Mitem/s │ 113.4 Kitem/s │ 1.039 Mitem/s │ 952.2 Kitem/s │         │
   │  ├─ 10        4.848 µs      │ 9.286 µs      │ 5.059 µs      │ 5.133 µs      │ 100     │ 100
   │  │            2.062 Mitem/s │ 1.076 Mitem/s │ 1.976 Mitem/s │ 1.948 Mitem/s │         │
   │  ├─ 100       41.85 µs      │ 46.54 µs      │ 42.38 µs      │ 42.58 µs      │ 100     │ 100
   │  │            2.389 Mitem/s │ 2.148 Mitem/s │ 2.359 Mitem/s │ 2.348 Mitem/s │         │
   │  ├─ 1000      419.6 µs      │ 481.7 µs      │ 426.9 µs      │ 429.2 µs      │ 100     │ 100
   │  │            2.382 Mitem/s │ 2.075 Mitem/s │ 2.341 Mitem/s │ 2.329 Mitem/s │         │
   │  ╰─ 10000     6.362 ms      │ 8.679 ms      │ 6.882 ms      │ 7.061 ms      │ 43      │ 43
   │               1.571 Mitem/s │ 1.152 Mitem/s │ 1.452 Mitem/s │ 1.416 Mitem/s │         │
   ├─ fail_fast                  │               │               │               │         │
   │  ├─ 1         319.7 ns      │ 4.036 µs      │ 340.7 ns      │ 387 ns        │ 100     │ 100
   │  │            3.127 Mitem/s │ 247.7 Kitem/s │ 2.934 Mitem/s │ 2.583 Mitem/s │         │
   │  ├─ 10        1.331 µs      │ 2.113 µs      │ 1.372 µs      │ 1.388 µs      │ 100     │ 100
   │  │            7.508 Mitem/s │ 4.73 Mitem/s  │ 7.284 Mitem/s │ 7.204 Mitem/s │         │
   │  ├─ 100       12.65 µs      │ 18.04 µs      │ 12.84 µs      │ 12.94 µs      │ 100     │ 100
   │  │            7.902 Mitem/s │ 5.542 Mitem/s │ 7.785 Mitem/s │ 7.722 Mitem/s │         │
   │  ├─ 1000      123.2 µs      │ 190.7 µs      │ 127.2 µs      │ 130.4 µs      │ 100     │ 100
   │  │            8.116 Mitem/s │ 5.241 Mitem/s │ 7.856 Mitem/s │ 7.665 Mitem/s │         │
   │  ╰─ 10000     1.236 ms      │ 1.356 ms      │ 1.256 ms      │ 1.261 ms      │ 100     │ 100
   │               8.086 Mitem/s │ 7.371 Mitem/s │ 7.958 Mitem/s │ 7.925 Mitem/s │         │
   ╰─ valid                      │               │               │               │         │
      ├─ 1         281.5 ns      │ 320.3 ns      │ 292.8 ns      │ 295.1 ns      │ 100     │ 800
      │            3.552 Mitem/s │ 3.121 Mitem/s │ 3.415 Mitem/s │ 3.388 Mitem/s │         │
      ├─ 10        1.377 µs      │ 1.532 µs      │ 1.417 µs      │ 1.424 µs      │ 100     │ 200
      │            7.26 Mitem/s  │ 6.524 Mitem/s │ 7.055 Mitem/s │ 7.02 Mitem/s  │         │
      ├─ 100       13.14 µs      │ 17.94 µs      │ 13.33 µs      │ 13.42 µs      │ 100     │ 100
      │            7.608 Mitem/s │ 5.573 Mitem/s │ 7.499 Mitem/s │ 7.45 Mitem/s  │         │
      ├─ 1000      127.6 µs      │ 145 µs        │ 129.6 µs      │ 131 µs        │ 100     │ 100
      │            7.831 Mitem/s │ 6.895 Mitem/s │ 7.714 Mitem/s │ 7.628 Mitem/s │         │
      ╰─ 10000     1.292 ms      │ 1.66 ms       │ 1.313 ms      │ 1.319 ms      │ 100     │ 100
                   7.735 Mitem/s │ 6.021 Mitem/s │ 7.615 Mitem/s │ 7.578 Mitem/s │         │
```

### sync (this branch)

```text
     Running benches/scaling_sync.rs (target/release/build/vetter/0c61089a1851937f/out/scaling_sync-0c61089a1851937f)
Timer precision: 20 ns
scaling_sync           fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ failing_10_percent                │               │               │               │         │
│  ├─ all_derive                     │               │               │               │         │
│  │  ├─ 1             114.6 ns      │ 265.8 ns      │ 117.9 ns      │ 122.7 ns      │ 100     │ 3200
│  │  │                8.721 Mitem/s │ 3.761 Mitem/s │ 8.478 Mitem/s │ 8.147 Mitem/s │         │
│  │  ├─ 10            139.3 ns      │ 149.4 ns      │ 141.8 ns      │ 142 ns        │ 100     │ 1600
│  │  │                71.74 Mitem/s │ 66.91 Mitem/s │ 70.48 Mitem/s │ 70.39 Mitem/s │         │
│  │  ├─ 100           1.182 µs      │ 1.367 µs      │ 1.242 µs      │ 1.247 µs      │ 100     │ 200
│  │  │                84.58 Mitem/s │ 73.13 Mitem/s │ 80.49 Mitem/s │ 80.18 Mitem/s │         │
│  │  ├─ 1000          11.43 µs      │ 12.29 µs      │ 11.64 µs      │ 11.66 µs      │ 100     │ 100
│  │  │                87.48 Mitem/s │ 81.34 Mitem/s │ 85.89 Mitem/s │ 85.7 Mitem/s  │         │
│  │  ╰─ 10000         112.8 µs      │ 201.5 µs      │ 114.8 µs      │ 119 µs        │ 100     │ 100
│  │                   88.62 Mitem/s │ 49.6 Mitem/s  │ 87.04 Mitem/s │ 84 Mitem/s    │         │
│  ├─ all_sink                       │               │               │               │         │
│  │  ├─ 1             68 ns         │ 90.53 ns      │ 69.28 ns      │ 70.64 ns      │ 100     │ 3200
│  │  │                14.7 Mitem/s  │ 11.04 Mitem/s │ 14.43 Mitem/s │ 14.15 Mitem/s │         │
│  │  ├─ 10            87.4 ns       │ 181 ns        │ 88.34 ns      │ 89.71 ns      │ 100     │ 3200
│  │  │                114.4 Mitem/s │ 55.23 Mitem/s │ 113.1 Mitem/s │ 111.4 Mitem/s │         │
│  │  ├─ 100           831.2 ns      │ 1.056 µs      │ 851.3 ns      │ 866.6 ns      │ 100     │ 400
│  │  │                120.3 Mitem/s │ 94.62 Mitem/s │ 117.4 Mitem/s │ 115.3 Mitem/s │         │
│  │  ├─ 1000          7.673 µs      │ 11.2 µs       │ 7.824 µs      │ 7.895 µs      │ 100     │ 100
│  │  │                130.3 Mitem/s │ 89.27 Mitem/s │ 127.7 Mitem/s │ 126.6 Mitem/s │         │
│  │  ╰─ 10000         77.43 µs      │ 95.7 µs       │ 84.32 µs      │ 84.88 µs      │ 100     │ 100
│  │                   129.1 Mitem/s │ 104.4 Mitem/s │ 118.5 Mitem/s │ 117.8 Mitem/s │         │
│  ├─ first_derive                   │               │               │               │         │
│  │  ├─ 1             50.78 ns      │ 68.31 ns      │ 52.34 ns      │ 52.89 ns      │ 100     │ 3200
│  │  │                19.69 Mitem/s │ 14.63 Mitem/s │ 19.1 Mitem/s  │ 18.9 Mitem/s  │         │
│  │  ├─ 10            61.09 ns      │ 218.5 ns      │ 62.37 ns      │ 64.28 ns      │ 100     │ 3200
│  │  │                163.6 Mitem/s │ 45.74 Mitem/s │ 160.3 Mitem/s │ 155.5 Mitem/s │         │
│  │  ├─ 100           60.47 ns      │ 121.5 ns      │ 62.06 ns      │ 62.7 ns       │ 100     │ 3200
│  │  │                1.653 Gitem/s │ 822.8 Mitem/s │ 1.611 Gitem/s │ 1.594 Gitem/s │         │
│  │  ├─ 1000          57.34 ns      │ 110.2 ns      │ 59.86 ns      │ 74.02 ns      │ 100     │ 3200
│  │  │                17.43 Gitem/s │ 9.067 Gitem/s │ 16.7 Gitem/s  │ 13.5 Gitem/s  │         │
│  │  ╰─ 10000         58.45 ns      │ 61.58 ns      │ 59.23 ns      │ 59.27 ns      │ 100     │ 6400
│  │                   171 Gitem/s   │ 162.3 Gitem/s │ 168.8 Gitem/s │ 168.7 Gitem/s │         │
│  ╰─ first_sink                     │               │               │               │         │
│     ├─ 1             52.97 ns      │ 67.06 ns      │ 53.9 ns       │ 54.34 ns      │ 100     │ 3200
│     │                18.87 Mitem/s │ 14.91 Mitem/s │ 18.54 Mitem/s │ 18.39 Mitem/s │         │
│     ├─ 10            64.53 ns      │ 70.5 ns       │ 65.19 ns      │ 65.28 ns      │ 100     │ 3200
│     │                154.9 Mitem/s │ 141.8 Mitem/s │ 153.3 Mitem/s │ 153.1 Mitem/s │         │
│     ├─ 100           63.94 ns      │ 272.1 ns      │ 119.5 ns      │ 106.4 ns      │ 100     │ 3200
│     │                1.563 Gitem/s │ 367.4 Mitem/s │ 836.6 Mitem/s │ 939.2 Mitem/s │         │
│     ├─ 1000          60.47 ns      │ 66.12 ns      │ 61.72 ns      │ 61.83 ns      │ 100     │ 3200
│     │                16.53 Gitem/s │ 15.12 Gitem/s │ 16.2 Gitem/s  │ 16.17 Gitem/s │         │
│     ╰─ 10000         59.84 ns      │ 243.3 ns      │ 60.5 ns       │ 62.48 ns      │ 100     │ 3200
│                      167 Gitem/s   │ 41.09 Gitem/s │ 165.2 Gitem/s │ 160 Gitem/s   │         │
╰─ valid                             │               │               │               │         │
   ├─ all_derive                     │               │               │               │         │
   │  ├─ 1             11.17 ns      │ 11.41 ns      │ 11.22 ns      │ 11.22 ns      │ 100     │ 25600
   │  │                89.46 Mitem/s │ 87.58 Mitem/s │ 89.11 Mitem/s │ 89.05 Mitem/s │         │
   │  ├─ 10            47.64 ns      │ 100.2 ns      │ 47.79 ns      │ 49.86 ns      │ 100     │ 6400
   │  │                209.8 Mitem/s │ 99.74 Mitem/s │ 209.2 Mitem/s │ 200.5 Mitem/s │         │
   │  ├─ 100           428 ns        │ 992.8 ns      │ 428.1 ns      │ 434.2 ns      │ 100     │ 800
   │  │                233.6 Mitem/s │ 100.7 Mitem/s │ 233.5 Mitem/s │ 230.2 Mitem/s │         │
   │  ├─ 1000          4.177 µs      │ 4.217 µs      │ 4.187 µs      │ 4.191 µs      │ 100     │ 100
   │  │                239.3 Mitem/s │ 237 Mitem/s   │ 238.7 Mitem/s │ 238.5 Mitem/s │         │
   │  ╰─ 10000         41.91 µs      │ 55.94 µs      │ 42.15 µs      │ 43.18 µs      │ 100     │ 100
   │                   238.5 Mitem/s │ 178.7 Mitem/s │ 237.2 Mitem/s │ 231.5 Mitem/s │         │
   ├─ all_sink                       │               │               │               │         │
   │  ├─ 1             7.364 ns      │ 12.35 ns      │ 7.383 ns      │ 7.468 ns      │ 100     │ 51200
   │  │                135.7 Mitem/s │ 80.95 Mitem/s │ 135.4 Mitem/s │ 133.9 Mitem/s │         │
   │  ├─ 10            40.28 ns      │ 41.08 ns      │ 40.29 ns      │ 40.37 ns      │ 100     │ 6400
   │  │                248.2 Mitem/s │ 243.4 Mitem/s │ 248.1 Mitem/s │ 247.7 Mitem/s │         │
   │  ├─ 100           374.1 ns      │ 376.7 ns      │ 375.5 ns      │ 375.5 ns      │ 100     │ 800
   │  │                267.2 Mitem/s │ 265.4 Mitem/s │ 266.3 Mitem/s │ 266.2 Mitem/s │         │
   │  ├─ 1000          3.675 µs      │ 3.726 µs      │ 3.686 µs      │ 3.688 µs      │ 100     │ 100
   │  │                272 Mitem/s   │ 268.3 Mitem/s │ 271.2 Mitem/s │ 271.1 Mitem/s │         │
   │  ╰─ 10000         36.6 µs       │ 46.35 µs      │ 36.86 µs      │ 37.19 µs      │ 100     │ 100
   │                   273.1 Mitem/s │ 215.7 Mitem/s │ 271.2 Mitem/s │ 268.8 Mitem/s │         │
   ├─ first_derive                   │               │               │               │         │
   │  ├─ 1             4.155 ns      │ 13.33 ns      │ 4.155 ns      │ 4.473 ns      │ 100     │ 51200
   │  │                240.6 Mitem/s │ 75 Mitem/s    │ 240.6 Mitem/s │ 223.5 Mitem/s │         │
   │  ├─ 10            28.94 ns      │ 29.1 ns       │ 29.02 ns      │ 29.03 ns      │ 100     │ 12800
   │  │                345.5 Mitem/s │ 343.5 Mitem/s │ 344.5 Mitem/s │ 344.4 Mitem/s │         │
   │  ├─ 100           275.2 ns      │ 276.6 ns      │ 275.2 ns      │ 275.4 ns      │ 100     │ 800
   │  │                363.3 Mitem/s │ 361.4 Mitem/s │ 363.3 Mitem/s │ 363 Mitem/s   │         │
   │  ├─ 1000          2.684 µs      │ 2.704 µs      │ 2.694 µs      │ 2.694 µs      │ 100     │ 100
   │  │                372.4 Mitem/s │ 369.7 Mitem/s │ 371 Mitem/s   │ 371.1 Mitem/s │         │
   │  ╰─ 10000         26.93 µs      │ 34.44 µs      │ 27.13 µs      │ 27.27 µs      │ 100     │ 100
   │                   371.1 Mitem/s │ 290.3 Mitem/s │ 368.4 Mitem/s │ 366.6 Mitem/s │         │
   ╰─ first_sink                     │               │               │               │         │
      ├─ 1             4.643 ns      │ 15.05 ns      │ 4.645 ns      │ 4.754 ns      │ 100     │ 51200
      │                215.3 Mitem/s │ 66.42 Mitem/s │ 215.2 Mitem/s │ 210.3 Mitem/s │         │
      ├─ 10            31.83 ns      │ 33.56 ns      │ 31.84 ns      │ 31.96 ns      │ 100     │ 6400
      │                314.1 Mitem/s │ 297.9 Mitem/s │ 314 Mitem/s   │ 312.8 Mitem/s │         │
      ├─ 100           299 ns        │ 300.3 ns      │ 299.6 ns      │ 299.6 ns      │ 100     │ 800
      │                334.4 Mitem/s │ 332.9 Mitem/s │ 333.6 Mitem/s │ 333.6 Mitem/s │         │
      ├─ 1000          2.934 µs      │ 6.391 µs      │ 2.944 µs      │ 2.975 µs      │ 100     │ 100
      │                340.7 Mitem/s │ 156.4 Mitem/s │ 339.5 Mitem/s │ 336 Mitem/s   │         │
      ╰─ 10000         29.42 µs      │ 46.66 µs      │ 29.52 µs      │ 30.2 µs       │ 100     │ 100
                       339.8 Mitem/s │ 214.2 Mitem/s │ 338.6 Mitem/s │ 331 Mitem/s   │         │
```
