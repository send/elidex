"""Scope the gated half of the local CI graph by the change set (`mise run ci`; plan of record:
docs/plans/2026-12-scoped-local-ci-pr-b-local-scope.md, sections 4.2-4.4).

Usage: ci_scope.py [--print] [--root PATH]

The `ci-gated` task of `mise.toml` runs this through `scripts/ci-scope.sh`, with no argument.
`--root` and `--print` are for the tests and for a hand check; `ci-gated`'s `run` string is pinned
(`mise_problems` in `scripts/python_suites_readers.py`) and passes neither. `--print` prints the
decision line and starts nothing.

What it does:

1. Reads the same filter file as the CI `changes` job (`.github/ci-paths.yml`) with the same reader
   and matcher (`scripts/ci_paths.py`), in two versions -- the working tree's and the one in
   `refs/remotes/origin/main` -- and ORs their outputs per key (PR-b plan §4.2).
2. Builds the local change set with `ci_change_set.change_set` (the one definition, shared with
   `mise run doc`: the union of the commits' diffs against the merge-base with `refs/remotes/origin/main`,
   the index, the working tree and the untracked files; its docstring gives the superset argument and
   the cases that stop it). Anything that stops the argument, or an unreadable `origin/main` version of
   the filter, runs everything (FULL, one line says why). A defect of the tree itself (the working
   tree's filter file missing, outside its grammar, or with keys other than `GATED`'s) is red, and so is
   an `ELIDEX_CI_SCOPE` other than `full`: a person can only widen the run (`mise run ci-full` sets
   `full`), never narrow it.
3. Runs the selected gated tasks as ONE child, `mise run <task> [::: <task>]`, through
   `ci_lock.run` (which forwards SIGINT / SIGTERM / SIGHUP to the child and waits). The child starts
   and ends inside the lock wrapper on green, on red and on SIGTERM to the wrapper; under SIGINT to
   the whole process group a leaf can outlive the lock, as in the baseline (PR-b plan R6). It prints one
   line for every task it skips. Just before the child starts, `ci_target_dir.problem` is asked about the
   directory the child runs in (this process's own): a cargo build directory outside the worktree, or no
   answer from cargo, is red and starts nothing.

After the decision line it prints one note line when `mise --version` is not the release named by
`min_version` in `mise.toml` (the release the nested `mise run` chain was measured on; the doc-scope plan,
`2026-12-doc-changed-ci-scope-change-set`, §4.6). The note changes neither the exit status nor the decision. A `mise --version` that does not answer
within `MISE_VERSION_TIMEOUT` seconds counts as unknown.

`os.environ` is read in `main` only; `decide` and the functions below take `env` as an argument, so a
`tools-test` member that inherits `ELIDEX_CI_SCOPE` from a shell or from `ci-full` is not affected
(PR-b plan §4.6).

Python 3.9 compatible, standard library only (the interpreter pin is checked by tools-test, not here).
"""

import os
import re
import subprocess
import sys

import ci_lock
import ci_target_dir
from ci_change_set import BASE_REF, EXIT_RED, Full, InvocationError, change_set, git
from ci_paths import FilterError, outputs, read_filters, read_filters_file

FILTER_FILE = ".github/ci-paths.yml"
# (filter output, the task it gates). The order is the order of the child's argv. The names are
# pinned against the live filter file's keys and `scripts/test_ci_scope_graph.py` (S8b).
GATED = (("config", "deny"), ("rust", "ci-rust"))
# Seconds `mise --version` may take before the note treats the version as unknown (a test lowers it).
MISE_VERSION_TIMEOUT = 5


class TreeError(Exception):
    """A defect of the tree or of the invocation: red, nothing is started."""


def say(msg):
    print("ci-scope: " + msg, file=sys.stderr, flush=True)


def _key_problem(filters):
    want = {k for k, _ in GATED}
    if set(filters) == want:
        return None
    return "filter keys %s differ from the gated outputs %s (missing %s, extra %s)" % (
        sorted(filters), sorted(want), sorted(want - set(filters)), sorted(set(filters) - want))


def tree_filters(root):
    """The working tree's filters; a defect is `TreeError` (row 3)."""
    try:
        filters = read_filters_file(os.path.join(str(root), FILTER_FILE))
    except FilterError as e:
        raise TreeError("%s" % e)
    problem = _key_problem(filters)
    if problem:
        raise TreeError("%s: %s" % (FILTER_FILE, problem))
    return filters


def main_filters(root, env):
    """The filters of `BASE_REF`'s version of the file; unreadable is `Full` (row 3a). The blob is
    decoded from bytes: `text=True` would turn CRLF into LF before the grammar saw it."""
    rc, out = git(root, ["cat-file", "blob", "%s:%s" % (BASE_REF, FILTER_FILE)], env, ok=(0, 128, 1))
    if rc != 0:
        raise Full("%s has no readable %s" % (BASE_REF, FILTER_FILE))
    try:
        filters = read_filters(out.decode("utf-8"))
    except (UnicodeDecodeError, FilterError) as e:
        raise Full("%s's %s is outside the grammar (%s)" % (BASE_REF, FILTER_FILE, e))
    problem = _key_problem(filters)
    if problem:
        raise Full("%s's %s: %s" % (BASE_REF, FILTER_FILE, problem))
    return filters


def decide(root, env):
    """The decision for `root` under `env` (a dict; `os.environ` is not read here).

    Returns {"full": bool, "outputs": {key: bool}, "reason": str, "n": int, "base": str}. Raises
    `TreeError` for the red rows."""
    # The working-tree filter is read before the change set: a defective filter file is red under
    # `ci-full` too.
    tree = tree_filters(root)
    try:
        paths, base = change_set(root, env)
        main = main_filters(root, env)
    except InvocationError as e:
        raise TreeError(str(e))
    except Full as e:
        return _full(str(e))
    by_version = [outputs(f, paths) for f in (tree, main)]
    out = {k: any(o[k] for o in by_version) for k, _ in GATED}
    return {"full": False, "outputs": out, "reason": "", "n": len(paths), "base": base}


def _full(reason):
    return {"full": True, "outputs": {k: True for k, _ in GATED}, "reason": reason, "n": 0, "base": ""}


def _b(value):
    return "true" if value else "false"


def decision_line(d):
    # The line names the outputs in the reverse of `GATED`'s order (rust, then config); `GATED` keeps the
    # child's argv order (`mise run deny ::: ci-rust`).
    pairs = " ".join("%s=%s" % (k, _b(d["outputs"][k])) for k, _ in reversed(GATED))
    if d["full"]:
        return "FULL (%s) -- %s" % (pairs, d["reason"])
    return "%s -- %d changed path(s) against merge-base %s (%s)" % (pairs, d["n"], d["base"][:12], BASE_REF)


def plan(d):
    """([skip lines], [selected tasks]) for a decision."""
    skips, tasks = [], []
    for key, task in GATED:
        if d["outputs"][key]:
            tasks.append(task)
        else:
            skips.append(
                "skipping %s: no changed path is under the '%s' filter of %s (mise run ci-full runs everything)" % (task, key, FILTER_FILE)
            )
    return skips, tasks


_MIN_VERSION = re.compile(r'^min_version[ \t]*=[ \t]*"([^"\n]+)"[ \t]*(?:#.*)?$', re.MULTILINE)


def measured_mise_version(root):
    """The top-level `min_version` of `mise.toml` (the release the graph was measured on), or None."""
    try:
        with open(os.path.join(str(root), "mise.toml"), encoding="utf-8") as f:
            text = f.read()
    except (OSError, UnicodeDecodeError):
        return None
    head = re.split(r"^\[", text, maxsplit=1, flags=re.MULTILINE)[0]
    m = _MIN_VERSION.search(head)
    return m.group(1) if m else None


def running_mise_version(env):
    """The first word of `mise --version`, or None when mise cannot be started, does not answer within
    `MISE_VERSION_TIMEOUT`, fails or prints nothing."""
    try:
        r = subprocess.run(["mise", "--version"], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                           timeout=MISE_VERSION_TIMEOUT, check=False)
    except (OSError, subprocess.TimeoutExpired):
        return None
    words = r.stdout.decode("utf-8", "replace").split()
    return words[0] if r.returncode == 0 and words else None


def mise_version_note(root, env):
    """One line when the running mise is not the measured release (or either cannot be read), else None."""
    measured, running = measured_mise_version(root), running_mise_version(env)
    if measured is not None and running == measured:
        return None
    return (
        "note: mise %s is not the release E1 was measured on (%s); J6 is unmeasured on it -- re-run E1 per PR-b plan §4.4 / R6"
        % (running or "unknown", measured or "unknown")
    )


def announce(d, note):
    """Print the decision line and the note, if any."""
    say(decision_line(d))
    if note:
        say(note)


def run_decision(d, env, runner=ci_lock.run, note=None, target_problem=ci_target_dir.problem):
    """Announce the decision, then start the selected tasks as one child; return the exit status.

    `target_problem(cwd, env)` is asked only when there is a task to start; its answer stops the run."""
    announce(d, note)
    skips, tasks = plan(d)
    for s in skips:
        say(s)
    if not tasks:
        return 0
    problem = target_problem(os.getcwd(), env)
    if problem:
        say("REFUSED: " + problem)
        return EXIT_RED
    argv = ["mise", "run", tasks[0]]
    for t in tasks[1:]:
        argv += [":::", t]
    say("running: " + " ".join(argv))
    return runner(argv, env)


USAGE = "usage: ci_scope.py [--print] [--root PATH]"


def main(args, environ, runner=ci_lock.run):
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    only_print = False
    rest = list(args)
    while rest:
        a = rest.pop(0)
        if a == "--print":
            only_print = True
        elif a == "--root" and rest:
            root = rest.pop(0)
        else:
            print(USAGE, file=sys.stderr)
            return EXIT_RED
    env = dict(environ)
    try:
        d = decide(root, env)
    except TreeError as e:
        say("ERROR: %s" % e)
        return EXIT_RED
    note = mise_version_note(root, env)
    if only_print:
        announce(d, note)
        return 0
    return run_decision(d, env, runner, note)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], os.environ))
