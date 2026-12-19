"""Refuse a local CI run whose cargo build directories lie outside the worktree
(`#11-local-ci-shared-target-stale-build`, PM 1957).

Two worktrees that share a build directory share its artifacts. Cargo reuses an artifact when this
worktree's sources are older than it, whichever worktree built it, so tests can run another worktree's
code and pass.

Usage: ci_target_dir.py [ROOT]. `scripts/ci-scope.sh` runs it before the scope decision when it has no
argument, which is how `mise run ci` starts it. No GitHub job does: each runner has one checkout.

It asks cargo (`cargo metadata --no-deps`) instead of reading settings, so a config file, an environment
variable and a future spelling are all covered. It reads both directories cargo reports: the target
directory and, where cargo has one, the build directory for intermediate artifacts. Symlinks are
resolved, so a `target` link that leaves the worktree is refused too.

Exit: 0 both lie inside ROOT, or there is no cargo to ask (then nothing can be built either);
1 refused, or cargo gave no usable answer. A `cargo` command run by hand, outside `mise run ci`, is not checked.

Python 3.9 compatible, standard library only.
"""

import json
import os
import subprocess
import sys

KEYS = (("target_directory", True), ("build_directory", False))  # (key of `cargo metadata`, required)
ARGV = ["cargo", "metadata", "--no-deps", "--format-version", "1"]


def inside(path, root):
    path, root = os.path.realpath(path), os.path.realpath(root)
    return os.path.commonpath([path, root]) == root


def problem(root, env):
    """Why the run is refused, or None."""
    try:
        r = subprocess.run(ARGV, cwd=root, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    except FileNotFoundError:
        return None
    except OSError as e:
        return "cargo cannot be started (%s)" % e
    if r.returncode != 0:
        return "`%s` exited %d: %s" % (" ".join(ARGV), r.returncode, r.stderr.decode("utf-8", "replace").strip())
    try:
        meta = json.loads(r.stdout)
        dirs = [(k, meta[k] if required else meta.get(k)) for k, required in KEYS]
        outside = [(k, d) for k, d in dirs if d is not None and not inside(d, root)]
    except (ValueError, KeyError, TypeError) as e:
        return "`%s` printed no usable answer (%s: %s)" % (" ".join(ARGV), type(e).__name__, e)
    if not outside:
        return None
    return (
        "cargo's %s outside this worktree (%s). A directory shared between worktrees can make tests run another "
        "worktree's code. Remove the setting (CARGO_TARGET_DIR, CARGO_BUILD_TARGET_DIR, CARGO_BUILD_BUILD_DIR, or "
        "`target-dir` / `build-dir` in a .cargo/config.toml here, in a parent directory or in ~/.cargo) or the symlink, "
        "and run again."
        % (" and ".join("%s is %s," % (k, d) for k, d in outside), os.path.realpath(root))
    )


def main(args, environ):
    root = args[0] if args else os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    why = problem(root, dict(environ))
    if why is None:
        return 0
    print("ci-target-dir: REFUSED: " + why, file=sys.stderr, flush=True)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], os.environ))
