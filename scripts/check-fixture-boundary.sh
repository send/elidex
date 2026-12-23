#!/usr/bin/env bash
# Check the default workspace build on the host target (C0b, D-17 (4)).
# Normal and build edges must never enable a workspace crate's fixtures.
# Inactive feature combinations remain #11-test-only-feature-boundary-guard.
set -euo pipefail

# Read resolved features, including forwarded features. Cargo failure is fatal.
# Use Cargo's own package labels as opaque identities in both trees. The
# depth-zero roots are the workspace members. This also distinguishes a
# registry crate of the same name without comparing shell and Cargo paths.
args=(--workspace -e normal,build --prefix none)
members="$(cargo tree "${args[@]}" --depth 0 --format '{p}|')"
tree="$(cargo tree "${args[@]}" --format '{p}|{f}|')"

# Require a known member and at least one populated feature list. An empty
# workspace or a changed output format must not silently pass the check.
awk -F '[|]' '
  $0 == "---" { reading_tree = 1; next }
  !reading_tree { if (NF == 2 && $1 != "") member[$1] = 1; next }
  ($1 in member) && NF >= 3 {
    if ($1 ~ /^elidex-ecs v/) ecs = 1
    if ($2 != "") features = 1
    if (("," $2 ",") ~ /,fixtures,/) {
      print "check-fixture-boundary: fixtures enabled outside [dev-dependencies] for " $1 > "/dev/stderr"
      failed = 1
    }
  }
  END {
    if (!ecs || !features) {
      print "check-fixture-boundary: missing workspace member or feature data" > "/dev/stderr"
      exit 1
    }
    if (failed) exit 1
  }
' <<<"$members
---
$tree"

echo 'check-fixture-boundary: ok (no workspace fixtures on normal or build edges)'
