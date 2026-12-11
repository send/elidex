#!/bin/sh
# elidex-githook-shim (installed by `mise run install-githooks`; source .claude/tools/githooks/shim.sh)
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
