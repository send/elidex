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
# partial-execute failure. `set -e` catches command failures.

set -e

# An exported CDPATH makes `cd` print the directory and can pick a different one.
unset CDPATH
root="$(cd -P "$(dirname "$0")/.." && pwd)"

full() {
  echo "[doc] ${1:+$1 -- }running full workspace doc"
  exec cargo doc --workspace --no-deps --all-features
}

# The subshell re-exits with the CLI's own status (`tr` would hide it);
# its stderr line (`ci-change-set: FULL -- <reason>`) reaches the terminal
# as is. Status 0 output has no newline (`ci_paths.irregular` sends line
# terminators to Full), so NUL -> LF loses nothing.
status=0
CHANGED="$(python3 "$root/scripts/ci_change_set.py" | tr '\0' '\n'; exit "${PIPESTATUS[0]}")" || status=$?

case "$status" in
  0) ;;
  3) full ;;
  *)
    echo "[doc] ci_change_set.py exited $status -- no doc run" >&2
    exit "$status"
    ;;
esac

# Inputs of every crate's rustdoc: a change to one is a change to all of them.
if printf '%s\n' "$CHANGED" | grep -qxE 'Cargo\.toml|Cargo\.lock|rust-toolchain(\.toml)?|\.cargo/config(\.toml)?|mise\.toml'; then
  full "a workspace-wide rustdoc input changed"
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
  full "no workspace members in changed paths"
fi

echo "[doc] documenting changed crates:$PKGS"
exec cargo doc --no-deps --all-features $PKGS
