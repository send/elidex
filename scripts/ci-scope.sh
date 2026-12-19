#!/usr/bin/env bash
#
# Launcher for `scripts/ci_scope.py`: decide which gated half of the local CI graph to run, and run
# it. `mise run ci-gated` (a member of `[tasks.ci-run]` in `mise.toml`, which `mise run ci` runs under
# the lock) runs this file; by hand, `bash scripts/ci-scope.sh --print` prints the decision and starts
# nothing. The behaviour lives in `scripts/ci_scope.py`'s docstring.
# Before that, `scripts/ci_target_dir.py` refuses a cargo build directory outside the worktree.
#
# A launcher rather than the interpreter named in `mise.toml`, for the same reason as
# `scripts/ci-lock.sh`: that file may spell the interpreter's name only inside tracked paths
# (`scripts/tracked_tool_config.py`, clause 4), and an explicit `bash` gives a contributor without
# bash a clear "bash: command not found".
#
# The repository root is resolved as in `scripts/ci-lock.sh` (symlinks walked by hand, since stock
# macOS has no `readlink -f`). `exec` replaces this shell with Python, so no bash stays between
# mise and the signal forwarding in `scripts/ci_lock.py`'s `run`.
set -euo pipefail

# An exported CDPATH makes `cd` print the directory and can pick a different one.
unset CDPATH

src="$0"
case "$src" in
  /*) ;;
  *) src="$(cd -P "$(dirname "$src")" && pwd)/$(basename "$src")" ;;
esac
while [ -L "$src" ]; do
  link_dir="$(cd -P "$(dirname "$src")" && pwd)"
  src="$(readlink "$src")"
  case "$src" in
    /*) ;;
    *) src="$link_dir/$src" ;;
  esac
done
root="$(cd -P "$(dirname "$src")/.." && pwd)"

# Only for the form `mise run ci` uses (no argument): the tests pass `--root` and must not need cargo.
if [ "$#" -eq 0 ]; then
  python3 "$root/scripts/ci_target_dir.py" "$root"
fi

exec python3 "$root/scripts/ci_scope.py" "$@"
