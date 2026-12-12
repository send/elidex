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
# toolchain pin, the legacy `.cargo/config`, and every mise config file mise
# reads in a project -- `mise.toml` sets RUSTDOCFLAGS; the mise list below is
# the default-env set measured on mise 2026.12.5, without `mise.<env>.toml`
# (read only when `MISE_ENV` is set); re-measure it whenever `min_version`
# is raised -- the same trigger as R6, so the per-run version note in
# `ci_scope.py` is the reminder). A bad `ELIDEX_CI_SCOPE` value (exit 2) fails this script
# before cargo starts. Needs `python3` (the change set is `ci_change_set.py`);
# without it the script stops, it does not fall back to a full doc.
#
# `--document-private-items` on both cargo calls: the CI `feature-profiles`
# job documents private items (`crates/tools/elidex-feature-profiles`), so
# a private item's broken doc link must be red here too, not first in CI.
#
# Out of reach: `.cargo/config.toml` is in the tracked `.gitignore`, so the
# change set (git's: commits, index, working tree, untracked-but-not-ignored
# files) never lists it, and an edit to it cannot widen the doc, like any
# other ignored file. The legacy extension-less `.cargo/config` is not
# ignored (cargo still reads it), so it is on the go-full list below.
#
# Invoked explicitly via bash so Windows contributors get a clear
# "bash: command not found" message instead of a confusing
# partial-execute failure. `set -e` catches command failures.

set -e

# An exported CDPATH makes `cd` print the directory and can pick a different one.
unset CDPATH
root="$(cd -P "$(dirname "$0")/.." && pwd)"

if ! command -v python3 >/dev/null 2>&1; then
  echo "[doc] python3 not found -- the change set (scripts/ci_change_set.py) needs it; install python3 or run 'mise run doc-full'" >&2
  exit 1
fi

full() {
  echo "[doc] ${1:+$1 -- }running full workspace doc"
  exec cargo doc --workspace --no-deps --document-private-items --all-features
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
# The mise part is the default-env set of project config files `mise config ls`
# listed under mise 2026.12.5 (a scratch dir, isolated state; `mise.<env>.toml`
# is read only when `MISE_ENV` is set, so it is not in the set; re-measure on a
# `min_version` bump, see the header): mise(.local).toml and the
# dot-prefixed forms, .config/mise(.local).toml, .config/mise/{config,mise}(.local).toml,
# {mise,.mise}/config(.local).toml, conf.d/*.toml of the three dirs, and .tool-versions.
MISE_CONFIGS='\.?mise(\.local)?\.toml|\.tool-versions|\.config/mise(\.local)?\.toml|\.config/mise/(config|mise)(\.local)?\.toml|\.?mise/config(\.local)?\.toml|(\.config/mise|\.?mise)/conf\.d/[^/]+\.toml'
if printf '%s\n' "$CHANGED" | grep -qxE "Cargo\.toml|Cargo\.lock|rust-toolchain(\.toml)?|\.cargo/config|$MISE_CONFIGS"; then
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
exec cargo doc --no-deps --document-private-items --all-features $PKGS
