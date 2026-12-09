#!/bin/sh
# Run a divan bench binary under `perf stat` and print the hardware counters with the derived
# instructions per cycle and the branch and cache miss rates. See the `bench-counters` recipe.
#
# Usage: scripts/bench-counters.sh <target> [filter] [divan args...]
#
# The binary is the release build `just bench` makes. The counters are user-space only (the `:u`
# modifier), which works with kernel.perf_event_paranoid = 2. Events this CPU or kernel lacks are
# left out. perf is an OS package: without it the script prints how to install it and exits 2.
#
# The counters cover the whole bench process: startup, divan's calibration and sampling of every
# selected case, not one call. They compare runs of the same filter (before and after a change),
# and are no absolute cost per call. `VETTER_BENCH_COUNTS=0` is set so the scaling suite's untimed
# counts table is not counted.
set -eu

if [ "$#" -lt 1 ]; then
    echo "usage: $0 <timing|alloc|overview> [filter] [divan args...]" >&2
    exit 2
fi

target=$1
shift

# `just bench-counters <target>` passes no filter: select every benchmark.
if [ "$#" -eq 0 ]; then
    set -- ""
fi

if ! command -v perf >/dev/null 2>&1; then
    {
        echo "bench-counters: perf not found. Install it:"
        echo "  Arch/CachyOS:  sudo pacman -S perf"
        echo "  Debian/Ubuntu: sudo apt install linux-tools-\$(uname -r)"
    } >&2
    exit 2
fi

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

binary=$("$root/scripts/bench-bin.sh" "$target")

events=
for event in instructions cycles branches branch-misses cache-references cache-misses; do
    if perf stat -x, -e "$event:u" true >/dev/null 2>&1; then
        events="${events:+$events,}$event:u"
    else
        echo "bench-counters: event $event is not available here; skipping it" >&2
    fi
done
if [ -z "$events" ]; then
    echo "bench-counters: no hardware counter is available (check kernel.perf_event_paranoid and the VM)" >&2
    exit 2
fi

mkdir -p "$root/target/bench"
out=$(mktemp "$root/target/bench/counters.XXXXXX")
trap 'rm -f "$out"' EXIT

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

# A filter that matches nothing (or arguments divan rejects) would count only startup and exit 0.
listed=$(precheck "$@") || {
    echo "bench-counters: the bench binary rejected its arguments:" >&2
    echo "$listed" >&2
    exit 2
}
if [ -z "$(printf '%s' "$listed" | tr -d ' \n')" ]; then
    echo "bench-counters: the filter matches no benchmark in $target: $*" >&2
    exit 2
fi

status=0
VETTER_BENCH_COUNTS=0 perf stat -x, -e "$events" -o "$out" "$binary" --bench "$@" || status=$?
if [ "$status" -ne 0 ]; then
    echo "bench-counters: the bench run failed ($status)" >&2
    exit "$status"
fi

echo
echo "counters (user space, the whole bench process incl. divan's calibration; compare runs of the same filter) for $target $*"
# perf's CSV rows are `value,unit,event,...`; a counter it could not read has a value starting `<`.
# Intel hybrid CPUs name events per core type (`cpu_core/instructions/u`); the prefix and the
# modifier are dropped so the totals add up over the core types and the derived rates still work.
awk -F, '
    function warn(rate, need) { printf "bench-counters: %s not derived: %s missing or zero\n", rate, need > "/dev/stderr" }
    /^#/ || NF < 3 { next }
    {
        event = $3
        sub(/^cpu_[a-z]+\//, "", event)
        sub(/(:u|\/u)$/, "", event)
        value = $1
        if (!(event in order)) { order[event] = ++events; name[events] = event }
        if (value ~ /^</) { note[event] = value; next }
        count[event] += value
        seen[event] = 1
    }
    END {
        for (i = 1; i <= events; i++) {
            e = name[i]
            if (e in seen) printf "  %-18s %18.0f\n", e, count[e]
            else printf "  %-18s %s\n", e, note[e]
        }
        if (count["instructions"] && count["cycles"])
            printf "  %-18s %18.2f\n", "IPC", count["instructions"] / count["cycles"]
        else
            warn("IPC", "instructions or cycles")
        if (count["branches"] && ("branch-misses" in seen))
            printf "  %-18s %17.2f%%\n", "branch miss rate", 100 * count["branch-misses"] / count["branches"]
        else
            warn("branch miss rate", "branches or branch-misses")
        if (count["cache-references"] && ("cache-misses" in seen))
            printf "  %-18s %17.2f%%\n", "cache miss rate", 100 * count["cache-misses"] / count["cache-references"]
        else
            warn("cache miss rate", "cache-references or cache-misses")
    }
' "$out"
