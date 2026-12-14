#!/bin/sh
# Compare two saved divan benchmark runs: one row per benchmark leaf with the base and new
# median, the change, and the allocation count and bytes change when both runs have them.
# Rows beyond the noise band (+-10%, see docs/plans/2026-12-08-violations-walk/spike.md) are
# flagged. It informs and never gates: a comparison always exits 0 (a usage error exits 2).
#
# Usage: scripts/bench-diff.sh <base> [new | [target] [--] [divan args...]]
#
# <base> and <new> are names of saved runs under target/bench/ (without `.txt`) or paths. A bare
# word after <base> must name a saved run, or be a target (`timing`, `alloc`, `overview`, `all`)
# when no <new> is given; divan arguments start with `-` or come after `--`
# (`bench-diff.sh before -- validate::Server`). Anything else, and anything after <new>, exits 2,
# listing the saved runs. Without <new> the benchmarks run now, with the target and divan
# arguments given here, and otherwise the ones stored in <base>'s header, and are compared
# against <base>. A benchmark is keyed by its target (the first word of divan's root line) and
# its path, so a run of `all` holds each benchmark once per target.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)

saved_runs() {
    echo "saved runs:" >&2
    found=0
    for file in "$root"/target/bench/*.txt; do
        [ -f "$file" ] || continue
        found=1
        stem=${file##*/}
        echo "  ${stem%.txt}" >&2
    done
    [ "$found" -eq 1 ] || echo "  (none)" >&2
}

usage() {
    echo "usage: $0 <base> [new | [target] [--] [divan args...]]" >&2
    echo "  a bare word after <base> must be a saved run; divan arguments start with '-' or follow '--'" >&2
    saved_runs
    exit 2
}

if [ "$#" -lt 1 ]; then
    usage
fi

resolve() {
    if [ -f "$1" ]; then
        echo "$1"
    elif [ -f "$root/target/bench/$1.txt" ]; then
        echo "$root/target/bench/$1.txt"
    else
        echo "bench-diff: no saved run '$1' (looked for it as a path and in target/bench/)" >&2
        saved_runs
        exit 2
    fi
}

base=$(resolve "$1")
shift
new=
target=
now=

case ${1:-} in
"" | -*) ;;
timing | alloc | overview | all)
    target=$1
    shift
    case ${1:-} in
    "" | -*) ;;
    *)
        echo "bench-diff: '$1' follows the target; divan arguments start with '-' or follow '--'" >&2
        saved_runs
        exit 2
        ;;
    esac
    ;;
*)
    if [ -f "$1" ] || [ -f "$root/target/bench/$1.txt" ]; then
        new=$(resolve "$1")
        shift
    else
        echo "bench-diff: '$1' is not a saved run; divan arguments start with '-' or follow '--'" >&2
        saved_runs
        exit 2
    fi
    ;;
esac

if [ "${1:-}" = "--" ]; then
    shift
fi

if [ -n "$new" ] && [ "$#" -gt 0 ]; then
    echo "bench-diff: unexpected arguments after the saved run: $*" >&2
    saved_runs
    exit 2
fi

mkdir -p "$root/target/bench"
tmp=$(mktemp -d "$root/target/bench/diff.XXXXXX")
# A run-now file is removed whatever happens, so a failed run does not stay among the saved runs;
# its last lines go to stderr first, since bench-save points at the file and cargo's error is in it.
# shellcheck disable=SC2329 # run by the trap
cleanup() {
    status=$?
    if [ -n "$now" ] && [ -f "$root/target/bench/$now.txt" ]; then
        if [ "$status" -ne 0 ]; then
            echo "bench-diff: the run now failed; the end of its output:" >&2
            tail -n 20 "$root/target/bench/$now.txt" >&2
        fi
        rm -f "$root/target/bench/$now.txt"
    fi
    rm -rf "$tmp"
}
trap cleanup EXIT
trap 'exit 1' INT TERM

if [ -z "$new" ]; then
    if [ -z "$target" ]; then
        target=$(sed -n 's/^# target: *//p' "$base" | head -n 1)
    fi

    if [ "$#" -eq 0 ]; then
        stored=$(sed -n 's/^# args: *//p' "$base" | head -n 1)
        set -f
        # shellcheck disable=SC2086 # the stored arguments are split on whitespace by design
        set -- $stored
        set +f
    fi

    now=diff-now-$$
    "$root/scripts/bench-save.sh" "$now" "${target:-all}" "$@" >/dev/null
    new=$root/target/bench/$now.txt
fi


# Reduces divan's tree output to `key<TAB>median_ns<TAB>allocs<TAB>bytes` lines. The key is the
# target (the first word of divan's root line, when it is timing, alloc or overview; the older
# `validate` and `scaling` targets, which used the system allocator, count as `timing`) and the
# path. Allocations are `-` in a target that has no allocation rows at all (`timing`), and 0 for a
# row without them in one that has (divan prints no allocation rows for a benchmark that
# allocates nothing). The tree is made
# ASCII first so that columns are characters in any awk, and the depth of a row is the column of
# its `+-` or backtick-dash marker divided by 3. The cells of a row are counted from the right,
# because the tree prefix contains bars of its own.
parse() {
    LC_ALL=C sed -e 's/├─/+-/g' -e 's/╰─/`-/g' -e 's/│/|/g' -e 's/µ/u/g' "$1" | LC_ALL=C awk '
function trim(s) { gsub(/^ +| +$/, "", s); return s }
function scale(unit) {
    if (unit == "ps") return 0.001
    if (unit == "ns" || unit == "B") return 1
    if (unit == "us" || unit == "KB") return 1000
    if (unit == "ms" || unit == "MB") return 1000000
    if (unit == "s" || unit == "GB") return 1000000000
    if (unit == "KiB") return 1024
    if (unit == "MiB") return 1048576
    if (unit == "GiB") return 1073741824
    return -1
}
function amount(cell,    parts, n, value, unit, last) {
    n = split(trim(cell), parts, " ")
    value = parts[1]
    unit = parts[2]
    if (n == 1) {
        last = substr(value, length(value))
        if (last == "K") { value = substr(value, 1, length(value) - 1) * 1000; return value }
        if (last == "M") { value = substr(value, 1, length(value) - 1) * 1000000; return value }
        return value + 0
    }
    if (scale(unit) < 0) return -1
    return value * scale(unit)
}
BEGIN { OFS = "\t"; tgt = "" }
index($0, "|") == 0 { next }
{
    line = $0
    marked = match(line, /[+`]- /) && substr(line, 1, RSTART - 1) ~ /^[| ]*$/

    if (marked) {
        depth = int((RSTART - 1) / 3)
        rest = substr(line, RSTART + 3)
        n = split(rest, cell, "|")
        tokens = split(trim(cell[1]), tok, " ")
        path[depth] = tok[1]
        key = path[0]
        for (i = 1; i <= depth; i++) key = key "/" path[i]
        if (tgt != "") key = tgt "/" key
        cur = ""
        mode = ""

        if (tokens >= 3 && n >= 3) {
            cur = key
            if (!(key in time)) { order[++count] = key; ktgt[key] = tgt }
            time[key] = amount(cell[3])
            allocs[key] = "-"
            bytes[key] = "-"
        }
        next
    }

    n = split(line, cell, "|")
    if (n < 6) next
    label = trim(cell[n - 5])

    if (label ~ /fastest/) {
        split(label, root, " ")
        tgt = (root[1] == "timing" || root[1] == "alloc" || root[1] == "overview") ? root[1] : ""
        if (root[1] == "validate" || root[1] == "scaling") tgt = "timing"
        cur = ""
        mode = ""
        next
    }
    if (cur == "") next

    if (label ~ /:$/) { mode = label; step = 0; if (mode == "alloc:") hasalloc[tgt] = 1; next }
    if (mode == "") next

    step++
    if (mode == "alloc:" && step == 1) allocs[cur] = amount(cell[n - 3])
    if (mode == "alloc:" && step == 2) bytes[cur] = amount(cell[n - 3])
    if (step == 2) mode = ""
}
END {
    for (i = 1; i <= count; i++) {
        k = order[i]
        if (allocs[k] == "-" && hasalloc[ktgt[k]]) { allocs[k] = 0; bytes[k] = 0 }
        print k, time[k], allocs[k], bytes[k]
    }
}
'
}

parse "$base" >"$tmp/base.tsv"
parse "$new" >"$tmp/new.tsv"

header() {
    sed -n 's/^# \([a-z]*\): */  \1: /p' "$1" | grep -E '^  (date|commit|rustc|cpu|load|target|args):' || true
}

echo "base: $base"
header "$base"
if [ -n "$now" ]; then
    echo "new:  (run now)"
else
    echo "new:  $new"
fi
header "$new"
echo
LC_ALL=C awk -F '\t' '
function human(ns) {
    if (ns >= 1e9) return sprintf("%.4g s", ns / 1e9)
    if (ns >= 1e6) return sprintf("%.4g ms", ns / 1e6)
    if (ns >= 1e3) return sprintf("%.4g us", ns / 1e3)
    return sprintf("%.4g ns", ns)
}
function size(b) {
    if (b >= 1e9) return sprintf("%.4g GB", b / 1e9)
    if (b >= 1e6) return sprintf("%.4g MB", b / 1e6)
    if (b >= 1e3) return sprintf("%.4g KB", b / 1e3)
    return sprintf("%.4g B", b)
}
function targetof(k,    word) {
    word = substr(k, 1, index(k, "/") - 1)
    return (word == "timing" || word == "alloc" || word == "overview") ? word : ""
}
function shown(k) { return strip ? substr(k, length(onlytarget) + 2) : k }
function change(a, b) {
    if (a == b) return "="
    if (a == 0) return "new"
    return sprintf("%+.1f%%", (b - a) / a * 100)
}

FILENAME == ARGV[1] { btime[$1] = $2; balloc[$1] = $3; bbytes[$1] = $4; border[++bn] = $1; next }
{
    nkey[++nn] = $1
    ntime[$1] = $2
    nalloc[$1] = $3
    nbytes[$1] = $4
}
END {
    # One target in both runs: its prefix adds nothing to a row, though rows are compared by the full key.
    for (i = 1; i <= bn; i++) seen[targetof(border[i])] = 1
    for (i = 1; i <= nn; i++) seen[targetof(nkey[i])] = 1
    distinct = 0
    for (t in seen) { distinct++; onlytarget = t }
    strip = (distinct == 1 && onlytarget != "")

    for (i = 1; i <= nn; i++) {
        k = nkey[i]
        if (!(k in btime)) { onlynew[++no] = shown(k); continue }

        # A median can round to 0 ns, and a change from 0 has no percentage.
        delta = btime[k] > 0 ? (ntime[k] - btime[k]) / btime[k] * 100 : 0
        flag = ""
        if (delta > 10) { flag = "SLOWER"; slower++ }
        if (delta < -10) { flag = "faster"; faster++ }

        extra = ""
        if (balloc[k] != "-" && nalloc[k] != "-") {
            extra = "allocs " balloc[k] " -> " nalloc[k] " (" change(balloc[k], nalloc[k]) "), " \
                size(bbytes[k]) " -> " size(nbytes[k]) " (" change(bbytes[k], nbytes[k]) ")"
        }

        both++
        rk[both] = shown(k)
        r1[both] = human(btime[k])
        r2[both] = human(ntime[k])
        r3[both] = btime[k] > 0 ? sprintf("%+.1f%%", delta) : (ntime[k] == btime[k] ? "=" : "n/a")
        r4[both] = flag
        r5[both] = extra
        if (length(rk[both]) > width) width = length(rk[both])
    }

    printf "%-*s  %11s  %11s  %8s  %-6s  %s\n", width, "benchmark", "base median", "new median", "change", "flag", "allocations"
    for (i = 1; i <= both; i++)
        printf "%-*s  %11s  %11s  %8s  %-6s  %s\n", width, rk[i], r1[i], r2[i], r3[i], r4[i], r5[i]

    for (i = 1; i <= bn; i++) if (!(border[i] in ntime)) onlybase[++ob] = shown(border[i])

    if (ob > 0) { print ""; print "only in base (" ob "):"; for (i = 1; i <= ob; i++) print "  " onlybase[i] }
    if (no > 0) { print ""; print "only in new (" no "):"; for (i = 1; i <= no; i++) print "  " onlynew[i] }

    print ""
    printf "%d compared, %d slower and %d faster beyond +-10%%, %d only in base, %d only in new\n", both, slower, faster, ob, no
}
' "$tmp/base.tsv" "$tmp/new.tsv"

exit 0
