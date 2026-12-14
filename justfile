set positional-arguments

# Run every gate CI runs.
check: fmt-check lint test features test-doc doc deny msrv ui package

# Format the workspace.
fmt:
    cargo fmt --all

# Fail if the workspace is not formatted.
fmt-check:
    cargo fmt --all -- --check

# Clippy with every feature, warnings denied (the `cargo lint` alias).
lint:
    cargo lint

# nextest with every feature, then with the default features only.
test:
    cargo nextest run --workspace --all-features --locked
    cargo nextest run --workspace --locked

# Lint and test with no features, then every feature on its own, as the CI feature job does.
# A feature name applies to every workspace crate that declares it.
features:
    #!/usr/bin/env bash
    set -euo pipefail
    for feature in "" derive regex async; do
        echo "--- features: ${feature:-none}"
        cargo clippy --workspace --no-default-features ${feature:+--features "$feature"} --all-targets --locked -- -D warnings
        cargo nextest run --workspace --no-default-features ${feature:+--features "$feature"} --locked
    done

# Doctests (nextest does not run them).
test-doc:
    cargo test --workspace --all-features --doc --locked

# The size in bytes of every async walk's future or stream, for a small, a wide and a nested type
# and for `Box` and `Option` around the wide one (`tests/future_size.rs`). The tests guard the
# sizes, which `just test` checks too; this prints them.
future-sizes:
    cargo test --all-features --locked --test future_size -- --nocapture --test-threads=1

# Rustdoc with warnings denied, without features and with every feature, so a doc link to a
# feature-gated item cannot break either build.
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked --no-default-features
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked --all-features

# Package and verify every published crate as `cargo publish` would, against each other's packages.
package:
    cargo package --workspace --locked --allow-dirty

# Licenses, advisories, bans and sources.
deny:
    cargo deny check

# Build on the declared `rust-version` (installs that toolchain if missing), as the CI MSRV job does.
msrv:
    #!/usr/bin/env bash
    set -euo pipefail
    version=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
    rustup toolchain install "$version" --profile minimal --no-self-update
    cargo +"$version" check --workspace --all-features --all-targets --locked

# The compile-fail (trybuild) cases, on the `rust-version` toolchain their `.stderr` snapshots are
# written with; other toolchains ignore them. `TRYBUILD=overwrite just ui` rewrites the snapshots.
ui:
    #!/usr/bin/env bash
    set -euo pipefail
    version=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
    rustup toolchain install "$version" --profile minimal --no-self-update
    cargo +"$version" test --locked --test ui -- --ignored
    cargo +"$version" test --locked --features async --test ui_async -- --ignored
    cargo +"$version" test --locked --features regex --test ui_regex -- --ignored

# The divan benchmarks (`benches/`) with every feature; run on a quiet machine. A target limits
# the run, and the rest goes to divan, in every target including `all`; a leading `--` is dropped:
# `just bench timing --skip async`, `just bench alloc`, `just bench timing -- validate::Server`.
#   timing    the time benches with the system allocator: pure numbers
#   alloc     the same cases with divan's AllocProfiler: allocation counts and bytes
#   overview  every case with the profiler: time, throughput and allocations in one run
#   all       every target (the default)
bench target="all" *args:
    #!/usr/bin/env sh
    set -eu
    target=$1
    shift
    if [ "${1:-}" = "--" ]; then shift; fi
    case "$target" in
    all) cargo bench --all-features --bench timing --bench alloc --bench overview -- "$@" ;;
    timing | alloc | overview) cargo bench --all-features --bench "$target" -- "$@" ;;
    *) echo "bench: unknown target '$target' (timing, alloc, overview or all)" >&2; exit 2 ;;
    esac

# Run the benches and save the output to `target/bench/<name>.txt`, with a header of the date,
# commit (and a dirty marker), rustc, CPU and load. An optional first argument picks the target as
# in `bench`, and a `--` may precede the divan arguments: `just bench-save before timing -- validate
# --skip async`. The name `current` and the target names are taken. Prints the path.
bench-save name *args:
    scripts/bench-save.sh "$@"

# Compare saved runs: `just bench-diff before after`, or `just bench-diff before` to run the
# benches now (the target and arguments in `before`'s header, or those given after it) and compare
# against that. A bare word after `before` must name a saved run (`target/bench/<word>.txt`), or be
# a target; divan arguments start with `-` or come after `--`: `just bench-diff before -- validate::
# Server`. Anything else, and anything after `after`, exits 2 and lists the saved runs. One row per
# benchmark (keyed by target and path) with both medians, the change, the allocation change when
# both runs have it, and `SLOWER`/`faster` beyond the +-10% noise band. It informs and never gates.
bench-diff base *args:
    scripts/bench-diff.sh "$@"

# Profile one benchmark with samply: `just profile timing validate::Server::Valid`. The filter is
# required (a divan filter, a regex over the `::` path: profiling the whole suite is noise) and each
# matching case runs 5 seconds; more arguments go to divan. The scaling suite's counts table is
# skipped (`VETTER_BENCH_COUNTS=0`). The bench binary is built with debug info and frame pointers
# through the environment only, into `target/profile`, so normal builds stay valid. The profile is
# written to `target/profile/<name>.json.gz`, where `<name>` is the filter with every
# character other than a letter or digit turned into `_`; with `--save` the browser stays closed,
# and `samply load target/profile/<name>.json.gz` opens it later. Needs `mise install` for samply.
profile target filter *args:
    scripts/profile.sh "$@"

# Run a bench binary under `perf stat` and print the user-space hardware counters (instructions,
# cycles, branches, cache references and their misses) with IPC and the miss rates. Counters show
# why a case is fast or slow, as time cannot: `just bench-counters timing validate::Server::Valid`.
# They cover the whole bench process, divan's calibration included, so compare runs of the same
# filter and never read them as the cost of one call. Needs `perf`, an OS package that mise does
# not pin; without it this exits 2 and says how to install it.
bench-counters target filter="" *args:
    scripts/bench-counters.sh "$@"

# Top 40 functions by lines of LLVM IR, most first, over an example: `order` derives `Validate` and
# `Code` on a small shop, with nothing else in the build, so the table shows what the derives expand
# to and which vetter generics are instantiated per derived type (many copies mean monomorphisation
# cost). The `timing` bench target would be mostly divan. Another example replaces the first
# argument, a function name regex narrows it (`just llvm-lines order --filter Order`), and names
# are cut to 200 columns.
llvm-lines example="order" *args:
    #!/usr/bin/env sh
    set -eu
    example=$1
    shift
    output=$(cargo llvm-lines --all-features --example "$example" --sort lines "$@")
    printf '%s\n' "$output" | cut -c1-200 | head -n 42
