# Evaluation: rewriting vetter's `#[validate]` parser on darling

Date: 2026-12-07. A prototype only: nothing here ships, and adopting a crate is the owner's
decision.

**Short answer:** darling makes the parser 7% smaller (38 code lines out of 535). In exchange,
the clean build of the macro crates is about 1.5 s slower (+72% in debug, +60% in release), five
crates are added to every user's build, three committed diagnostics change (two get worse), and
grammar side effects appear. The cross-key rules that make the parser non-trivial (`code`
beside one `with`, `nested` against value rules, duplicates across attributes, placement on the
type or on a field, source order) stay hand-written either way. **Recommendation: keep the
hand-written parser.** Separately, consider moving to syn 3, which costs nothing (see below).

## What was built

- **Workspaces** (disposable copies under `/tmp/claude-1000/s/249266402723/scratchpad/`):
  - `vetter-baseline`: the pristine copy (hand-written parser, syn 2.0.119).
  - `syn3-probe`: the baseline with the workspace `syn` changed to 3.0.10 and no code change.
    It isolates the effect of the syn major version.
  - `vetter-darling`: the darling 0.24.1 rewrite (needs syn 3). This is the main prototype.
  - `darling023`: the same rewrite on darling 0.23.0 and syn 2. It needed one line deleted,
    because 0.23 has no `NestedMeta::NameValueInvalidExpr`.
  - `darling-pure`: the rewrite without the `Entry` workaround described below. It shows what
    the pure darling approach breaks.
- **Unchanged:** `model.rs`, `expand/**`, `expand.rs`, `lib.rs` and the `vetter-macros` shell
  (checked with `diff -r` against the baseline). `parse_validate` and `parse_code` keep their
  signatures (`syn::Result<…>`).
- **Darling does:**
  - parsing of each attribute into `NestedMeta`;
  - a `#[derive(FromMeta)] enum Key` with one variant per key (unknown keys, value conversion
    to `Path`/`LitStr`/`Type`);
  - `#[derive(FromMeta)] struct Range { min, max }` and `struct Length { min, max, equal }` for
    unknown and duplicate bound keys, with an `and_then` check for "at least one bound" and
    "`equal` alone";
  - a hand-written `FromMeta for OneOf`;
  - `darling::Error::accumulator()` for every combined error (it replaces `errors.rs`).
- **Still hand-written:** `field.rs`, `container.rs` and `code.rs`: attaching `code` to the
  attribute's single `with`, `nested` against value rules, duplicate rules across attributes,
  options of the type against field rules, duplicate `crate`, rule order, the `async_using`
  feature gate and the shape checks.
- **Not used: `FromDeriveInput`/`FromField`.** They merge every `#[validate]` of a field into
  one flat struct. That loses the source order of rules and the per-attribute grouping that
  `code`/`with` and `nested` depend on, and the model and expansion rely on that order. They
  would also turn "`length` is a field rule: put it on a field" into darling's
  "Unknown field: `length`", and `supports(struct_any)` would replace "enums are not supported
  yet" with darling's "Unsupported shape" text.

### Where darling could not express the grammar ("smallest correct thing")

1. **`using = Db<A, B>`.** darling's `NestedMeta` parses `Db < A` as a valid expression and
   stops at the comma, which breaks the attribute. Its fallback for invalid expressions also
   cuts at the first comma. In addition, the derived enum ignores `NameValueInvalidExpr`, so
   even `using = Vec<u8>` fails with "Unexpected meta-item format `literal`". Fix: a 27-line
   `Entry` type that parses `using`/`async_using = Type` with `syn` and hands everything else
   to darling. Without it (`darling-pure`), two unit tests fail:
   `every_value_rule_parses_in_order_across_attributes` and
   `async_using_names_the_feature_without_it`.
2. **Bound expressions.** darling's `FromMeta for syn::Expr` *unquotes* string literals:
   `range(min = "a")` would become the path `a`. That silently changes the meaning of string
   ranges, and no existing test catches it. Fix: `darling::util::PreservedStrExpr` for every
   bound.
3. **Key spans.** darling values don't carry the span of their key. The rewrite reads it from
   the `NestedMeta` path (`key_span`). For `equal`, it uses `SpannedValue`, which spans the
   *value*, not the key (see the diffs).
4. **Unspanned errors.** The derived enum's errors for a word or literal in the wrong place
   (`non_empty = true`, `#[validate("x")]`) had no span. They would point at
   `#[derive(Validate)]`. Fix: `.map_err(|e| e.with_span(&meta))`.

## Line counts (non-test: `parse.rs`, `parse/**` except `tests.rs`, and `model.rs`)

`wc -l` counts every line. "Code" is tokei's code lines (no blanks, comments or docs).

| Variant | `wc -l` | Code (tokei) | Change in code |
|---|---:|---:|---:|
| Hand-written (baseline) | 742 | 535 | – |
| darling 0.24.1, correct grammar (`vetter-darling`) | 682 | 497 | −38 (−7.1%) |
| darling 0.24.1, pure, breaks `using = Db<A, B>` (`darling-pure`) | 650 | 474 | −61 (−11.4%) |

Per file (`wc -l`, then tokei code in parentheses):

| File | Baseline | darling |
|---|---:|---:|
| `model.rs` | 117 (68) | 117 (68), unchanged |
| `parse.rs` | 15 (11) | 13 (9) |
| `parse/item.rs` | 219 (157) | 236 (169) |
| `parse/list.rs` | 52 (37) | deleted |
| `parse/errors.rs` | 43 (28) | deleted |
| `parse/attribute.rs` | 28 (19) | 33 (23) |
| `parse/field.rs` | 120 (94) | 131 (103) |
| `parse/container.rs` | 109 (91) | 110 (92) |
| `parse/code.rs` | 39 (30) | 42 (33) |

The syntax layer (`item`, `list`, `errors`, `attribute`) went from 241 to 192 code lines. The
semantic layer (`field`, `container`, `code`) grew by 13 code lines, because
`errors.push(error_at(span, msg))` is longer than the old `errors.at(span, msg)`.

## Clean build time and crate count

**Method:**

- AMD Ryzen 7 5800H (16 threads), 62 GB RAM, rustc 1.100.1.
- `cargo build -p vetter-macros --timings --offline --locked` (plus `--release`), each run in a
  fresh, empty `CARGO_TARGET_DIR`. The figure is cargo's "Finished … in" time.
- 3 runs per variant and profile, interleaved A, B, C, D within each run. The script waits until
  no other `rustc`/`rust-lld` is running before each build. The table shows the median.
- Round 1 was disturbed by other compilations on the machine (A's spread was 2.07–2.43 s), so
  its numbers are listed only for reference. Round 2 (below) had no such disturbance. Every
  variant's spread there is within 0.16 s, apart from one outlier each in B release (3.31 s) and
  D release (4.50 s).
- The separate step-1 baseline before any change gave A 2.08 s debug and 2.62 s release,
  consistent with round 2.

| Variant | Debug median (runs) | Release median (runs) | `vetter-macros-core` tree | `vetter` tree (default features) |
|---|---:|---:|---:|---:|
| A: hand-written, syn 2 (today) | **2.08 s** (2.04, 2.08, 2.10) | **2.64 s** (2.63, 2.64, 2.66) | 5 crates | 7 crates |
| B: hand-written, syn 3 | 2.09 s (2.07, 2.09, 2.10) | 2.71 s (2.70, 2.71, 3.31) | 5 | 7 |
| C: darling 0.24.1, syn 3 | **3.57 s** (3.56, 3.57, 3.57) | **4.23 s** (4.15, 4.23, 4.34) | 10 | 12 |
| D: darling 0.23.0, syn 2 | 3.46 s (3.42, 3.46, 3.62) | 3.98 s (3.98, 3.98, 4.50) | 10 | 12 |

C against A: debug +1.49 s (+72%), release +1.59 s (+60%). Round 1 (disturbed) showed the same
ordering: A 2.37/2.92, B 2.23/3.01, C 3.62/4.64, D 3.81/4.51.

Per-unit compile time in round 2 (debug, median), showing where the time goes:

| Unit | A | C |
|---|---:|---:|
| syn | 1.29 s | 1.68 s (darling turns on syn's `extra-traits`) |
| darling_core | – | 1.03 s |
| strsim / darling_macro / ident_case / darling | – | 0.11 / 0.10 / 0.03 / 0.02 s |
| vetter-macros-core | 0.45 s | 0.43 s |
| vetter-macros | 0.11 s | 0.12 s |

darling_core can only start once syn has finished, and vetter-macros-core needs
darling_macro, so the added time sits on the critical path. Parallelism hides none of it.

## Parse speed (macro run time)

Criterion 0.8.2, release, `parse_validate` on a pre-parsed `DeriveInput`. "valid" is an 8-field
struct with 15 rules and 2 schema options. "invalid" is a 3-field struct full of mistakes. The
figures are criterion's median estimates.

| Variant | valid | invalid |
|---|---:|---:|
| Hand-written, syn 2 | 25.6 / 25.8 / 25.9 µs (3 runs) | 9.2 / 9.4 / 9.4 µs |
| Hand-written, syn 3 | 29.1 / 26.8 µs (2 runs; the first was taken under load) | 10.0 / 9.2 µs |
| darling 0.24.1, syn 3 | 47.5 / 44.8 / 44.9 µs | 26.6 / 25.9 / 26.4 µs |

darling parses about 1.75 times slower on valid input and 2.8 times slower on invalid input,
and syn 3 is not the cause. In absolute terms it is about 20 µs per derive, which doesn't
matter next to the 1.5 s build cost. It does answer "more efficient": darling is not.

## Tests

- **`parse/tests.rs`:** 28 tests (30 with `--features async`) all pass after three text
  assertions were adapted. Nothing else changed:
  - line 172: `"unknown `validate` key `rnage`"` became `"Unknown field: `rnage`"`;
  - line 200: `"duplicate `min`"` became `"Duplicate field `min`"`;
  - line 201: `"unknown `range` key `low`"` became `"Unknown field: `low`"`.
- **`cargo test --test ui` against the committed `.stderr`:** 15 of 18 cases are unchanged.
  `duplicates`, `empty_rules` and `unknown_keys` differ (diffs below). darling 0.23 produces
  byte-identical diagnostics.
- **`just test`:**
  - With the committed `.stderr`: 200/200 pass with all features. With default features,
    149/150 pass; the only failure is `vetter::ui misuse_is_rejected` (the three diffs).
  - With the three `.stderr` files blessed to darling's output: 200/200 and 150/150. Expansion
    works end to end.
  - The baseline gives 200/200 and 150/150.
- **Other gates on `vetter-darling`:**
  - `cargo fmt --all -- --check` passes;
  - `cargo lint` passes;
  - clippy `-D warnings` passes for the feature matrix (none, `derive`, `regex`, `async`);
  - `cargo deny check` reports "advisories ok, bans ok, licenses ok, sources ok";
  - `cargo +1.91 check --workspace --all-features --all-targets --locked` passes. It prints 4
    `unnecessary allocation` warnings in `src/forward/tests.rs`, and the baseline prints the
    same 4.

## Diagnostic diffs (committed, then darling) and verdicts

```diff
--- ui-committed/duplicates.stderr
+++ ui-darling-blessed/duplicates.stderr
-error: duplicate `min` in `range`
+error: Duplicate field `min`
  --> tests/ui/duplicates.rs:9:31
 9 |     #[validate(range(min = 1, min = 2))]
   |                               ^^^
```
**Worse (wording).** Same span. The message loses the rule name, and "field" is confusing in a
derive where "field" means a struct field.

```diff
--- ui-committed/empty_rules.stderr
+++ ui-darling-blessed/empty_rules.stderr
 error: `equal` cannot be combined with `min` or `max`
-  --> tests/ui/empty_rules.rs:15:23
+  --> tests/ui/empty_rules.rs:15:31
 15 |     #[validate(length(equal = 3, min = 1))]
-   |                       ^^^^^
+   |                               ^
```
**Slightly worse (span).** It points at the value `3` instead of the key `equal`, because
`SpannedValue` spans the value.

```diff
--- ui-committed/unknown_keys.stderr
+++ ui-darling-blessed/unknown_keys.stderr
-error: unknown `validate` key `lenght`; expected one of `crate`, `schema`, `range`, `length`, `one_of`, `non_empty`, `pattern`, `with`, `code`, `using`, `async_using`, `nested`
+error: Unknown field: `lenght`. Did you mean `length`?
  --> tests/ui/unknown_keys.rs:5:16
-error: unknown `range` key `minimum`; expected one of ["min", "max"]
+error: Unknown field: `minimum`. Did you mean `min`?
  --> tests/ui/unknown_keys.rs:7:22
```
**Better for typos** ("Did you mean", same span). **Worse for anything that isn't a typo:**
darling lists the valid keys only when there are fewer than 10, and vetter has 12. So
`#[validate(bogus)]` now says only "Unknown field: `bogus`"; the baseline listed all 12 keys.

The number of errors is the same in every committed case: combined errors still work across
entries, attributes and fields.

### Behaviour outside the committed cases

Same input through both parsers; full output in `bench/probe-baseline.txt` and
`bench/probe-darling.txt`.

| Input | Baseline | darling | Verdict |
|---|---|---|---|
| `#[validate(lenght(min = 1), non_empty nested, bogus)]` | 3 errors (lenght, expected `,`, bogus) | 1 error (expected `,`) | **worse**: no recovery inside an attribute after a syntax error |
| `#[validate(one_of(1 2, x))]` | expected `,` + `one_of` takes literals | expected `,` | worse (same cause) |
| `#[validate(bogus)]` | lists the valid keys | "Unknown field: `bogus`" | worse |
| `#[validate(with)]` | expected `=` | Unexpected meta-item format `word` | worse |
| `#[validate(range = 5)]` | expected parentheses | Unexpected type `int` | worse |
| `#[validate(pattern = 5)]` | expected string literal | Unexpected type `int` | same |
| `#[validate(non_empty = true)]` | expected `,` | Unexpected meta-item format `non-path` | same |
| `#[validate(with = "check")]`, `#[validate(crate = "::x")]` | rejected | **accepted** (darling unquotes paths) | grammar widened |
| `#[validate(with = Vec<u8>)]` | accepted as a path (fails later in expansion) | Unexpected meta-item format `literal` | same in effect |
| `using = Db<A, B>`, `using = Vec<u8>` | accepted | accepted (only thanks to `Entry`) | same |

## What got simpler, and what got harder

**Simpler:**

- The recovering comma list (`list.rs`) and the error accumulator (`errors.rs`) are gone.
- Bounds are declarative (`struct Range { min, max }`); the allowed-key arrays and `take()` are
  gone.
- "Did you mean" suggestions come free.

**Harder:**

- darling 0.24 forces syn 3 on the whole workspace.
- Validator types need a hand-written `Entry` parser.
- `Expr` needs `PreservedStrExpr`. This trap is silent: no test fails without it.
- Paths and types now also accept quoted strings.
- The accumulator panics when dropped unfinished.
- Errors need a `syn::Error` round trip to carry a bare `Span`.
- darling's message wording can't be changed without giving up the derive.
- Every rule that spans keys or attributes is exactly as long as before.

## Dependencies vetter's users would compile

With the default `derive` feature, `cargo tree -p vetter -e normal` goes from 7 crates to 12:

- **added:** `darling`, `darling_core`, `darling_macro` (all 0.24.1), `ident_case` 1.0.1 and
  `strsim` 0.11.1;
- **changed:** `syn` 2.0.119 becomes 3.0.10 with `extra-traits` enabled.

`strsim` exists only for "Did you mean"; `default-features = false` drops it (and the
suggestions).

On syn 2 against syn 3: the latest serde_derive 1.0.229, thiserror-impl 2.0.21, tokio-macros
2.7.2 and clap_derive 4.6.9 all depend on syn 3 (checked with `cargo info` and their
manifests). A vetter that stays on syn 2 therefore already makes users with current
dependencies compile two syn versions. Moving vetter to syn 3 needed **no code change**: the
`syn3-probe` builds and passes the unit and UI tests unchanged, and its build time matches the
baseline (B against A). That is worth doing whether or not darling is adopted. darling 0.23
(variant D) would keep syn 2 but pin an old darling, and it is no faster than C.

## Licences

| Crate | Licence |
|---|---|
| darling, darling_core, darling_macro 0.24.1 | MIT |
| ident_case 1.0.1 | MIT/Apache-2.0 |
| strsim 0.11.1 | MIT |
| syn 3.0.10 | MIT OR Apache-2.0 |

All are within `deny.toml`'s allow-list, and `cargo deny check` passes. MIT-only crates are
compatible with vetter's "MIT OR Apache-2.0".

## MSRV impact (vetter: 1.91)

darling, darling_core and darling_macro declare `rust-version = 1.88.0`, syn 3.0.10 declares
1.71 and strsim 1.56; ident_case declares none. `cargo +1.91 check --workspace --all-features
--all-targets --locked` passes. There is no impact today, but darling 0.24 would set vetter's
MSRV floor at 1.88.

## deluxe and attribute-derive (manifests and READMEs only, not implemented)

- **deluxe 0.5.0** (MIT):
  - It still uses **syn 2**.
  - Its tree has 19 crates, including `proc-macro-crate`, `toml_edit`, `winnow`, `indexmap` and
    `hashbrown`.
  - It parses from a `ParseStream` rather than `syn::Meta`, so `using = Db<A, B>` would
    probably work without a workaround.
  - It has the same struct-oriented model, so order and per-attribute grouping would still be
    hand-written.
- **attribute-derive 0.11.0** (MIT OR Apache-2.0):
  - It uses syn 3; its tree has 14 crates (`manyhow`, `quote-use`, `proc-macro-utils`,
    `interpolator`, …).
  - It is a clap-style flat struct of keys; its README lists function-like arguments such as
    `attr(view(a = "test"))` as a limitation, and vetter needs those for `range(...)`.

Neither changes the conclusion: both add more crates than darling and leave the cross-key
rules hand-written.

## Recommendation and the owner's options

1. **Adopt darling 0.24** (with syn 3).
   - Gains 38 code lines (−7%), "Did you mean" suggestions, and a declarative syntax layer.
   - Costs:
     - about +1.5 s on every clean build of the macro chain;
     - five extra crates and syn `extra-traits` for every user;
     - darling's MSRV floor of 1.88;
     - slower parsing (not material);
     - three blessed `.stderr` changes (two worse) and worse wording for non-typo unknown keys;
     - no recovery inside an attribute after a syntax error;
     - quoted paths and types accepted;
     - a 27-line workaround for validator types, plus the `PreservedStrExpr` trap to remember.
   - Work left from this prototype: bless 3 `.stderr` files and keep the 3 adapted assertions.
     Or spend extra code to restore vetter's wording, which eats the line savings.
2. **Keep the hand-written parser but simplify it.** darling only cut the syntax layer from 241
   to 192 code lines, so a hand simplification has a ceiling of a few dozen lines. The
   candidates are folding `parse_bounds` and `take()` into per-rule structs, or borrowing the
   "Did you mean" idea for unknown keys (which adds lines). These figures were not measured.
3. **Keep as is (recommended),** and optionally move the workspace to syn 3 as a separate,
   one-line change. It was measured to need no code change and to cost no build time, and it
   matches where serde, thiserror, tokio and clap already are.

## Reproducing

```bash
S=/tmp/claude-1000/s/249266402723/scratchpad

# Line counts (repeat in vetter-darling / darling-pure)
cd $S/vetter-baseline/crates/vetter-macros-core/src
ls parse.rs parse/*.rs model.rs | grep -v tests.rs | xargs wc -l
tokei -f parse.rs parse model.rs -e tests.rs

# Crate counts
cd $S/vetter-darling
cargo tree -p vetter-macros-core -e normal --prefix none --offline | sed 's/ (\*)//; s/ (proc-macro)//' | sort -u | wc -l
cargo tree -p vetter -e normal --prefix none --offline | sed 's/ (\*)//; s/ (proc-macro)//' | sort -u | wc -l

# Clean builds: one interleaved round of 3 runs x {debug, release} x 4 variants, then medians
rm -f $S/bench/results.csv && $S/bench/timing-round.sh
# (round data used above: $S/bench/round2.csv, summarized with python3 -I $S/bench/summarize.py)

# Parse speed
cd $S/bench/parse-bench/baseline && CRITERION_HOME=$S/bench/criterion-baseline CARGO_TARGET_DIR=$S/bench/target-bench-baseline cargo bench --offline --bench parse
cd $S/bench/parse-bench/darling  && CRITERION_HOME=$S/bench/criterion-darling  CARGO_TARGET_DIR=$S/bench/target-bench-darling  cargo bench --offline --bench parse

# Tests and diagnostics
cd $S/vetter-darling
cargo test -p vetter-macros-core --offline && cargo test -p vetter-macros-core --features async --offline
cargo test --test ui --offline           # 3 mismatches; diffs in $S/bench/ui-stderr.diff
just test                                 # default-features run fails only on vetter::ui
cargo fmt --all -- --check && cargo lint && cargo deny check
cargo +1.91 check --workspace --all-features --all-targets --locked

# Edge-case probes (baseline vs darling vs pure darling)
cd $S/bench/probe         && CARGO_TARGET_DIR=$S/bench/target-probe         cargo run -q --offline
cd $S/bench/probe-darling && CARGO_TARGET_DIR=$S/bench/target-probe-darling cargo run -q --offline
cd $S/bench/probe-pure    && CARGO_TARGET_DIR=$S/bench/target-probe-pure    cargo run -q --offline
```
