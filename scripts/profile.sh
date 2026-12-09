#!/bin/sh
# Profile one divan benchmark with samply. See the `profile` recipe in the justfile.
#
# Usage: scripts/profile.sh <target> <filter> [--save] [divan args...]
#
# The bench binary is built with debug info and frame pointers, set through the environment only
# (no profile in Cargo.toml changes), into target/profile so the normal builds stay valid. divan
# runs the cases whose path matches <filter> (a divan filter: a regex over the `::` path, such as
# `validate::Server::Valid`) for at least 5 seconds each, so the profile is mostly the code under
# test. The filter is required: profiling the whole suite is noise. `VETTER_BENCH_COUNTS=0` skips
# the scaling suite's counts table, which would otherwise be most of what the profile records.
#
# The profile goes to target/profile/<name>.json.gz, where <name> is the filter with every
# character other than a letter or digit turned into `_`. With --save samply exits without
# opening the browser; open it later with `samply load target/profile/<name>.json.gz`. Otherwise
# samply opens the profile in the Firefox Profiler when the run ends. The scaling cases cap their
# time at 0.3 s, so --max-time is raised along with --min-time; --min-time and --max-time given by
# the caller replace those defaults.
set -eu

if [ "$#" -lt 2 ]; then
    echo "usage: $0 <timing|alloc|overview> <filter> [--save] [divan args...]" >&2
    exit 2
fi

target=$1
filter=$2
shift 2

save=0
# Rotate the arguments once, dropping --save and keeping the rest in order.
count=$#
while [ "$count" -gt 0 ]; do
    arg=$1
    shift
    count=$((count - 1))
    if [ "$arg" = --save ]; then
        save=1
    else
        set -- "$@" "$arg"
    fi
done

if ! command -v samply >/dev/null 2>&1; then
    echo "profile: samply not found; run \`mise install\`" >&2
    exit 2
fi

paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo 0)
if [ "$paranoid" -gt 1 ]; then
    {
        echo "profile: samply needs kernel.perf_event_paranoid <= 1 (it is $paranoid). Lower it with:"
        echo "  echo 1 | sudo tee /proc/sys/kernel/perf_event_paranoid"
    } >&2
    exit 2
fi

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

CARGO_TARGET_DIR=$root/target/profile
CARGO_PROFILE_BENCH_DEBUG=true
RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C force-frame-pointers=yes"
VETTER_BENCH_COUNTS=0
export CARGO_TARGET_DIR CARGO_PROFILE_BENCH_DEBUG RUSTFLAGS VETTER_BENCH_COUNTS

binary=$(scripts/bench-bin.sh "$target")

# Lists the benchmarks the arguments select, leaving out --test, which is not a listing option.
precheck() {
    count=$#
    while [ "$count" -gt 0 ]; do
        arg=$1
        shift
        count=$((count - 1))
        [ "$arg" = --test ] || set -- "$@" "$arg"
    done
    VETTER_BENCH_COUNTS=0 "$binary" --bench "$@" --list 2>&1
}

# A filter that matches nothing (or arguments divan rejects) would record an empty profile and exit 0.
listed=$(precheck "$filter" "$@") || {
    echo "profile: the bench binary rejected its arguments:" >&2
    echo "$listed" >&2
    exit 2
}
if [ -z "$(printf '%s' "$listed" | tr -d ' \n')" ]; then
    echo "profile: the filter '$filter' matches no benchmark in $target" >&2
    exit 2
fi

# Default times, unless the caller gave their own.
have_min=0
have_max=0
for arg in "$@"; do
    case $arg in
    --min-time | --min-time=*) have_min=1 ;;
    --max-time | --max-time=*) have_max=1 ;;
    esac
done
if [ "$have_max" -eq 0 ]; then
    set -- --max-time 30 "$@"
fi
if [ "$have_min" -eq 0 ]; then
    set -- --min-time 5 "$@"
fi

name=$(printf '%s' "$filter" | tr -c 'A-Za-z0-9\n' '_' | sed 's/^_*//; s/_*$//')
if [ -z "$name" ]; then
    name=profile
fi

mkdir -p target/profile
out=target/profile/$name.json.gz

if [ "$save" -eq 1 ]; then
    samply record --save-only --output "$out" "$binary" --bench "$filter" "$@"
    echo "$out"
    echo "open it with: samply load $out" >&2
else
    samply record --output "$out" "$binary" --bench "$filter" "$@"
fi
