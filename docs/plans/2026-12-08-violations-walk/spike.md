# Violations walk: spike results (T2)

Plan: [`plan.md`](plan.md). Benches: `benches/spike.rs` (removed in T4) and `benches/validate.rs`.

**Decision:** the `&mut dyn FnMut` sink (the user, 2026-12-08). T3 builds `violations_in` on it.

## Verdict

**Pass.** On valid input the `&mut dyn FnMut` sink is within the plan's ~10% of today's derive in
every row: fail-fast +3% (flat) and +1% (nested), collect-all -8% and -38% (it is faster). With
failures it stays within +10% fail-fast and is 10-38% faster collecting. The chain iterator
misses the threshold by a wide margin on valid input (+82% to +141%) and the state machine too
(+14% to +80%). The `impl FnMut`
sink performs like the dyn sink but does not compile for recursive types (below).

## Setup

- Machine: AMD Ryzen 7 5800H, 62 GiB, Linux 7.3.5 (CachyOS). Load average about 1.3 during the
  runs (a quiet machine was not guaranteed; other processes were running).
- Toolchain: rustc 1.100.1, divan 0.1.21, `bench` profile (optimized), `--all-features`. Built
  on master's async machinery: this branch does not have T1's `futures-util`/`async-lock`.
- Command: `just bench` (`cargo bench --all-features --benches`) once as the gate; the numbers
  below come from three runs of the built spike binary with `DIVAN_MIN_TIME=0.4
  DIVAN_SAMPLE_COUNT=200 <bin> --bench`, one after another, and are the median of the three runs'
  medians. Timer precision is 20 ns, so rows near 20 ns are about 1-2 timer ticks apart.
- Spread: the three runs' medians differ by 20% or less in most rows (up to 33% in `all_chain` /
  Server / One, 24% in `first_dyn_sink` / CreateOrder / Valid). Treat differences under ~10% as
  noise.
- Fixtures (`benches/fixtures/`): flat is `Server` (three field rules, a `with` function, a nested
  `Option<Tls>` with two rules, an `async_using` host); nested is `CreateOrder` (a 16-line
  `Vec<Item>` with a `length` rule on the vec and two rules per line, an `Option` coupon with a
  `with` function, an `async_using` SKU). The sync walks ignore `async_using`. Unlike
  `tests/order.rs`, lines carry no sync `using` validator (so the hand-written walks need no
  context resolution). Inputs: *Valid*; *One* (one violation mid-walk: `port` 0, or line 8's
  quantity 0); *Many* (every sync rule fails: 5 violations flat, 33 nested).
- Hand-written walks (`benches/spike/{flat,nested}.rs`) mirror the derive's output: the same rule
  tables, `ValidationError::from_entry`, `.map_errors(code, unavailable).at(Segment::Field(..))`
  for nested fields, and the `Vec` forward impl's `.at(Segment::Index(i))`. Every design's
  first and collect-all output is compared with the derive's (display text, kind, rule, path,
  order) on every input at startup, `assert_eq!` in `main`, so the benches panic if a walk drifts.
- The chain iterator is lazy (`once_with(..).flatten()` per rule), so a first-violation walk does
  not evaluate later rules; an eager `Option::then` chain would. The state machine has one enum-like
  step per field and an inner iterator for the nested value.
- Compile-cost proxy: `cargo llvm-lines` is not installed, so none was measured.

## Results

Median per call, nanoseconds; the percentage is against the derive in the same row (negative is
faster). Source: `benches/spike.rs`.

### First violation (fail-fast)

| Fixture | Input | derive (today) | `&mut dyn` sink | `impl FnMut` sink | chain `Iterator` | state-machine `Iterator` |
|---|---|---:|---:|---:|---:|---:|
| Server | Valid | 19.5 | 20.0 (+3%) | 19.5 (+0%) | 38.4 (+97%) | 22.2 (+14%) |
| Server | One | 34.0 | 36.9 (+8%) | 35.3 (+4%) | 40.6 (+19%) | 36.2 (+6%) |
| Server | Many | 29.8 | 32.3 (+8%) | 30.8 (+3%) | 34.8 (+17%) | 31.4 (+5%) |
| CreateOrder | Valid | 61.3 | 61.6 (+1%) | 78.1 (+27%) | 147.5 (+141%) | 110.2 (+80%) |
| CreateOrder | One | 77.7 | 85.8 (+10%) | 88.0 (+13%) | 130.0 (+67%) | 109.0 (+40%) |
| CreateOrder | Many | 51.7 | 56.4 (+9%) | 56.1 (+8%) | 60.5 (+17%) | 56.7 (+10%) |

### Collect all

| Fixture | Input | derive (today) | `&mut dyn` sink | `impl FnMut` sink | chain `Iterator` | state-machine `Iterator` |
|---|---|---:|---:|---:|---:|---:|
| Server | Valid | 22.2 | 20.5 (-8%) | 20.3 (-9%) | 50.5 (+127%) | 35.3 (+59%) |
| Server | One | 54.8 | 49.2 (-10%) | 57.7 (+5%) | 82.4 (+50%) | 68.6 (+25%) |
| Server | Many | 240.7 | 209.7 (-13%) | 209.7 (-13%) | 249.7 (+4%) | 229.7 (-5%) |
| CreateOrder | Valid | 93.4 | 58.1 (-38%) | 82.4 (-12%) | 170.0 (+82%) | 118.4 (+27%) |
| CreateOrder | One | 192.0 | 118.7 (-38%) | 123.1 (-36%) | 228.3 (+19%) | 164.4 (-14%) |
| CreateOrder | Many | 2214.0 | 1822.0 (-18%) | 1792.0 (-19%) | 2003.0 (-10%) | 1932.0 (-13%) |

Reading the table:

- The dyn sink pays one virtual call per violation and none on success, as the plan predicted;
  on valid input it is the derive's speed.
- Collect-all is faster than today's derive because the derive builds a `ValidationErrors` per
  nested value and per element, then appends it; a sink pushes into one.
- The iterator designs pay for laziness on the success path even where nothing fails: `once_with`
  and per-element inner iterators cost 2-3x on valid input, and the state machine carries the
  inner iterator's state.

## Recursive types

A recursive type (`struct Node { weight: u32, children: Vec<Node> }`) validates today (hand-written impls only; the derive rejects it). Probed in a
scratch crate (no vetter; hand-written `Node`, rustc 1.91 and 1.100 give the same errors). The
probe code is the commented-out block at the end of `benches/spike.rs`.

| Design | Result |
|---|---|
| `impl Iterator`, trait method (RPITIT), used in a function | `error[E0275]: overflow evaluating the requirement `impl Iterator<Item = Error> == _`` |
| `impl Iterator`, inherent method | `error[E0720]: cannot resolve opaque type` (at `pub fn chain(&self) -> impl Iterator<Item = Error>`) |
| named state-machine iterator holding its inner machine | `error[E0072]: recursive type `NodeIter` has infinite size` (`current: Option<NodeIter<'a>>`, "recursive without indirection") |
| sink as `impl FnMut` | `error: reached the recursion limit while instantiating `Node::walk::<{closure@src/lib.rs:26:67: 26:70}>`` |
| sink as `&mut dyn FnMut` | compiles and builds |

Differences from the plan's table: the `impl FnMut` error appears only when the walk is
instantiated (a `cargo check` of the definition alone passes; a caller or `cargo build` is needed),
and the `impl Iterator` error is E0275 for the trait form (the one a `Validate` method would be)
and E0720 for an inherent method.

## Baseline of `benches/validate.rs`

The permanent suite, on master's async machinery (T1 was dropped; see plan.md Deviations). One run, same settings;
medians are in the raw output below. Sync `validate` is 18-70 ns; `validate_all` is 22 ns to 2.2 us;
the async walks cost 50 ns to 11 us, `validate_all_async` about 7-11 us on every nested input
(16 ready async checks through the joins and the hand-written semaphore).

## Appendix: raw divan output

### Spike, run 1

```text
Timer precision: 20 ns
spike                  fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ all_chain                         │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.833 µs      │ 38.41 µs      │ 2.022 µs      │ 2.054 µs      │ 148712  │ 148712
│  │  ├─ One           216.3 ns      │ 2.28 µs       │ 232.6 ns      │ 236 ns        │ 97290   │ 1556640
│  │  ╰─ Valid         162.5 ns      │ 3.73 µs       │ 172.6 ns      │ 173.5 ns      │ 266788  │ 2134304
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          209.7 ns      │ 40 µs         │ 249.7 ns      │ 251.7 ns      │ 1010612 │ 1010612
│     ├─ One           79.25 ns      │ 1.723 µs      │ 82.37 ns      │ 84.88 ns      │ 240660  │ 3850560
│     ╰─ Valid         46.55 ns      │ 546.7 ns      │ 50.31 ns      │ 50.85 ns      │ 114280  │ 7313920
├─ all_derive                        │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          2.022 µs      │ 871.8 µs      │ 2.214 µs      │ 2.258 µs      │ 139454  │ 139454
│  │  ├─ One           171.3 ns      │ 2.146 µs      │ 187.6 ns      │ 191.7 ns      │ 116789  │ 1868624
│  │  ╰─ Valid         86.16 ns      │ 676.6 ns      │ 92.12 ns      │ 93.29 ns      │ 126625  │ 4052000
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          219.7 ns      │ 21.74 µs      │ 240.7 ns      │ 249.1 ns      │ 1019356 │ 1019356
│     ├─ One           51.69 ns      │ 2.218 µs      │ 54.81 ns      │ 55.83 ns      │ 330298  │ 5284768
│     ╰─ Valid         20.96 ns      │ 270.6 ns      │ 22.3 ns       │ 22.6 ns       │ 121947  │ 15609216
├─ all_dyn_sink                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.702 µs      │ 31.86 µs      │ 1.822 µs      │ 1.831 µs      │ 165269  │ 165269
│  │  ├─ One           111.5 ns      │ 1.064 µs      │ 122.4 ns      │ 122.7 ns      │ 83477   │ 2671264
│  │  ╰─ Valid         54.37 ns      │ 565.6 ns      │ 58.3 ns       │ 58.99 ns      │ 98651   │ 6313664
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          189.7 ns      │ 22.63 µs      │ 209.7 ns      │ 216.3 ns      │ 1117152 │ 1117152
│     ├─ One           44.81 ns      │ 1.385 µs      │ 48.56 ns      │ 48.98 ns      │ 366726  │ 5867616
│     ╰─ Valid         19.31 ns      │ 158.1 ns      │ 20.57 ns      │ 20.84 ns      │ 132421  │ 16949888
├─ all_generic_sink                  │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.652 µs      │ 22.67 µs      │ 1.783 µs      │ 1.794 µs      │ 167395  │ 167395
│  │  ├─ One           121.1 ns      │ 1.21 µs       │ 123.1 ns      │ 124 ns        │ 173400  │ 2774400
│  │  ╰─ Valid         81.75 ns      │ 631.8 ns      │ 82.41 ns      │ 83.02 ns      │ 141844  │ 4539008
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          189.7 ns      │ 29.01 µs      │ 209.7 ns      │ 213.1 ns      │ 1109985 │ 1109985
│     ├─ One           54.84 ns      │ 1.588 µs      │ 58.91 ns      │ 59.17 ns      │ 147457  │ 4718624
│     ╰─ Valid         19.08 ns      │ 248.2 ns      │ 20.33 ns      │ 20.4 ns       │ 135105  │ 17293440
├─ all_machine                       │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.792 µs      │ 20.65 µs      │ 1.932 µs      │ 1.944 µs      │ 157034  │ 157034
│  │  ├─ One           151.8 ns      │ 1.727 µs      │ 165 ns        │ 166.6 ns      │ 134148  │ 2146368
│  │  ╰─ Valid         108.3 ns      │ 930.5 ns      │ 118.7 ns      │ 119.8 ns      │ 100385  │ 3212320
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          199.7 ns      │ 25.84 µs      │ 229.7 ns      │ 233.2 ns      │ 1057234 │ 1057234
│     ├─ One           73.62 ns      │ 627.1 ns      │ 78.97 ns      │ 79.28 ns      │ 119912  │ 3837184
│     ╰─ Valid         32.76 ns      │ 493.4 ns      │ 35.28 ns      │ 35.59 ns      │ 158930  │ 10171520
├─ first_chain                       │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          59.56 ns      │ 711 ns        │ 61.75 ns      │ 63.71 ns      │ 150336  │ 4810752
│  │  ├─ One           121.2 ns      │ 884.5 ns      │ 135.9 ns      │ 135.8 ns      │ 80972   │ 2591104
│  │  ╰─ Valid         136.2 ns      │ 1.712 µs      │ 146.8 ns      │ 147.1 ns      │ 160449  │ 2567184
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          33.25 ns      │ 724.2 ns      │ 35.75 ns      │ 35.98 ns      │ 229685  │ 7349920
│     ├─ One           39.03 ns      │ 380.4 ns      │ 41.39 ns      │ 41.7 ns       │ 100834  │ 6453376
│     ╰─ Valid         37.94 ns      │ 325.9 ns      │ 38.41 ns      │ 38.65 ns      │ 144600  │ 9254400
├─ first_derive                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          48.25 ns      │ 614.9 ns      │ 51.72 ns      │ 52.19 ns      │ 175497  │ 5615904
│  │  ├─ One           71.44 ns      │ 1.14 µs       │ 78.31 ns      │ 79.63 ns      │ 127401  │ 4076832
│  │  ╰─ Valid         59.53 ns      │ 717 ns        │ 64.25 ns      │ 65.17 ns      │ 175623  │ 5619936
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          27.28 ns      │ 825.3 ns      │ 29.81 ns      │ 30.28 ns      │ 256909  │ 8221088
│     ├─ One           30.09 ns      │ 702.9 ns      │ 32.62 ns      │ 33.02 ns      │ 244152  │ 7812864
│     ╰─ Valid         18.06 ns      │ 206 ns        │ 19.32 ns      │ 19.62 ns      │ 133784  │ 17124352
├─ first_dyn_sink                    │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          52.34 ns      │ 1.13 µs       │ 57.06 ns      │ 57.92 ns      │ 161794  │ 5177408
│  │  ├─ One           78.34 ns      │ 805 ns        │ 85.84 ns      │ 86.2 ns       │ 118582  │ 3794624
│  │  ╰─ Valid         61.42 ns      │ 461.6 ns      │ 61.59 ns      │ 62.47 ns      │ 93042   │ 5954688
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          30.72 ns      │ 1.006 µs      │ 32.31 ns      │ 32.62 ns      │ 244333  │ 7818656
│     ├─ One           34.19 ns      │ 777.9 ns      │ 36.86 ns      │ 37.34 ns      │ 109852  │ 7030528
│     ╰─ Valid         18.53 ns      │ 218.9 ns      │ 19.87 ns      │ 20.08 ns      │ 131555  │ 16839040
├─ first_generic_sink                │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          50.78 ns      │ 915.1 ns      │ 56.09 ns      │ 56.43 ns      │ 165934  │ 5309888
│  │  ├─ One           77.09 ns      │ 1.172 µs      │ 87.41 ns      │ 87.13 ns      │ 117565  │ 3762080
│  │  ╰─ Valid         68.31 ns      │ 1.125 µs      │ 73.31 ns      │ 73.85 ns      │ 155979  │ 4991328
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          28.22 ns      │ 737 ns        │ 30.75 ns      │ 31.29 ns      │ 255439  │ 8174048
│     ├─ One           32.92 ns      │ 391.2 ns      │ 35.59 ns      │ 36.05 ns      │ 112149  │ 7177536
│     ╰─ Valid         18.06 ns      │ 271.2 ns      │ 19.4 ns       │ 19.56 ns      │ 133206  │ 17050368
╰─ first_machine                     │               │               │               │         │
   ├─ CreateOrder                    │               │               │               │         │
   │  ├─ Many          51.72 ns      │ 752.3 ns      │ 56.72 ns      │ 57.5 ns       │ 162906  │ 5212992
   │  ├─ One           102.7 ns      │ 1.034 µs      │ 109 ns        │ 110.4 ns      │ 96438   │ 3086016
   │  ╰─ Valid         98.97 ns      │ 1.271 µs      │ 110.2 ns      │ 110.6 ns      │ 107125  │ 3428000
   ╰─ Server                         │               │               │               │         │
      ├─ Many          28.56 ns      │ 560.7 ns      │ 31.37 ns      │ 31.51 ns      │ 251078  │ 8034496
      ├─ One           33.87 ns      │ 372.3 ns      │ 36.53 ns      │ 36.75 ns      │ 110168  │ 7050752
      ╰─ Valid         20.56 ns      │ 200.5 ns      │ 22.13 ns      │ 22.35 ns      │ 120084  │ 15370752

```

### Spike, run 2

```text
Timer precision: 20 ns
spike                  fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ all_chain                         │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.802 µs      │ 19.42 µs      │ 1.993 µs      │ 2.003 µs      │ 152516  │ 152516
│  │  ├─ One           208.3 ns      │ 2.16 µs       │ 227.6 ns      │ 230.7 ns      │ 99324   │ 1589184
│  │  ╰─ Valid         158.7 ns      │ 1.138 µs      │ 170 ns        │ 171.5 ns      │ 139486  │ 2231776
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          229.7 ns      │ 23.51 µs      │ 269.7 ns      │ 273.7 ns      │ 955666  │ 955666
│     ├─ One           89.75 ns      │ 20.68 µs      │ 109.7 ns      │ 106.1 ns      │ 1875977 │ 1875977
│     ╰─ Valid         46.7 ns       │ 456.5 ns      │ 50.47 ns      │ 51.09 ns      │ 113732  │ 7278848
├─ all_derive                        │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          2.273 µs      │ 20.7 µs       │ 2.383 µs      │ 2.397 µs      │ 132640  │ 132640
│  │  ├─ One           176.9 ns      │ 2.186 µs      │ 193.1 ns      │ 197.8 ns      │ 113579  │ 1817264
│  │  ╰─ Valid         89.63 ns      │ 810.9 ns      │ 96.19 ns      │ 96.78 ns      │ 122338  │ 3914816
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          219.7 ns      │ 20.89 µs      │ 249.7 ns      │ 253.7 ns      │ 1003064 │ 1003064
│     ├─ One           60.16 ns      │ 1.284 µs      │ 65.5 ns       │ 66.48 ns      │ 138078  │ 4418496
│     ╰─ Valid         20.64 ns      │ 196.6 ns      │ 22.21 ns      │ 22.44 ns      │ 122989  │ 15742592
├─ all_dyn_sink                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.642 µs      │ 22.48 µs      │ 1.803 µs      │ 1.816 µs      │ 167324  │ 167324
│  │  ├─ One           109.6 ns      │ 1.071 µs      │ 118.7 ns      │ 119.2 ns      │ 86457   │ 2766624
│  │  ╰─ Valid         54.08 ns      │ 634.2 ns      │ 57.98 ns      │ 58.27 ns      │ 99878   │ 6392192
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          179.7 ns      │ 32 µs         │ 209.7 ns      │ 214.5 ns      │ 1129576 │ 1129576
│     ├─ One           44.81 ns      │ 1.297 µs      │ 49.19 ns      │ 49.78 ns      │ 367425  │ 5878800
│     ╰─ Valid         19.31 ns      │ 199.3 ns      │ 20.49 ns      │ 20.68 ns      │ 133399  │ 17075072
├─ all_generic_sink                  │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.632 µs      │ 41.33 µs      │ 1.803 µs      │ 1.815 µs      │ 167555  │ 167555
│  │  ├─ One           110.5 ns      │ 1.046 µs      │ 123.1 ns      │ 124.1 ns      │ 173365  │ 2773840
│  │  ╰─ Valid         73.63 ns      │ 1.227 µs      │ 78.34 ns      │ 79.83 ns      │ 147000  │ 4704000
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          199.7 ns      │ 29.27 µs      │ 210.7 ns      │ 218.8 ns      │ 1116727 │ 1116727
│     ├─ One           42.94 ns      │ 3.233 µs      │ 47.38 ns      │ 47.94 ns      │ 375360  │ 6005760
│     ╰─ Valid         19.08 ns      │ 193.9 ns      │ 20.34 ns      │ 20.6 ns       │ 133821  │ 17129088
├─ all_machine                       │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.812 µs      │ 26.99 µs      │ 1.962 µs      │ 1.979 µs      │ 155847  │ 155847
│  │  ├─ One           150.6 ns      │ 1.43 µs       │ 161.3 ns      │ 162.6 ns      │ 136917  │ 2190672
│  │  ╰─ Valid         105.8 ns      │ 1.001 µs      │ 115.2 ns      │ 116.9 ns      │ 102678  │ 3285696
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          209.7 ns      │ 30.33 µs      │ 239.7 ns      │ 242.3 ns      │ 1047447 │ 1047447
│     ├─ One           62.38 ns      │ 1.421 µs      │ 68.63 ns      │ 69.51 ns      │ 285211  │ 4563376
│     ╰─ Valid         31.36 ns      │ 305.7 ns      │ 33.56 ns      │ 33.96 ns      │ 165754  │ 10608256
├─ first_chain                       │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          51.06 ns      │ 1.629 µs      │ 60.5 ns       │ 60.01 ns      │ 328784  │ 5260544
│  │  ├─ One           126.2 ns      │ 932 ns        │ 130 ns        │ 131.5 ns      │ 83108   │ 2659456
│  │  ╰─ Valid         140 ns        │ 3.061 µs      │ 147.5 ns      │ 148.6 ns      │ 158960  │ 2543360
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          31.66 ns      │ 1.512 µs      │ 34.5 ns       │ 35.16 ns      │ 236455  │ 7566560
│     ├─ One           38.41 ns      │ 304.7 ns      │ 40.61 ns      │ 41.16 ns      │ 103763  │ 6640832
│     ╰─ Valid         36.38 ns      │ 430 ns        │ 38.41 ns      │ 38.78 ns      │ 144204  │ 9229056
├─ first_derive                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          50.16 ns      │ 1.588 µs      │ 53.28 ns      │ 53.69 ns      │ 172982  │ 5535424
│  │  ├─ One           69.88 ns      │ 1.136 µs      │ 75.81 ns      │ 76.98 ns      │ 130397  │ 4172704
│  │  ╰─ Valid         49.52 ns      │ 670.9 ns      │ 52.98 ns      │ 53.72 ns      │ 107073  │ 6852672
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          27.28 ns      │ 741.4 ns      │ 29.81 ns      │ 30.23 ns      │ 260861  │ 8347552
│     ├─ One           32.47 ns      │ 327.2 ns      │ 35.14 ns      │ 35.5 ns       │ 113943  │ 7292352
│     ╰─ Valid         19.31 ns      │ 254.9 ns      │ 19.48 ns      │ 19.69 ns      │ 133311  │ 17063808
├─ first_dyn_sink                    │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          51.72 ns      │ 723.9 ns      │ 56.41 ns      │ 56.95 ns      │ 163691  │ 5238112
│  │  ├─ One           83.03 ns      │ 801.5 ns      │ 89.63 ns      │ 89.7 ns       │ 114340  │ 3658880
│  │  ╰─ Valid         68 ns         │ 774 ns        │ 73 ns         │ 73.79 ns      │ 156492  │ 5007744
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          30.13 ns      │ 569.8 ns      │ 32.94 ns      │ 33.82 ns      │ 237107  │ 7587424
│     ├─ One           36.69 ns      │ 432.5 ns      │ 37.33 ns      │ 37.78 ns      │ 107854  │ 6902656
│     ╰─ Valid         18.53 ns      │ 187.8 ns      │ 20.02 ns      │ 20.13 ns      │ 131233  │ 16797824
├─ first_generic_sink                │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          49.19 ns      │ 1.217 µs      │ 53.94 ns      │ 54.48 ns      │ 167278  │ 5352896
│  │  ├─ One           80.84 ns      │ 1.901 µs      │ 88.03 ns      │ 88.65 ns      │ 114934  │ 3677888
│  │  ╰─ Valid         72.38 ns      │ 1.145 µs      │ 78.06 ns      │ 78.69 ns      │ 285913  │ 4574608
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          28.56 ns      │ 901 ns        │ 31.38 ns      │ 31.64 ns      │ 248956  │ 7966592
│     ├─ One           32.61 ns      │ 759.1 ns      │ 35.3 ns       │ 35.69 ns      │ 112490  │ 7199360
│     ╰─ Valid         18.06 ns      │ 146.2 ns      │ 19.48 ns      │ 19.65 ns      │ 132509  │ 16961152
╰─ first_machine                     │               │               │               │         │
   ├─ CreateOrder                    │               │               │               │         │
   │  ├─ Many          52.03 ns      │ 550.7 ns      │ 56.75 ns      │ 57.05 ns      │ 162654  │ 5204928
   │  ├─ One           102.4 ns      │ 706.3 ns      │ 112.7 ns      │ 113.4 ns      │ 93867   │ 3003744
   │  ╰─ Valid         109.3 ns      │ 942.7 ns      │ 109.9 ns      │ 111 ns        │ 106766  │ 3416512
   ╰─ Server                         │               │               │               │         │
      ├─ Many          29.47 ns      │ 917.4 ns      │ 32 ns         │ 32.14 ns      │ 247174  │ 7909568
      ├─ One           33.56 ns      │ 384.5 ns      │ 36.22 ns      │ 36.43 ns      │ 110821  │ 7092544
      ╰─ Valid         20.72 ns      │ 227.4 ns      │ 22.21 ns      │ 22.37 ns      │ 119926  │ 15350528

```

### Spike, run 3

```text
Timer precision: 20 ns
spike                  fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ all_chain                         │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.822 µs      │ 27.18 µs      │ 2.003 µs      │ 2.013 µs      │ 151966  │ 151966
│  │  ├─ One           212.6 ns      │ 1.89 µs       │ 228.3 ns      │ 231.3 ns      │ 99160   │ 1586560
│  │  ╰─ Valid         163.1 ns      │ 2.362 µs      │ 166.9 ns      │ 169.6 ns      │ 140990  │ 2255840
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          219.7 ns      │ 29.02 µs      │ 240.7 ns      │ 250.3 ns      │ 1011298 │ 1011298
│     ├─ One           76.13 ns      │ 2.919 µs      │ 82.44 ns      │ 84.87 ns      │ 241895  │ 3870320
│     ╰─ Valid         47.8 ns       │ 452.9 ns      │ 50.94 ns      │ 51.43 ns      │ 112997  │ 7231808
├─ all_derive                        │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          2.113 µs      │ 98.57 µs      │ 2.213 µs      │ 2.257 µs      │ 139355  │ 139355
│  │  ├─ One           180 ns        │ 2.198 µs      │ 192 ns        │ 193.2 ns      │ 116527  │ 1864432
│  │  ╰─ Valid         87.72 ns      │ 1.567 µs      │ 93.38 ns      │ 96.04 ns      │ 123122  │ 3939904
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          199.7 ns      │ 25.69 µs      │ 230.7 ns      │ 238.4 ns      │ 1051008 │ 1051008
│     ├─ One           48.56 ns      │ 1.969 µs      │ 54.25 ns      │ 54.92 ns      │ 340411  │ 5446576
│     ╰─ Valid         20.72 ns      │ 306.9 ns      │ 22.22 ns      │ 22.56 ns      │ 122358  │ 15661824
├─ all_dyn_sink                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.672 µs      │ 28.39 µs      │ 1.822 µs      │ 1.835 µs      │ 166515  │ 166515
│  │  ├─ One           112.7 ns      │ 924.2 ns      │ 116.5 ns      │ 120 ns        │ 86132   │ 2756224
│  │  ╰─ Valid         54.06 ns      │ 384.2 ns      │ 58.14 ns      │ 58.7 ns       │ 99115   │ 6343360
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          189.7 ns      │ 16.76 µs      │ 209.7 ns      │ 216.1 ns      │ 1115112 │ 1115112
│     ├─ One           56.44 ns      │ 771.8 ns      │ 59.88 ns      │ 60.89 ns      │ 147025  │ 4704800
│     ╰─ Valid         19.08 ns      │ 202.6 ns      │ 20.49 ns      │ 20.7 ns       │ 133268  │ 17058304
├─ all_generic_sink                  │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.622 µs      │ 27.31 µs      │ 1.792 µs      │ 1.805 µs      │ 167669  │ 167669
│  │  ├─ One           124.9 ns      │ 1.216 µs      │ 135 ns        │ 135.7 ns      │ 160413  │ 2566608
│  │  ╰─ Valid         86.16 ns      │ 639.3 ns      │ 92.13 ns      │ 92.9 ns       │ 127530  │ 4080960
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          179.7 ns      │ 19.85 µs      │ 200.7 ns      │ 207.3 ns      │ 1141613 │ 1141613
│     ├─ One           52.97 ns      │ 774.6 ns      │ 57.69 ns      │ 59.05 ns      │ 147869  │ 4731808
│     ╰─ Valid         18.84 ns      │ 211.3 ns      │ 20.18 ns      │ 20.29 ns      │ 135780  │ 17379840
├─ all_machine                       │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.742 µs      │ 24.14 µs      │ 1.893 µs      │ 1.905 µs      │ 159887  │ 159887
│  │  ├─ One           148.7 ns      │ 2.788 µs      │ 164.4 ns      │ 165.8 ns      │ 135045  │ 2160720
│  │  ╰─ Valid         108 ns        │ 744.2 ns      │ 118.4 ns      │ 119.1 ns      │ 100874  │ 3227968
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          209.7 ns      │ 32.63 µs      │ 229.7 ns      │ 235.4 ns      │ 1061977 │ 1061977
│     ├─ One           61.06 ns      │ 1.64 µs       │ 66.75 ns      │ 67.03 ns      │ 294130  │ 4706080
│     ╰─ Valid         32.94 ns      │ 333.1 ns      │ 35.44 ns      │ 35.92 ns      │ 157381  │ 10072384
├─ first_chain                       │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          56.09 ns      │ 730.1 ns      │ 60.5 ns       │ 61.12 ns      │ 156109  │ 4995488
│  │  ├─ One           113.6 ns      │ 1.753 µs      │ 122.5 ns      │ 123.7 ns      │ 178261  │ 2852176
│  │  ╰─ Valid         140 ns        │ 1.478 µs      │ 149.4 ns      │ 151.6 ns      │ 155954  │ 2495264
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          31.66 ns      │ 601.5 ns      │ 34.81 ns      │ 34.91 ns      │ 234887  │ 7516384
│     ├─ One           37.48 ns      │ 362.3 ns      │ 40.61 ns      │ 41.3 ns       │ 101855  │ 6518720
│     ╰─ Valid         35.44 ns      │ 480.8 ns      │ 38.11 ns      │ 38.28 ns      │ 145952  │ 9340928
├─ first_derive                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          48.56 ns      │ 589.2 ns      │ 50.16 ns      │ 50.68 ns      │ 179570  │ 5746240
│  │  ├─ One           71.75 ns      │ 823.4 ns      │ 77.69 ns      │ 78.37 ns      │ 128687  │ 4117984
│  │  ╰─ Valid         57.19 ns      │ 416.3 ns      │ 61.27 ns      │ 61.77 ns      │ 94115   │ 6023360
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          28.53 ns      │ 588.9 ns      │ 29.5 ns       │ 29.8 ns       │ 258035  │ 8257120
│     ├─ One           31.67 ns      │ 542.3 ns      │ 34.03 ns      │ 34.2 ns       │ 115898  │ 7417472
│     ╰─ Valid         18.14 ns      │ 150.5 ns      │ 19.48 ns      │ 19.67 ns      │ 133451  │ 17081728
├─ first_dyn_sink                    │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          50.78 ns      │ 643.1 ns      │ 55.5 ns       │ 55.81 ns      │ 168130  │ 5380160
│  │  ├─ One           75.5 ns       │ 587.7 ns      │ 81.78 ns      │ 83.14 ns      │ 122132  │ 3908224
│  │  ╰─ Valid         54.22 ns      │ 1.6 µs        │ 58.28 ns      │ 59.61 ns      │ 190371  │ 6091872
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          29.47 ns      │ 1.45 µs       │ 32 ns         │ 32.14 ns      │ 245725  │ 7863200
│     ├─ One           32.91 ns      │ 1.271 µs      │ 35.78 ns      │ 36.23 ns      │ 226628  │ 7252096
│     ╰─ Valid         18.61 ns      │ 243 ns        │ 20.02 ns      │ 20.13 ns      │ 131277  │ 16803456
├─ first_generic_sink                │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          50.47 ns      │ 1.464 µs      │ 56.09 ns      │ 56.45 ns      │ 164785  │ 5273120
│  │  ├─ One           83 ns         │ 601.1 ns      │ 89.94 ns      │ 90.51 ns      │ 113754  │ 3640128
│  │  ╰─ Valid         75.19 ns      │ 835.6 ns      │ 80.84 ns      │ 81.17 ns      │ 143009  │ 4576288
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          29.47 ns      │ 1.206 µs      │ 30.44 ns      │ 30.72 ns      │ 254712  │ 8150784
│     ├─ One           31.03 ns      │ 773 ns        │ 33.88 ns      │ 34.03 ns      │ 240988  │ 7711616
│     ╰─ Valid         18.14 ns      │ 241.2 ns      │ 19.48 ns      │ 19.64 ns      │ 132614  │ 16974592
╰─ first_machine                     │               │               │               │         │
   ├─ CreateOrder                    │               │               │               │         │
   │  ├─ Many          53.59 ns      │ 764 ns        │ 55.78 ns      │ 56.17 ns      │ 166856  │ 5339392
   │  ├─ One           90.56 ns      │ 1.499 µs      │ 98.69 ns      │ 98.86 ns      │ 217463  │ 3479408
   │  ╰─ Valid         99.59 ns      │ 772.4 ns      │ 110.5 ns      │ 111.2 ns      │ 106503  │ 3408096
   ╰─ Server                         │               │               │               │         │
      ├─ Many          28.22 ns      │ 726.7 ns      │ 30.75 ns      │ 31.05 ns      │ 256189  │ 8198048
      ├─ One           33.09 ns      │ 566.1 ns      │ 35.61 ns      │ 35.94 ns      │ 113071  │ 7236544
      ╰─ Valid         20.72 ns      │ 187.9 ns      │ 22.22 ns      │ 23.04 ns      │ 116483  │ 14909824

```

### `benches/validate.rs`, run 1

```text
Timer precision: 20 ns
validate               fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ validate                          │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          49.75 ns      │ 20.28 µs      │ 69.75 ns      │ 67.59 ns      │ 2289210 │ 2289210
│  │  ├─ One           63.91 ns      │ 672.2 ns      │ 66.13 ns      │ 67.05 ns      │ 145557  │ 4657824
│  │  ╰─ Valid         42.33 ns      │ 1.025 µs      │ 45.77 ns      │ 46.02 ns      │ 123773  │ 7921472
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          27.61 ns      │ 178.5 ns      │ 29.57 ns      │ 29.96 ns      │ 62281   │ 7971968
│     ├─ One           28.7 ns       │ 413.8 ns      │ 30.75 ns      │ 31.22 ns      │ 122826  │ 7860864
│     ╰─ Valid         17.28 ns      │ 218.9 ns      │ 18.46 ns      │ 18.67 ns      │ 138265  │ 17697920
├─ validate_all                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          2.102 µs      │ 30.1 µs       │ 2.213 µs      │ 2.237 µs      │ 140389  │ 140389
│  │  ├─ One           147.5 ns      │ 1.496 µs      │ 156.9 ns      │ 157.9 ns      │ 140560  │ 2248960
│  │  ╰─ Valid         61.72 ns      │ 909.8 ns      │ 65.5 ns       │ 65.95 ns      │ 175830  │ 5626560
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          199.7 ns      │ 27.5 µs       │ 229.7 ns      │ 230.4 ns      │ 1061931 │ 1061931
│     ├─ One           55.78 ns      │ 521 ns        │ 59.25 ns      │ 59.83 ns      │ 148294  │ 4745408
│     ╰─ Valid         20.73 ns      │ 237.4 ns      │ 21.9 ns       │ 22.16 ns      │ 125173  │ 16022144
├─ validate_all_async                │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ AsyncOne      6.861 µs      │ 32.71 µs      │ 7.373 µs      │ 7.423 µs      │ 52887   │ 52887
│  │  ├─ Many          9.958 µs      │ 30.69 µs      │ 10.66 µs      │ 10.76 µs      │ 34926   │ 34926
│  │  ├─ One           7.363 µs      │ 28.6 µs       │ 7.643 µs      │ 7.754 µs      │ 50660   │ 50660
│  │  ╰─ Valid         6.892 µs      │ 40.86 µs      │ 7.402 µs      │ 7.431 µs      │ 53016   │ 53016
│  ╰─ Server                         │               │               │               │         │
│     ├─ AsyncOne      9.326 µs      │ 162.9 µs      │ 9.586 µs      │ 9.748 µs      │ 40037   │ 40037
│     ├─ Many          9.116 µs      │ 86.36 µs      │ 9.997 µs      │ 10.19 µs      │ 38171   │ 38171
│     ├─ One           8.875 µs      │ 46.43 µs      │ 9.606 µs      │ 9.74 µs       │ 40102   │ 40102
│     ╰─ Valid         8.786 µs      │ 33.88 µs      │ 9.457 µs      │ 9.58 µs       │ 40781   │ 40781
╰─ validate_async                    │               │               │               │         │
   ├─ CreateOrder                    │               │               │               │         │
   │  ├─ AsyncOne      810.7 ns      │ 29.02 µs      │ 920.7 ns      │ 924 ns        │ 388858  │ 388858
   │  ├─ Many          58.56 ns      │ 2.331 µs      │ 64.88 ns      │ 65.78 ns      │ 304581  │ 4873296
   │  ├─ One           79.59 ns      │ 757.4 ns      │ 87.09 ns      │ 87.45 ns      │ 118005  │ 3776160
   │  ╰─ Valid         891.7 ns      │ 29.89 µs      │ 1.011 µs      │ 1.028 µs      │ 350853  │ 350853
   ╰─ Server                         │               │               │               │         │
      ├─ AsyncOne      102.4 ns      │ 2.456 µs      │ 111.1 ns      │ 112 ns        │ 196257  │ 3140112
      ├─ Many          46.38 ns      │ 712.9 ns      │ 50.78 ns      │ 52.7 ns       │ 173262  │ 5544384
      ├─ One           51.09 ns      │ 1.046 µs      │ 54.53 ns      │ 55.09 ns      │ 169047  │ 5409504
      ╰─ Valid         93.34 ns      │ 1.04 µs       │ 101.5 ns      │ 102.5 ns      │ 114160  │ 3653120

```

## After T3: `benches/validate.rs`

Before is the single run in the appendix (master's two-walk derive, T2). After is the median of three
runs' medians (T3's single derived walk, `cargo bench --all-features --bench validate`). Times are
per iteration, from divan's median column; the "Change" column is after relative to before.

Differences under ~10% are noise: the runs are short, on a shared machine, and the before side is one run.

- Machine: AMD Ryzen 7 5800H with Radeon Graphics (`lscpu`); rustc 1.100.1 (20ddd0171 2026-11-25).
- Load average when the runs started (`uptime`, 10:57): 1.87, 1.67, 1.11.

| Benchmark | Before | After (median of 3 runs) | Change |
|---|---:|---:|---:|
| `validate/CreateOrder/Many` | 69.75 ns | 52.35 ns | -24.9% |
| `validate/CreateOrder/One` | 66.13 ns | 70.19 ns | +6.1% |
| `validate/CreateOrder/Valid` | 45.77 ns | 46.26 ns | +1.1% |
| `validate/Server/Many` | 29.57 ns | 30.05 ns | +1.6% |
| `validate/Server/One` | 30.75 ns | 33.35 ns | +8.5% |
| `validate/Server/Valid` | 18.46 ns | 19.49 ns | +5.6% |
| `validate_all/CreateOrder/Many` | 2.21 µs | 1.96 µs | -11.3% |
| `validate_all/CreateOrder/One` | 156.9 ns | 123.2 ns | -21.5% |
| `validate_all/CreateOrder/Valid` | 65.5 ns | 50.79 ns | -22.5% |
| `validate_all/Server/Many` | 229.7 ns | 226.3 ns | -1.5% |
| `validate_all/Server/One` | 59.25 ns | 62.03 ns | +4.7% |
| `validate_all/Server/Valid` | 21.9 ns | 20.36 ns | -7.0% |
| `validate_all_async/CreateOrder/AsyncOne` | 7.37 µs | 7.37 µs | -0.0% |
| `validate_all_async/CreateOrder/Many` | 10.7 µs | 11 µs | +3.6% |
| `validate_all_async/CreateOrder/One` | 7.64 µs | 7.61 µs | -0.4% |
| `validate_all_async/CreateOrder/Valid` | 7.4 µs | 7.37 µs | -0.4% |
| `validate_all_async/Server/AsyncOne` | 9.59 µs | 9.32 µs | -2.8% |
| `validate_all_async/Server/Many` | 10 µs | 9.7 µs | -3.0% |
| `validate_all_async/Server/One` | 9.61 µs | 9.28 µs | -3.4% |
| `validate_all_async/Server/Valid` | 9.46 µs | 9.13 µs | -3.4% |
| `validate_async/CreateOrder/AsyncOne` | 920.7 ns | 871.7 ns | -5.3% |
| `validate_async/CreateOrder/Many` | 64.88 ns | 71.12 ns | +9.6% |
| `validate_async/CreateOrder/One` | 87.09 ns | 93.03 ns | +6.8% |
| `validate_async/CreateOrder/Valid` | 1.01 µs | 986.7 ns | -2.4% |
| `validate_async/Server/AsyncOne` | 111.1 ns | 119.6 ns | +7.7% |
| `validate_async/Server/Many` | 50.78 ns | 53.53 ns | +5.4% |
| `validate_async/Server/One` | 54.53 ns | 55.79 ns | +2.3% |
| `validate_async/Server/Valid` | 101.5 ns | 110.2 ns | +8.6% |

<details>
<summary>Raw output of the three runs</summary>

### Run 1

```text
    Finished `bench` profile [optimized] target(s) in 0.02s
     Running benches/validate.rs (target/release/build/vetter/c7611e5c645a597c/out/validate-c7611e5c645a597c)
Timer precision: 20 ns
validate               fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ validate                          │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          50.94 ns      │ 55.64 ns      │ 51.72 ns      │ 51.89 ns      │ 100     │ 6400
│  │  ├─ One           68.31 ns      │ 79.25 ns      │ 70.19 ns      │ 70.31 ns      │ 100     │ 3200
│  │  ╰─ Valid         47.33 ns      │ 99.62 ns      │ 47.34 ns      │ 47.91 ns      │ 100     │ 6400
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          28.87 ns      │ 33.4 ns       │ 29.5 ns       │ 30.17 ns      │ 100     │ 6400
│     ├─ One           32.14 ns      │ 34.5 ns       │ 32.62 ns      │ 32.74 ns      │ 100     │ 6400
│     ╰─ Valid         19 ns         │ 47.58 ns      │ 19.08 ns      │ 19.35 ns      │ 100     │ 12800
├─ validate_all                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.712 µs      │ 2.554 µs      │ 1.953 µs      │ 2.004 µs      │ 100     │ 100
│  │  ├─ One           114.9 ns      │ 294.9 ns      │ 123.2 ns      │ 123.5 ns      │ 100     │ 3200
│  │  ╰─ Valid         50.15 ns      │ 50.78 ns      │ 50.23 ns      │ 50.24 ns      │ 100     │ 6400
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          213.8 ns      │ 455.6 ns      │ 223.8 ns      │ 230.2 ns      │ 100     │ 800
│     ├─ One           57.97 ns      │ 82.09 ns      │ 62.03 ns      │ 62.1 ns       │ 100     │ 3200
│     ╰─ Valid         20.1 ns       │ 54.85 ns      │ 20.18 ns      │ 20.6 ns       │ 100     │ 12800
├─ validate_all_async                │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ AsyncOne      7.212 µs      │ 53.51 µs      │ 7.372 µs      │ 7.904 µs      │ 100     │ 100
│  │  ├─ Many          10.61 µs      │ 27.75 µs      │ 11.04 µs      │ 11.38 µs      │ 100     │ 100
│  │  ├─ One           7.433 µs      │ 8.465 µs      │ 7.633 µs      │ 7.649 µs      │ 100     │ 100
│  │  ╰─ Valid         7.272 µs      │ 7.814 µs      │ 7.393 µs      │ 7.404 µs      │ 100     │ 100
│  ╰─ Server                         │               │               │               │         │
│     ├─ AsyncOne      9.336 µs      │ 157.5 µs      │ 9.487 µs      │ 11.11 µs      │ 100     │ 100
│     ├─ Many          9.677 µs      │ 15.65 µs      │ 9.848 µs      │ 10.06 µs      │ 100     │ 100
│     ├─ One           9.326 µs      │ 12.18 µs      │ 9.477 µs      │ 9.562 µs      │ 100     │ 100
│     ╰─ Valid         9.206 µs      │ 17.06 µs      │ 9.356 µs      │ 9.844 µs      │ 100     │ 100
╰─ validate_async                    │               │               │               │         │
   ├─ CreateOrder                    │               │               │               │         │
   │  ├─ AsyncOne      830.7 ns      │ 3.275 µs      │ 870.7 ns      │ 985.1 ns      │ 100     │ 100
   │  ├─ Many          69.25 ns      │ 114.6 ns      │ 71.12 ns      │ 76.28 ns      │ 100     │ 3200
   │  ├─ One           90.84 ns      │ 98.03 ns      │ 93.03 ns      │ 93.14 ns      │ 100     │ 3200
   │  ╰─ Valid         956.2 ns      │ 2.709 µs      │ 986.7 ns      │ 1.006 µs      │ 100     │ 200
   ╰─ Server                         │               │               │               │         │
      ├─ AsyncOne      117.7 ns      │ 135.9 ns      │ 119.6 ns      │ 120.4 ns      │ 100     │ 3200
      ├─ Many          51.72 ns      │ 62.97 ns      │ 53.28 ns      │ 53.61 ns      │ 100     │ 3200
      ├─ One           54.53 ns      │ 63.31 ns      │ 55.78 ns      │ 55.99 ns      │ 100     │ 3200
      ╰─ Valid         104.7 ns      │ 1.873 µs      │ 110.2 ns      │ 131.4 ns      │ 100     │ 200

```

### Run 2

```text
    Finished `bench` profile [optimized] target(s) in 0.02s
     Running benches/validate.rs (target/release/build/vetter/c7611e5c645a597c/out/validate-c7611e5c645a597c)
Timer precision: 20 ns
validate               fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ validate                          │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          51.35 ns      │ 54.8 ns       │ 52.91 ns      │ 52.85 ns      │ 100     │ 6400
│  │  ├─ One           68.88 ns      │ 185 ns        │ 70.45 ns      │ 71.79 ns      │ 100     │ 3200
│  │  ╰─ Valid         45.87 ns      │ 46.04 ns      │ 45.87 ns      │ 45.92 ns      │ 100     │ 6400
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          29.29 ns      │ 32.26 ns      │ 30.05 ns      │ 30.08 ns      │ 100     │ 6400
│     ├─ One           32.73 ns      │ 34.6 ns       │ 33.35 ns      │ 33.37 ns      │ 100     │ 6400
│     ╰─ Valid         19.41 ns      │ 19.89 ns      │ 19.49 ns      │ 19.48 ns      │ 100     │ 12800
├─ validate_all                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.803 µs      │ 2.684 µs      │ 2.068 µs      │ 2.085 µs      │ 100     │ 100
│  │  ├─ One           115.5 ns      │ 542.5 ns      │ 136.3 ns      │ 138.5 ns      │ 100     │ 3200
│  │  ╰─ Valid         58.71 ns      │ 59.66 ns      │ 58.87 ns      │ 58.82 ns      │ 100     │ 6400
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          227.7 ns      │ 737.3 ns      │ 286.5 ns      │ 279.2 ns      │ 100     │ 800
│     ├─ One           60.41 ns      │ 85.16 ns      │ 61.7 ns       │ 63.15 ns      │ 100     │ 3200
│     ╰─ Valid         20.35 ns      │ 20.83 ns      │ 20.36 ns      │ 20.4 ns       │ 100     │ 12800
├─ validate_all_async                │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ AsyncOne      6.992 µs      │ 49.65 µs      │ 7.143 µs      │ 7.763 µs      │ 100     │ 100
│  │  ├─ Many          10.28 µs      │ 25.03 µs      │ 10.65 µs      │ 10.92 µs      │ 100     │ 100
│  │  ├─ One           7.262 µs      │ 11.16 µs      │ 7.443 µs      │ 7.497 µs      │ 100     │ 100
│  │  ╰─ Valid         7.162 µs      │ 10.17 µs      │ 7.293 µs      │ 7.33 µs       │ 100     │ 100
│  ╰─ Server                         │               │               │               │         │
│     ├─ AsyncOne      9.096 µs      │ 144.4 µs      │ 9.196 µs      │ 10.59 µs      │ 100     │ 100
│     ├─ Many          9.396 µs      │ 16.27 µs      │ 9.586 µs      │ 9.751 µs      │ 100     │ 100
│     ├─ One           9.096 µs      │ 12.64 µs      │ 9.216 µs      │ 9.256 µs      │ 100     │ 100
│     ╰─ Valid         8.895 µs      │ 12.04 µs      │ 9.076 µs      │ 9.121 µs      │ 100     │ 100
╰─ validate_async                    │               │               │               │         │
   ├─ CreateOrder                    │               │               │               │         │
   │  ├─ AsyncOne      831.7 ns      │ 3.195 µs      │ 871.7 ns      │ 906.2 ns      │ 100     │ 100
   │  ├─ Many          71.38 ns      │ 90.2 ns       │ 73.27 ns      │ 73.86 ns      │ 100     │ 3200
   │  ├─ One           92.38 ns      │ 98.91 ns      │ 94.26 ns      │ 94.45 ns      │ 100     │ 3200
   │  ╰─ Valid         961.7 ns      │ 2.8 µs        │ 986.7 ns      │ 1.009 µs      │ 100     │ 200
   ╰─ Server                         │               │               │               │         │
      ├─ AsyncOne      124.9 ns      │ 133.7 ns      │ 127.7 ns      │ 128.1 ns      │ 100     │ 1600
      ├─ Many          59.48 ns      │ 72.63 ns      │ 61.07 ns      │ 61.52 ns      │ 100     │ 3200
      ├─ One           60.1 ns       │ 114.9 ns      │ 62.63 ns      │ 63.12 ns      │ 100     │ 3200
      ╰─ Valid         114.8 ns      │ 118.3 ns      │ 115.8 ns      │ 116.2 ns      │ 100     │ 3200

```

### Run 3

```text
    Finished `bench` profile [optimized] target(s) in 0.02s
     Running benches/validate.rs (target/release/build/vetter/c7611e5c645a597c/out/validate-c7611e5c645a597c)
Timer precision: 20 ns
validate               fastest       │ slowest       │ median        │ mean          │ samples │ iters
├─ validate                          │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          51.26 ns      │ 57.21 ns      │ 52.35 ns      │ 52.48 ns      │ 100     │ 6400
│  │  ├─ One           67.69 ns      │ 169.4 ns      │ 69.26 ns      │ 70.23 ns      │ 100     │ 3200
│  │  ╰─ Valid         46.08 ns      │ 46.41 ns      │ 46.26 ns      │ 46.28 ns      │ 100     │ 6400
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          29.33 ns      │ 33.1 ns       │ 30.13 ns      │ 30.24 ns      │ 100     │ 6400
│     ├─ One           32.79 ns      │ 78.8 ns       │ 33.57 ns      │ 33.98 ns      │ 100     │ 6400
│     ╰─ Valid         19.47 ns      │ 19.95 ns      │ 19.55 ns      │ 19.55 ns      │ 100     │ 12800
├─ validate_all                      │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ Many          1.703 µs      │ 2.574 µs      │ 1.963 µs      │ 1.992 µs      │ 100     │ 100
│  │  ├─ One           114 ns        │ 222.6 ns      │ 121.8 ns      │ 121.3 ns      │ 100     │ 3200
│  │  ╰─ Valid         50.79 ns      │ 51.57 ns      │ 50.79 ns      │ 50.87 ns      │ 100     │ 6400
│  ╰─ Server                         │               │               │               │         │
│     ├─ Many          217.6 ns      │ 504.5 ns      │ 226.3 ns      │ 233.3 ns      │ 100     │ 800
│     ├─ One           57.97 ns      │ 82.72 ns      │ 62.04 ns      │ 62.37 ns      │ 100     │ 3200
│     ╰─ Valid         20.5 ns       │ 21.04 ns      │ 20.58 ns      │ 20.59 ns      │ 100     │ 12800
├─ validate_all_async                │               │               │               │         │
│  ├─ CreateOrder                    │               │               │               │         │
│  │  ├─ AsyncOne      7.242 µs      │ 48.83 µs      │ 7.388 µs      │ 7.926 µs      │ 100     │ 100
│  │  ├─ Many          10.63 µs      │ 26.82 µs      │ 11.06 µs      │ 12.3 µs       │ 100     │ 100
│  │  ├─ One           7.442 µs      │ 25.72 µs      │ 7.613 µs      │ 7.808 µs      │ 100     │ 100
│  │  ╰─ Valid         7.222 µs      │ 11.82 µs      │ 7.373 µs      │ 7.425 µs      │ 100     │ 100
│  ╰─ Server                         │               │               │               │         │
│     ├─ AsyncOne      9.216 µs      │ 151.5 µs      │ 9.316 µs      │ 10.8 µs       │ 100     │ 100
│     ├─ Many          9.517 µs      │ 15.43 µs      │ 9.697 µs      │ 9.783 µs      │ 100     │ 100
│     ├─ One           9.156 µs      │ 17.48 µs      │ 9.276 µs      │ 9.372 µs      │ 100     │ 100
│     ╰─ Valid         9.006 µs      │ 14.98 µs      │ 9.131 µs      │ 9.21 µs       │ 100     │ 100
╰─ validate_async                    │               │               │               │         │
   ├─ CreateOrder                    │               │               │               │         │
   │  ├─ AsyncOne      861.7 ns      │ 3.225 µs      │ 900.7 ns      │ 931.8 ns      │ 100     │ 100
   │  ├─ Many          69.26 ns      │ 88.97 ns      │ 70.51 ns      │ 71.03 ns      │ 100     │ 3200
   │  ├─ One           91.51 ns      │ 256.1 ns      │ 92.76 ns      │ 94.69 ns      │ 100     │ 3200
   │  ╰─ Valid         976.2 ns      │ 1.106 µs      │ 1.009 µs      │ 1.013 µs      │ 100     │ 200
   ╰─ Server                         │               │               │               │         │
      ├─ AsyncOne      116.8 ns      │ 129.3 ns      │ 118.7 ns      │ 119.2 ns      │ 100     │ 3200
      ├─ Many          52.51 ns      │ 57.21 ns      │ 53.53 ns      │ 53.81 ns      │ 100     │ 6400
      ├─ One           54.54 ns      │ 63.63 ns      │ 55.79 ns      │ 56.07 ns      │ 100     │ 3200
      ╰─ Valid         97.44 ns      │ 102.7 ns      │ 99.01 ns      │ 99.21 ns      │ 100     │ 3200

```

</details>
