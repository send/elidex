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
   `refs/remotes/origin/main` -- and ORs their outputs per key (plan 4.2).
2. Builds the local change set: the union of (1) the per-commit diffs of `<base>..HEAD`, each parent
   edge counted only when the parent is `<base>` or a descendant of it, (2) the index, (3) the working
   tree against `<base>`, (4) untracked files that are not ignored. `<base>` is the merge-base of HEAD
   and `refs/remotes/origin/main`. It is a superset of the PR's file list for the same HEAD whatever the
   age of the local `origin/main`, provided (P1) the commits that reached main after the last fetch
   include no merge commit and (P2) main is not rewritten (plan 4.2). Anything that stops the argument
   (a shallow clone, no `<base>` or more than one, a git command failing, an irregular name, an empty
   set, an unreadable `origin/main` version of the filter) runs everything (FULL, one line says why).
   A defect of the tree itself (the working tree's filter file missing, outside its grammar, or with
   keys other than `GATED`'s) is red, and so is an `ELIDEX_CI_SCOPE` other than `full`: a person can
   only widen the run (`mise run ci-full` sets `full`), never narrow it.
3. Runs the selected gated tasks as ONE child, `mise run <task> [::: <task>]`, through
   `ci_lock.run` (which forwards SIGINT / SIGTERM / SIGHUP to the child and waits). The child starts
   and ends inside the lock wrapper on green, on red and on SIGTERM to the wrapper; under SIGINT to
   the whole process group a leaf can outlive the lock, as in the baseline (plan R6). It prints one
   line for every task it skips.

`os.environ` is read in `main` only; `decide` and the functions below take `env` as an argument, so a
`tools-test` member that inherits `ELIDEX_CI_SCOPE` from a shell or from `ci-full` is not affected
(plan 4.6).

Python 3.9 compatible, standard library only (the interpreter pin is checked by tools-test, not here).
"""

import os
import re
import subprocess
import sys

import ci_lock
from ci_paths import FilterError, irregular, outputs, read_filters, read_filters_file

SCOPE_ENV = "ELIDEX_CI_SCOPE"
FILTER_FILE = ".github/ci-paths.yml"
BASE_REF = "refs/remotes/origin/main"
# (filter output, the task it gates). The order is the order of the child's argv. The names are
# pinned against the live filter file's keys and `scripts/test_ci_scope_graph.py` (S8b).
GATED = (("config", "deny"), ("rust", "ci-rust"))
EXIT_RED = 2
_OBJECT_NAME = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")


class TreeError(Exception):
    """A defect of the tree or of the invocation: red, nothing is started."""


class Full(Exception):
    """The change set cannot be trusted: run everything. `str(self)` is the reason."""


def say(msg):
    print("ci-scope: " + msg, file=sys.stderr, flush=True)


def git(root, args, env, ok=(0,)):
    """`git -C root <args>`; returns (returncode, stdout bytes). A git that cannot start, or a status
    outside `ok`, is `Full` (row 4)."""
    argv = ["git", "-C", str(root)] + list(args)
    try:
        r = subprocess.run(argv, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    except OSError as e:
        raise Full("git cannot be started (%s: %s)" % (type(e).__name__, e))
    if r.returncode not in ok:
        detail = next((ln.strip() for ln in r.stderr.decode("utf-8", "replace").splitlines() if ln.strip()), "")
        raise Full("`git %s` exited %d%s" % (" ".join(args), r.returncode, ": " + detail[:200] if detail else ""))
    return r.returncode, r.stdout


def _lines(out):
    return out.decode("utf-8", "surrogateescape").splitlines()


def _nul_paths(out):
    return {os.fsdecode(p) for p in out.split(b"\0") if p}


def _object_lines(out, what):
    """The lines of `out`, each a list of object names; any other word is `Full` (row 4)."""
    rows = []
    for line in _lines(out):
        words = line.split()
        if not words or not all(_OBJECT_NAME.fullmatch(w) for w in words):
            raise Full("unexpected line in the output of %s: %r" % (what, line))
        rows.append(words)
    return rows


def merge_base(root, env):
    """The one merge-base of HEAD and `BASE_REF`, or `Full` (rows 4, 5, 6, 6a, 6b)."""
    _, out = git(root, ["rev-parse", "--is-shallow-repository"], env)
    shallow = out.decode("utf-8", "replace").strip()
    if shallow == "true":
        raise Full("shallow repository (the merge-base would not be trusted)")
    if shallow != "false":
        raise Full("`git rev-parse --is-shallow-repository` printed %r" % shallow)
    rc, _ = git(root, ["rev-parse", "--verify", "--quiet", BASE_REF], env, ok=(0, 1))
    if rc != 0:
        raise Full("%s does not exist" % BASE_REF)
    rc, out = git(root, ["merge-base", "--all", "HEAD", BASE_REF], env, ok=(0, 1))
    bases = [w for w in out.decode("utf-8", "replace").split() if w]
    if rc != 0 or not bases:
        raise Full("HEAD and %s share no ancestor" % BASE_REF)
    if len(bases) > 1:
        raise Full("%d merge bases of HEAD and %s (the superset argument needs one)" % (len(bases), BASE_REF))
    if not _OBJECT_NAME.fullmatch(bases[0]):
        raise Full("`git merge-base` printed %r" % bases[0])
    return bases[0]


def committed_paths(root, base, env):
    """The paths of the commits already made: for each commit `C` that `git rev-list --parents
    --ancestry-path <base>..HEAD` lists and each parent `P` of it that is `<base>` or on that list, the
    paths `git diff <P> <C>` lists. A commit of `<base>..HEAD` off the list has no parent there (a parent
    in it would make the commit a descendant of `<base>`), so the one list gives every counted edge. `Full`
    when a git command fails or the list has an unexpected line (row 4)."""
    commits = _object_lines(git(root, ["rev-list", "--parents", "--ancestry-path", base + "..HEAD"], env)[1], "git rev-list")
    within = {w[0] for w in commits}
    within.add(base)
    paths = set()
    for commit, *parents in commits:
        for parent in parents:
            if parent in within:
                paths |= _nul_paths(git(root, ["diff", "--name-only", "--no-renames", "--no-relative", "-z", parent, commit], env)[1])
    return paths


def changed_paths(root, env):
    """(the change set, the merge base). `Full` when it cannot be built; see the module docstring."""
    base = merge_base(root, env)
    paths = committed_paths(root, base, env)
    paths |= _nul_paths(git(root, ["diff", "--cached", "--name-only", "--no-renames", "--no-relative", "-z", base], env)[1])
    paths |= _nul_paths(git(root, ["diff", "--name-only", "--no-renames", "--no-relative", "-z", base], env)[1])
    paths |= _nul_paths(git(root, ["ls-files", "--others", "--exclude-standard", "-z"], env)[1])
    return paths, base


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
    setting = env.get(SCOPE_ENV, "")
    # The working-tree filter is read before the `full` short-circuit: a defective filter file is red under
    # `ci-full` too.
    tree = tree_filters(root)
    if setting == "full":
        return _full("%s=full" % SCOPE_ENV)
    if setting:
        raise TreeError("%s=%r: the only accepted value is 'full' (a person can widen the run, never narrow it)" % (SCOPE_ENV, setting))
    try:
        paths, base = changed_paths(root, env)
        if not paths:
            raise Full("the change set is empty")
        for p in sorted(paths):
            if irregular(p):
                raise Full("irregular path %r (the matcher is not known to agree with the CI filter on it)" % p)
        main = main_filters(root, env)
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


def run_decision(d, env, runner=ci_lock.run):
    """Print the decision, then start the selected tasks as one child; return the exit status."""
    say(decision_line(d))
    skips, tasks = plan(d)
    for s in skips:
        say(s)
    if not tasks:
        return 0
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
    if only_print:
        say(decision_line(d))
        return 0
    return run_decision(d, env, runner)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], os.environ))
