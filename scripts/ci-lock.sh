#!/usr/bin/env bash
#
# Launcher for `scripts/ci_lock.py`: run one command under the machine-wide local CI lock.
# `mise run ci` runs `mise run ci-run` through this file (`[tasks.ci]` in `mise.toml`); by hand,
# `bash scripts/ci-lock.sh <command...>` runs any command under the same lock. The behaviour
# lives in `scripts/ci_lock.py`'s docstring.
#
# A launcher rather than the interpreter named in `mise.toml`: that file may spell the
# interpreter's name only inside tracked paths (`scripts/tracked_tool_config.py`, clause 4),
# and, as for `[tasks.doc]`, an explicit `bash` gives a contributor without bash a clear
# "bash: command not found".
#
# The repository root is resolved as in `scripts/trip-wires.sh` (symlinks walked by hand, since
# stock macOS has no `readlink -f`), but the cwd is left alone: the command runs where the
# caller ran this.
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

exec python3 "$root/scripts/ci_lock.py" "$@"
