#!/bin/sh
# Build one bench target and print the path of its executable. Everything cargo says goes to
# stderr; stdout carries only the path. The environment (RUSTFLAGS, CARGO_TARGET_DIR, profile
# overrides) is the caller's, so a caller can build the binary the way it needs it.
#
# Usage: scripts/bench-bin.sh <target>
#
# The target is `timing`, `alloc` or `overview`. It reads cargo's JSON messages with grep and sed,
# so it needs no jq: each message is one line, and the one for a built bench target carries
# `"kind":["bench"]`, the target name and the `executable` path.
set -eu

if [ "$#" -ne 1 ]; then
    echo "usage: $0 <timing|alloc|overview>" >&2
    exit 2
fi

target=$1
case $target in
timing | alloc | overview) ;;
*)
    echo "bench-bin: unknown target '$target' (timing, alloc or overview)" >&2
    exit 2
    ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

messages=$(cargo bench --all-features --bench "$target" --no-run \
    --message-format=json,json-render-diagnostics) || {
    echo "bench-bin: cargo bench --no-run failed" >&2
    exit 1
}

binary=$(printf '%s\n' "$messages" |
    grep '"kind":\["bench"\]' |
    grep "\"name\":\"$target\"" |
    sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' |
    tail -n 1)

if [ -z "$binary" ] || [ ! -x "$binary" ]; then
    echo "bench-bin: no executable found for bench target '$target'" >&2
    exit 1
fi

echo "$binary"
