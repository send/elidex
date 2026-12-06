#!/bin/sh
# elidex-githook-shim (installed by `mise run install-githooks`; source .claude/tools/githooks/shim.sh)
# The push's shell options off before any capture; closes no fd. Then no imported function runs in place of
# a command below; the tests are `case`, a reserved word no function can replace (PR-2a plan §4.2, the shim's start).
set +x +e +u +f +C
unset -f basename git sed printf echo
unset GIT_LITERAL_PATHSPECS GIT_GLOB_PATHSPECS GIT_NOGLOB_PATHSPECS GIT_ICASE_PATHSPECS
GIT_NO_REPLACE_OBJECTS=1; export GIT_NO_REPLACE_OBJECTS
GIT_GRAFT_FILE=/dev/null/grafts; export GIT_GRAFT_FILE
n=$(basename "$0"); ref=refs/remotes/origin/main; p=.claude/tools/githooks/$n
r=$(git for-each-ref --format='%(refname) %(objectname)' "$ref") || { echo "elidex githooks: cannot read $ref" >&2; exit 1; }
c=$(printf '%s\n' "$r" | sed -n "s|^$ref ||p")
e=
case $c in
  '') git show-ref --exists "$ref" >/dev/null 2>&1
      case $? in 2) ;; *) echo "elidex githooks: cannot read $ref" >&2; exit 1 ;; esac ;;
  *) e=$(git ls-tree "$c" -- "$p") || { echo "elidex githooks: cannot read $c:$p" >&2; exit 1; } ;;
esac
case $e in
  '') echo "elidex githooks: $p is not on origin/main yet; $n is unguarded here" >&2
      exit 0 ;;
esac
body=$(git cat-file blob "$c:$p") || { echo "elidex githooks: cannot read $c:$p" >&2; exit 1; }
ELIDEX_GITHOOKS_COMMIT=$c; export ELIDEX_GITHOOKS_COMMIT
exec bash -c "$body" "$n" "$@"
