When you need to commit anything use `mise exec -- git <command>` in order to load the correct git profiles via mise.

## What vetter is

A standalone validation crate: typed, declarative rules with static dispatch and no allocation
on success, and errors in the style of `std::io::Error`. The design is the Claude Doc
"Validation system: rough design"; plans live in `docs/plans/`.

## Crate boundaries

- **The core crate lives at the repository root.** `crates/vetter-macros-core` holds the
  expansion logic as `proc_macro2` functions (reusable by aquifer's `derive(Config)`);
  `crates/vetter-macros` is a thin proc-macro shell over it.
- **vetter never depends on aquifer or upwell.** Aquifer depends on vetter behind a feature;
  upwell knows nothing of vetter, and `vetter-upwell` (a later crate) plugs into upwell.
- **The core stays synchronous and runtime-agnostic.** The `async` feature uses native
  `async fn` in traits with `Send` futures: no `async-trait`, no runtime, no `futures`.
- **Features only add API.** Enabling a feature never changes an existing signature or
  behaviour, and no feature leans on another being enabled.
- **Generated code never contains `cfg` attributes.** Optional output is gated by vetter's own
  features through `__private` macros such as `if_async!`, so a feature turned on by another
  crate cannot break a derive. Generated code names vetter through the `crate` path (`::vetter`
  unless `#[validate(crate = ...)]`) and keeps user spans.
- **Never print values.** Messages, `Display` and `Debug` of errors name paths, kinds, rules
  and constraints only: validated values often hold credentials.

## GitHub delivery workflow

- **PR ownership.** The project owner reviews, approves, and merges pull requests. Agents must
  never merge a pull request, even when CI and automated review are green.
- **Branch names.** `<branch-type>/<module>/<issue-or-feature>`, such as `feat/core/rules`.
- **Size and stacks.** Aim for 500–1000 changed code lines per PR (tests and docs excluded);
  related PRs go in a GitHub stack (`gh stack`).
- **Squash merges** with conventional titles: `type(scope)!: summary (#issue)`. Pull requests,
  release branches included, are squash-merged (or rebased), never merged with a merge commit.
- The default branch is `master`, and holds only stable versions. **While a release branch is
  open, pull requests target it, not `master`.**

## Releases

Releases run through [release-flow](https://github.com/retrokiller543/release-flow)
(`.github/workflows/release.yaml`, `release-plz.toml`); the README there describes the flow.
vetter, vetter-macros and vetter-macros-core are released in lockstep, with one version, one
changelog and one tag (`v<version>`).

- **Generated changelog.** The release PR writes `CHANGELOG.md` from the conventional commits
  since the last release; never edit it by hand. The squash-merged PR title is the entry, so
  write it for a reader of the changelog, with `!` for a breaking change.
- **Versions.** The workspace stays at `0.0.0` until the first release, which runs *Release*
  with `version: 0.1.0`: on `master` for a stable `0.1.0`, or on a release branch with `pre: pre`
  for `0.1.0-pre.1`. Never edit the version by hand: the release PR sets it, and merging it
  publishes.
- **Pre-releases** (`X.Y.Z-pre.N`, `X.Y.Z-rc.N`) publish from the release branch. For the
  stable `X.Y.Z`, squash-merge the release branch into `master` at its last pre-release:
  release-flow's `publish` then writes the changelog since that pre-release, sets the stable
  version, folds the pre-releases' sections in, commits `chore: release vX.Y.Z` to `master` and
  publishes it. Running *Release* on the release branch with an empty `pre` first, to set the
  stable version there, works too.

## Before every commit / PR

- **Format.** `just fmt`; `cargo fmt --all -- --check` must pass.
- **Lint.** `cargo lint` (clippy, workspace, all targets and features, `-D warnings`).
- **Everything.** `just check` runs every gate CI runs: fmt, lint, tests, the feature matrix
  (`just features`), doctests, rustdoc, `cargo deny check`, packaging and the MSRV build.
- **Benchmarks.** Not part of `just check`. `just bench [timing|alloc|overview]` runs the divan
  benches; `just bench-save <name>` stores a run in `target/bench/`, and `just bench-diff <base> [new]`
  compares two runs (or one against a run now). `just profile <target> <filter> [--save]` records a
  samply profile (needs `kernel.perf_event_paranoid <= 1`), `just bench-counters <target> [filter]`
  prints `perf stat` counters with IPC and miss rates (needs the OS package `perf`), and
  `just llvm-lines [example]` ranks the LLVM IR a derive generates. samply, cargo-llvm-lines and
  shellcheck are pinned in `mise.toml`; `perf` is not.

## Tests

- `just test` runs nextest with all features, then with the default features only; doctests
  run with `just test-doc`. No retries: intermittent failures must stay visible.
- Unit tests live in a sibling `<module>/tests.rs`, declared with `#[cfg(test)] mod tests;`,
  never inline. Integration tests live in `tests/`; derive compile-fail cases in `tests/ui/`
  (trybuild, `.rs` + `.stderr`).
- A split test module's `mod.rs` holds only shared fixtures and `mod` lines. An integration
  test root (`tests/<name>.rs`) is exempt: it may keep a few tests beside its fixtures.

## Code organization

- Files around 400 lines are a strong signal to split into a directory module.
- Non-leaf modules hold only `mod` declarations and re-exports.
- Boy-scout rule: improve nearby structure rather than growing a difficult file.
