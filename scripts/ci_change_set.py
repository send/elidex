"""The local change set: which paths differ from what `origin/main` already has. One definition, used
by the scope decision of `mise run ci` (the module `ci_scope`; plan of record: the PR-b plan,
`2026-12-scoped-local-ci-pr-b-local-scope`, sections 4.2-4.4) and by the crate choice of `mise run doc`
(the doc-changed launcher; plan of record: the doc-scope plan, `2026-12-doc-changed-ci-scope-change-set`,
section 4.1).

CLI: `python3 ci_change_set.py [--root PATH]` prints the change set, NUL-separated, and exits 0. Exit 3:
the set cannot be trusted or is empty (`Full`); stdout is empty and stderr has one line,
`ci-change-set: FULL -- <reason>`. Exit 2: a bad setting or a usage error (the same value as
`ci_scope.EXIT_RED`).

`change_set(root, env)` builds the set: the union of (1) the per-commit diffs of `<base>..HEAD`, each
parent edge counted only when the parent is `<base>` or a descendant of it, (2) the index, (3) the working
tree against `<base>`, (4) untracked files that are not ignored. `<base>` is the merge-base of HEAD and
`refs/remotes/origin/main`. It is a superset of the PR's file list for the same HEAD whatever the age of
the local `origin/main`, provided (P1) the commits that reached main after the last fetch include no
merge commit and (P2) main is not rewritten. It returns `(paths, base)`. It raises `Full` for anything
that stops the argument (a shallow clone, no `<base>` or more than one, a git command failing, an
irregular name, an empty set) and when `ELIDEX_CI_SCOPE` is `full`; and `InvocationError` for any other
non-empty `ELIDEX_CI_SCOPE`: a person can only widen the run (`mise run ci-full` sets `full`), never
narrow it. `os.environ` is read in `main` only (PR-b plan §4.6).

This file names no tracked path in its text: the P3 (a) check of the test suite reads the text of every
script a gated task names, transitively, so a path named here would have to be classified.

Python 3.9 compatible, standard library only.
"""

import os
import re
import subprocess
import sys

from ci_paths import irregular

SCOPE_ENV = "ELIDEX_CI_SCOPE"
BASE_REF = "refs/remotes/origin/main"
EXIT_RED = 2
EXIT_FULL = 3
_OBJECT_NAME = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")


class InvocationError(Exception):
    """The invocation is wrong (`ELIDEX_CI_SCOPE` is neither empty nor `full`): red, nothing is started."""


class Full(Exception):
    """The change set cannot be trusted: run everything. `str(self)` is the reason."""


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


def change_set(root, env):
    """(paths, base) for `root` under `env` (a dict; `os.environ` is not read here); see the module
    docstring for `Full` and `InvocationError`."""
    setting = env.get(SCOPE_ENV, "")
    if setting == "full":
        raise Full("%s=full" % SCOPE_ENV)
    if setting:
        raise InvocationError("%s=%r: the only accepted value is 'full' (a person can widen the run, never narrow it)" % (SCOPE_ENV, setting))
    paths, base = changed_paths(root, env)
    if not paths:
        raise Full("the change set is empty")
    for p in sorted(paths):
        if irregular(p):
            raise Full("irregular path %r (the matcher is not known to agree with the CI filter on it)" % p)
    return paths, base


USAGE = "usage: ci_change_set.py [--root PATH]"


def main(args, environ):
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    rest = list(args)
    while rest:
        a = rest.pop(0)
        if a == "--root" and rest:
            root = rest.pop(0)
        else:
            print(USAGE, file=sys.stderr)
            return EXIT_RED
    try:
        paths, _ = change_set(root, dict(environ))
    except InvocationError as e:
        print("ci-change-set: ERROR: %s" % e, file=sys.stderr)
        return EXIT_RED
    except Full as e:
        print("ci-change-set: FULL -- %s" % e, file=sys.stderr)
        return EXIT_FULL
    sys.stdout.buffer.write(b"".join(os.fsencode(p) + b"\0" for p in sorted(paths)))
    sys.stdout.buffer.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], os.environ))
