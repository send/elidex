#!/usr/bin/env bash
# Track direct Array field bindings outside array_index and array_length.
# The key is file, enclosing function and normalized binding. This lexical
# check does not infer Rust types. Named writes are handled at the storage
# boundary in stage 4 of the array storage plan.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/../.."
tools="$PWD/.claude/tools"
cd crates/script/elidex-js/src/vm
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

scan() {
    awk '
    FNR==1 { fn="module"; pending="" }
    {
        sub(/\/\/.*/, "")
        gsub(/"([^"\\]|\\.)*"/, "\"\"")
        if (/^}$/) fn="module"
        if (match($0, /(^|[[:space:]])fn[[:space:]]+[a-zA-Z0-9_]+/)) {
            fn=substr($0,RSTART,RLENGTH)
            sub(/^[[:space:]]*fn[[:space:]]+/,"",fn)
        }
        # Use field names rather than a variant path, so imports and aliases
        # cannot hide a binding. Ignore kind-only {..} patterns.
        line=pending $0
        pending=""
        gsub(/[[:space:]]/,"",line)
        while (index(line,"}") && match(line, /[A-Za-z0-9_:]+[{][^{}]*[}]/)) {
            binding=substr(line,RSTART,RLENGTH)
            line=substr(line,RSTART+RLENGTH)
            sub(/^(if)?let/,"",binding)
            if (binding ~ /[{,](ref)?(mut)?(elements|length_writable|element_integrity|indexed_descriptors)[:,}]/)
                print FILENAME, fn, binding
        }
        # Keep only the trailing incomplete pattern, including a variant
        # followed by an opening brace on the next line.
        if (line ~ /[{][^{}]*$/) {
            sub(/^.*[}]/, "", line)
            pending=line
        } else if (line ~ /[A-Za-z0-9_]$/) {
            sub(/^.*[^A-Za-z0-9_:]/, "", line)
            pending=line
        }
    }' "$@" | sort
}

# Exercise the same comparison on a clean fixture and three changes. A stale
# exception must fail even if the total number of accesses did not grow.
compare() {
    diff -u "$1" "$2"
}
printf '%s\n' 'fn read() {' 'let Alias' '{' 'elements: slots, ..' '} = src;' '}' > "$tmp/site"
(
    cd "$tmp"
    scan site > expected
    grep -Fxq 'site read Alias{elements:slots,..}' expected
    test "$(wc -l < expected | tr -d ' ')" = 1
    cp site clean
    for change in clean added replaced removed; do
        case "$change" in
            clean) ;;
            added) echo 'let Self::Array { length_writable, .. } = dst;' >> site ;;
            replaced) sed 's/slots/other/' clean > site ;;
            removed) : > site ;;
        esac
        scan site > actual
        rc=0
        compare expected actual >/dev/null || rc=$?
        if [ "$change" = clean ]; then test "$rc" = 0; else test "$rc" = 1; fi
    done
)
files=$(git grep -l -E 'elements|length_writable|element_integrity|indexed_descriptors' -- '*.rs' ':!tests/*' ':!gc/tests.rs' ':!array_index.rs' ':!array_length.rs')
test -n "$files"
# VM source paths are tracked Rust module names.
scan $files > "$tmp/live"
compare "$tools/array-access-sites.txt" "$tmp/live"
echo 'Array storage access trip-wire passed'
