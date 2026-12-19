"""Why a local CI run must not start because of where cargo would build
(`#11-local-ci-shared-target-stale-build`, PM 1957 / 1966).

Two worktrees that share a build directory share its artifacts. Cargo reuses an artifact when this
worktree's sources are older than it, whichever worktree built it, so tests can run another worktree's
code and pass.

`scripts/ci_scope.py` calls `problem` once it has tasks to start, just before it starts them, with the
directory and the environment they run in. A run with nothing to start never asks cargo, so it needs no
toolchain. No GitHub job calls it: each runner has one checkout. Outside it: a `cargo` command or
`mise run ci-rust` started by hand.

It asks cargo (`cargo metadata --no-deps`) instead of reading settings, so a config file, an environment
variable and a future spelling are all covered. It reads both directories cargo reports: the target
directory and, where cargo has one, the build directory for intermediate artifacts. Symlinks are resolved,
so a `target` link that leaves the worktree is refused too. The worktree is the workspace root cargo
reports (the repository has one workspace, at its root).

Python 3.9 compatible, standard library only.
"""

import json
import os
import subprocess

KEYS = (("target_directory", True), ("build_directory", False))  # (key of `cargo metadata`, required)
ARGV = ["cargo", "metadata", "--no-deps", "--format-version", "1"]


def inside(path, root):
    path, root = os.path.realpath(path), os.path.realpath(root)
    return os.path.commonpath([path, root]) == root


def problem(cwd, env):
    """Why cargo tasks must not start in `cwd` under `env`, or None. No usable answer is a problem too."""
    argv = " ".join(ARGV)
    try:
        r = subprocess.run(ARGV, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    except OSError as e:
        return "`%s` cannot be started (%s)" % (argv, e)
    if r.returncode != 0:
        return "`%s` exited %d: %s" % (argv, r.returncode, r.stderr.decode("utf-8", "replace").strip())
    try:
        meta = json.loads(r.stdout)
        root = meta["workspace_root"]
        dirs = [(k, meta[k] if required else meta.get(k)) for k, required in KEYS]
        outside = [(k, d) for k, d in dirs if d is not None and not inside(d, root)]
    except (ValueError, KeyError, TypeError) as e:
        return "`%s` printed no usable answer (%s: %s)" % (argv, type(e).__name__, e)
    if not outside:
        return None
    return (
        "cargo's %s outside this worktree (%s). A directory shared between worktrees can make tests run another "
        "worktree's code. Remove the setting (CARGO_TARGET_DIR, CARGO_BUILD_TARGET_DIR, CARGO_BUILD_BUILD_DIR, or "
        "`target-dir` / `build-dir` in a .cargo/config.toml here, in a parent directory or in ~/.cargo) or the symlink, "
        "and run again." % (" and ".join("%s is %s," % (k, d) for k, d in outside), root)
    )
