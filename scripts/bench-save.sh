#!/bin/sh
# Run the divan benchmarks and save the output, with a header describing the machine and tree,
# to target/bench/<name>.txt. Prints the path.
#
# Usage: scripts/bench-save.sh <name> [target] [--] [divan args...]
#
# <target> is `timing`, `alloc`, `overview` or `all` (the default: every bench target). It and the
# arguments are stored in the header (`# target:`, `# args:`) so `bench-diff.sh` can rerun the same
# selection. The arguments are split on whitespace when rerun, so quote nothing in them.
set -eu

if [ "$#" -lt 1 ]; then
    echo "usage: $0 <name> [target] [--] [divan args...]" >&2
    exit 2
fi

name=$1
shift

case $name in
*/* | "" | .* | current | timing | alloc | overview | all)
    echo "bench-save: name must be a plain file stem that is not a target name or 'current', got '$name'" >&2
    exit 2
    ;;
esac

target=all
case ${1:-} in
timing | alloc | overview | all)
    target=$1
    shift
    ;;
esac

# A `--` between the target and the divan arguments is the separator `just` users write; drop it.
if [ "${1:-}" = "--" ]; then
    shift
fi

if [ "$target" = all ]; then
    selection="--bench timing --bench alloc --bench overview"
else
    selection="--bench $target"
fi

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

out=target/bench/$name.txt
mkdir -p target/bench

commit=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)
if [ -n "$(git status --porcelain 2>/dev/null)" ]; then
    commit="$commit-dirty"
fi

cpu=$(sed -n 's/^model name[[:space:]]*:[[:space:]]*//p' /proc/cpuinfo 2>/dev/null | head -n 1)
if [ -z "$cpu" ]; then
    cpu=$(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown)
fi

if [ -r /proc/loadavg ]; then
    load=$(cut -d ' ' -f 1-3 /proc/loadavg)
else
    load=$(uptime | sed 's/.*load averages*: *//')
fi

{
    echo "# vetter bench"
    echo "# date: $(date '+%Y-%m-%d %H:%M:%S %z')"
    echo "# commit: $commit"
    echo "# rustc: $(rustc -V)"
    echo "# cpu: $cpu"
    echo "# load: $load"
    echo "# target: $target"
    echo "# args: $*"
    echo
} >"$out"

status=0
# shellcheck disable=SC2086 # the selection is split on whitespace by design
cargo bench --all-features $selection -- --color never "$@" >>"$out" 2>&1 || status=$?

if [ "$status" -ne 0 ]; then
    echo "bench-save: cargo bench failed ($status); see $out" >&2
    exit "$status"
fi

echo "$out"
