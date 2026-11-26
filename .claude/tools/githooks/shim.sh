#!/bin/sh
# elidex-githook-shim (installed by `mise run install-githooks`; source .claude/tools/githooks/shim.sh)
n=$(basename "$0"); ref=refs/remotes/origin/main; p=.claude/tools/githooks/$n
r=$(git for-each-ref --format='%(refname) %(objectname)' "$ref") || { echo "elidex githooks: cannot read $ref" >&2; exit 1; }
c=$(printf '%s\n' "$r" | sed -n "s|^$ref ||p")
e=; [ -z "$c" ] || e=$(git ls-tree "$c" -- "$p") || { echo "elidex githooks: cannot read $c:$p" >&2; exit 1; }
if [ -z "$e" ]; then
  echo "elidex githooks: $p is not on origin/main yet; $n is unguarded here" >&2
  exit 0
fi
body=$(git cat-file blob "$c:$p") || { echo "elidex githooks: cannot read $c:$p" >&2; exit 1; }
exec bash -c "$body" "$n" "$@"
