#!/usr/bin/env bash
# elidex githook installer. Plan of record: docs/plans/2026-11-agent-neutral-git-guards-p1a.md
# §4.1 (steps 1-4, `installed(wt)`), §4.7, D12.
#
# Always run as origin/main's copy, read into a variable first:
#   b=$(git show refs/remotes/origin/main:.claude/tools/githooks/install.sh) && bash -c "$b" install.sh [--check]
# (`mise run install-githooks [-- --check]`), so nothing here is read relative to $0, and the shim
# bytes come from origin/main, never from a working tree.
#
# D = <common dir>/hooks, resolved with `pwd -P`. installed(wt) -- the one predicate -- is true iff
# `git -C <wt> rev-parse --path-format=absolute --git-path hooks`, resolved the same way, equals D
# and D/pre-push and D/pre-commit are executable files byte-identical (cmp) to origin/main's
# shim.sh. Anything that cannot be shown (an unresolvable path, an unreadable shim.sh) is false.
#
# Install: refuse unless the invoking worktree's hooks path is D; refuse if a pre-push or
# pre-commit in D is not a shim (its second line does not begin with the marker); write the shim
# as both, mode 755; then report like --check.
# --check: write nothing; list every worktree for which installed(wt) is false.
# Exit: 0 ok, 1 refused or a worktree listed, 2 usage.
set -u -o pipefail

hooks="pre-push pre-commit"
marker='# elidex-githook-shim'
shim_src=refs/remotes/origin/main:.claude/tools/githooks/shim.sh

case "$#:${1-}" in
  0:) mode=install ;;
  1:--check) mode=check ;;
  *) echo "usage: install.sh [--check]" >&2; exit 2 ;;
esac

resolve() { (cd "$1" 2>/dev/null && pwd -P); }
say() { echo "elidex install-githooks: $*" >&2; }

tmp=$(mktemp -d "${TMPDIR:-/tmp}/elidex-install-githooks.XXXXXX") || { say "cannot create a temp dir"; exit 1; }
trap 'rm -rf "$tmp"' EXIT

common=$(git rev-parse --path-format=absolute --git-common-dir) || { say "not inside a git repository"; exit 1; }
[ "$mode" = check ] || [ -d "$common/hooks" ] || mkdir "$common/hooks" || { say "cannot create $common/hooks"; exit 1; }
D=$(resolve "$common/hooks")

shim=$tmp/shim
if git cat-file blob "$shim_src" >"$shim" 2>/dev/null; then shim_ok=1; else shim_ok=0; fi

installed() {
  [ "$shim_ok" = 1 ] && [ -n "$D" ] || return 1
  hp=$(git -C "$1" rev-parse --path-format=absolute --git-path hooks 2>/dev/null) || return 1
  hp=$(resolve "$hp") || return 1
  [ "$hp" = "$D" ] || return 1
  for h in $hooks; do
    [ -f "$D/$h" ] && [ -x "$D/$h" ] && cmp -s "$D/$h" "$shim" || return 1
  done
}

report() {
  listed=0
  raw=$(git worktree list --porcelain -z | tr '\0' '\n') || { say "cannot list the worktrees"; return 1; }
  wts=$(sed -n 's/^worktree //p' <<<"$raw")
  gone=$(awk '/^worktree /{w=substr($0,10)} /^prunable/{print w}' <<<"$raw")
  [ -n "$wts" ] || { say "git worktree list named no worktree"; return 1; }
  while IFS= read -r wt; do
    if ! installed "$wt"; then
      why=; grep -qFx -- "$wt" <<<"$gone" && why=" (directory gone; run \`git worktree prune\`)"
      echo "not installed: $wt$why" >&2
      listed=1
    fi
  done <<<"$wts"
  if [ "$shim_ok" != 1 ]; then say "cannot read $shim_src, so no worktree can be shown installed"; fi
  if [ "$listed" = 1 ]; then return 1; fi
  say "installed in every worktree ($D)"
}

if [ "$mode" = install ]; then
  [ "$shim_ok" = 1 ] || { say "refusing: cannot read $shim_src (origin/main has no shim yet)"; exit 1; }
  inv=$(git rev-parse --path-format=absolute --git-path hooks) && inv=$(resolve "$inv") || inv=
  [ -n "$D" ] && [ "$inv" = "$D" ] || { say "refusing: this worktree's hooks path (${inv:-unresolvable}) is not $common/hooks; a global or worktree-level core.hooksPath would receive the shims"; exit 1; }
  for h in $hooks; do
    if [ -e "$D/$h" ] || [ -L "$D/$h" ]; then
      case "$(sed -n 2p "$D/$h" 2>/dev/null)" in
        "$marker"*) ;;
        *) say "refusing: $D/$h exists and is not an elidex shim; move it away first"; exit 1 ;;
      esac
    fi
  done
  for h in $hooks; do
    cp "$shim" "$D/.$h.elidex-tmp" && chmod 755 "$D/.$h.elidex-tmp" && mv -f "$D/.$h.elidex-tmp" "$D/$h" || { say "cannot write $D/$h"; exit 1; }
    say "wrote $D/$h"
  done
fi

report || exit 1
exit 0
