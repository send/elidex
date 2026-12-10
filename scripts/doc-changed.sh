#!/usr/bin/env bash
#
# `mise run doc` fast-path: rustdoc only the workspace crates the local
# change set touches, and the full workspace `cargo doc` whenever that
# set is not a safe basis for narrowing. The change set is the one the
# local `mise run ci` scopes by (`scripts/ci_change_set.py`): commits
# made since the merge-base with origin/main, the index, the working
# tree and untracked files -- so a clean tree with only committed
# changes still narrows. Section 4.2 of the plan for this script
# (docs/plans/2026-12-doc-changed-ci-scope-change-set.md) has the table
# of what falls back to the whole workspace. See `mise.toml [tasks.doc]`
# for the cost / trade-off rationale and `mise run doc-full` for the
# always-comprehensive variant (CI documents per feature-profile row
# instead: the `feature-profiles` job, `mise run check-profiles`
# locally).
#
# Whole workspace when: the change set is untrusted or empty
# (`ci_change_set.py` exits 3), `ELIDEX_CI_SCOPE=full` (`mise run
# ci-full`), no changed path is under a workspace member, or a changed
# path is an input of every crate's rustdoc (root manifest, lockfile,
# toolchain pin, cargo config, `mise.toml` -- it sets RUSTDOCFLAGS).
# A bad `ELIDEX_CI_SCOPE` value (exit 2) fails this script before cargo
# starts.
#
# Invoked explicitly via bash so Windows contributors get a clear
# "bash: command not found" message instead of a confusing
# partial-execute failure. `set -e` catches command failures; the
# change set goes through a file, not a pipe, so its exit status is not
# lost.

set -e

# An exported CDPATH makes `cd` print the directory and can pick a different one.
unset CDPATH
src="$0"
case "$src" in
  /*) ;;
  *) src="$(cd -P "$(dirname "$src")" && pwd)/$(basename "$src")" ;;
esac
root="$(cd -P "$(dirname "$src")/.." && pwd)"

tmp="$(mktemp)"
trap 'rm -f "$tmp" "$tmp.err"' EXIT

status=0
python3 "$root/scripts/ci_change_set.py" --root "$root" >"$tmp" 2>"$tmp.err" || status=$?
CHANGED="$(tr '\0' '\n' <"$tmp")"
ERR="$(cat "$tmp.err")"
# `exec` below skips the EXIT trap, so the files go now.
rm -f "$tmp" "$tmp.err"

case "$status" in
  0) ;;
  3)
    reason="$(printf '%s\n' "$ERR" | sed -n 's/^ci-change-set: FULL -- //p' | head -n 1)"
    echo "[doc] FULL ($reason) -- running full workspace doc"
    exec cargo doc --workspace --no-deps --all-features
    ;;
  *)
    printf '%s\n' "$ERR" >&2
    echo "[doc] ci_change_set.py exited $status -- no doc run" >&2
    exit "$status"
    ;;
esac

# Inputs of every crate's rustdoc: a change to one is a change to all of them.
if printf '%s\n' "$CHANGED" | grep -qxE 'Cargo\.toml|Cargo\.lock|rust-toolchain(\.toml)?|\.cargo/config(\.toml)?|mise\.toml'; then
  echo "[doc] a workspace-wide rustdoc input changed -- running full workspace doc"
  exec cargo doc --workspace --no-deps --all-features
fi

CHANGED_CRATES=$(printf '%s\n' "$CHANGED" | grep -oE '^crates/[^/]+/[^/]+' | sort -u || true)

PKGS=""
for crate_dir in $CHANGED_CRATES; do
  if [ -f "$root/$crate_dir/Cargo.toml" ]; then
    name=$(awk -F'"' '/^name = / {print $2; exit}' "$root/$crate_dir/Cargo.toml")
    PKGS="$PKGS -p $name"
  fi
done

if [ -z "$PKGS" ]; then
  echo "[doc] no workspace members in changed paths -- running full workspace doc"
  exec cargo doc --workspace --no-deps --all-features
fi

echo "[doc] documenting changed crates:$PKGS"
exec cargo doc --no-deps --all-features $PKGS
