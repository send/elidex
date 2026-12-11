#!/usr/bin/env bash
# Trip-wire: no `env!("CARGO_MANIFEST_DIR")` under crates/ except as the path
# prefix of an `include_bytes!(concat!(` / `include_str!(concat!(` invocation.
#
# Why: `env!` bakes the manifest dir into the test binary at COMPILE time. When a
# target dir is shared between worktrees, cargo reuses another worktree's test
# binary without rebuilding, so a test that walks the source tree through that
# baked path silently scans the OTHER worktree's tree, or fails with NotFound once
# that tree is gone. cargo / nextest set `CARGO_MANIFEST_DIR` in the environment at
# run time and it points at the running package, so tests that read files at run
# time use `std::env::var_os("CARGO_MANIFEST_DIR")`.
#
# The one legitimate compile-time use is `include_bytes!` / `include_str!`: the
# bytes are embedded in the binary, so no path is resolved at run time.
#
# Matcher: per file, a line holding `env!("CARGO_MANIFEST_DIR")` is allowed when
# it is inside such an invocation, i.e. the same line already contains
# `include_bytes!(concat!(` / `include_str!(concat!(` before it, or the previous
# non-blank line ENDS with that opener (the rustfmt-wrapped form, where `env!(..)`
# is the first argument on the next line). Looking at the opener rather than
# counting parentheses keeps the check to two plain regexes; a false allow needs
# the opener to be written right before the call, which is the form we allow.
# Comment lines (`//`) are ignored: they describe, they do not resolve a path.
#
# Self-test (positive + negative controls, the layout-box-reader precedent): the
# scan runs first on scratch samples — a bare `env!`, a bare `env!` after an
# unrelated line, and the same-line / next-line include forms — and the wire is
# not trusted unless it fires on the former and passes the latter.
#
# Run from anywhere; the root is resolved from this file's path.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"

red()   { printf '\033[31m%s\033[0m\n' "$*"; }
green() { printf '\033[32m%s\033[0m\n' "$*"; }

# scan FILE...: print `file:line: text` for each disallowed use.
scan() {
  awk '
    FNR == 1 { prev = "" }
    {
      line = $0
      if (line ~ /^[ \t]*\/\//) next
      if (index(line, "env!(\"CARGO_MANIFEST_DIR\")") > 0) {
        pre = substr(line, 1, index(line, "env!(\"CARGO_MANIFEST_DIR\")") - 1)
        if (pre !~ /include_(bytes|str)!\([ \t]*concat!\([ \t]*$/ \
            && prev !~ /include_(bytes|str)!\([ \t]*concat!\([ \t]*$/) {
          t = line; sub(/^[ \t]+/, "", t)
          printf "%s:%d: %s\n", FILENAME, FNR, t
        }
      }
      if (line !~ /^[ \t]*$/) {
        prev = line
        sub(/[ \t]+$/, "", prev)
      }
    }
  ' "$@"
}

# Controls: scratch files, each proven to fire or to pass.
if ! dir="$(mktemp -d)" || [ -z "$dir" ] || [ ! -d "$dir" ]; then
  red "FAIL: manifest-dir wire self-test could not create a scratch dir — not trustworthy."
  exit 1
fi
trap 'rm -rf "$dir"' EXIT
printf '%s\n' 'let r = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");' > "$dir/bare.rs"
printf '%s\n' 'let a = 1;' '    let r = Path::new(' '        env!("CARGO_MANIFEST_DIR"),' > "$dir/bare_wrapped.rs"
printf '%s\n' 'let b = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/x"));' > "$dir/inc_same_line.rs"
printf '%s\n' 'let b = include_str!(concat!(' '    env!("CARGO_MANIFEST_DIR"),' '    "/x"' '));' > "$dir/inc_next_line.rs"
printf '%s\n' 'let b = include_bytes!(concat!(' '' '    env!("CARGO_MANIFEST_DIR"),' '    "/x"' '));' > "$dir/inc_blank_between.rs"
printf '%s\n' '// env!("CARGO_MANIFEST_DIR") in a comment' > "$dir/comment.rs"
ctl_ok=0
for f in bare bare_wrapped; do
  if [ -z "$(scan "$dir/$f.rs")" ]; then
    red "FAIL: self-test — '$f' (a disallowed use) was NOT caught. The wire cannot fire."
    ctl_ok=1
  fi
done
for f in inc_same_line inc_next_line inc_blank_between comment; do
  if [ -n "$(scan "$dir/$f.rs")" ]; then
    red "FAIL: self-test — '$f' (an allowed form) was reported. The wire reds a healthy tree."
    ctl_ok=1
  fi
done
[ "$ctl_ok" -eq 0 ] || exit 1

echo "trip-wire: env!(\"CARGO_MANIFEST_DIR\") outside include_bytes!/include_str!(concat!(..))"
cd "$ROOT"
files="$(git ls-files 'crates/*.rs')"
# Population control: an empty file list (wrong pathspec / cwd) would read as OK.
if [ -z "$files" ]; then
  red "FAIL: scanned no Rust files under crates/ — the pathspec is wrong."
  exit 1
fi
# shellcheck disable=SC2086  # unquoted on purpose: one argument per tracked path
hits="$(scan $files)"
if [ -n "$hits" ]; then
  red "FAIL: compile-time env!(\"CARGO_MANIFEST_DIR\") used for a path resolved at run time"
  printf '%s\n' "$hits"
  echo "  Use the run-time value instead:"
  echo "    std::env::var_os(\"CARGO_MANIFEST_DIR\").expect(\"the test runner sets CARGO_MANIFEST_DIR at run time\")"
  echo "  Why: env! bakes the path into the test binary at compile time. A target dir"
  echo "  shared between worktrees reuses another worktree's binary without rebuilding,"
  echo "  so the test silently scans that other tree (or fails NotFound once it is gone)."
  echo "  Only include_bytes!(concat!(..)) / include_str!(concat!(..)) may use env!."
  exit 1
fi
green "OK"
