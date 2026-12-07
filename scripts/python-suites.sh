#!/usr/bin/env bash
#
# `mise run tools-test` and the `tools` job in `.github/workflows/ci.yml`: run
# every tracked Python suite, offline, and fail loudly on any suite that could go
# silently uncollected. Both callers invoke it as `bash scripts/python-suites.sh`,
# so the set, the checks and the offline regime belong to this one file and
# neither caller can skip a part of them. Plan of record:
# docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md (slice A-iii).
#
# The Python half (driver, per-member loader, complement checks) and the offline
# guard are the two heredocs below, so the procedure has one home. They need the
# pinned interpreter's standard library and nothing else.
#
# ----------------------------------------------------------------------------
# THE PROCEDURE (one way for a suite to enter)
#
# 1. The pin. `python3` (first on PATH) must be exactly the interpreter named by the
#    root `.tool-versions` (read by `scripts/python_pin.py`, the one reader; release
#    level `final`), checked before anything else; any other version is refused,
#    by name, with the facts `python_pin.py` observed. `python3 -VV` is echoed. The
#    pin is *measured* by the CI `tools` job's one leg, which reads the same file;
#    a set `MISE_PYTHON_*` (except `MISE_PYTHON_VERSION`) / `MISE_GITHUB_ATTESTATIONS` variable is warned about.
# 2. The set is `git ls-files ':(glob)**/test_*.py'` (MEMBER_PATHSPEC) -- tracked files, repo-wide
#    (the `:(glob)` magic is what makes a top-level `test_x.py` count). An empty
#    set fails.
# 3. The complement, by property, over every tracked `.py`
#    (`git ls-files ':(glob)**/*.py'`; the set must be a subset of it) that is
#    NOT a set member (members are run by steps 4-5):
#    (a) a non-member defining a class whose base resolves, within that file, to
#        a `TestCase` / `IsolatedAsyncioTestCase` of any `unittest.*` module
#        fails, naming it -- whether or not any member names it (rename it
#        `test_*.py`). Resolution covers `import unittest [as u]`, any
#        `import unittest.<x>` (which binds `unittest`), `from unittest[.<x>]
#        import TestCase [as T]` / `*` / a submodule, simple and annotated
#        aliases (`T = unittest.TestCase`) and in-file subclass chains; a base
#        reached only through another file is outside (a), by design. A
#        dynamic import of a unittest module (`__import__("unittest...")`,
#        `importlib.import_module("unittest...")`) is a form the resolver
#        cannot follow: it fails, naming the file.
#    (b) a non-member entry-point self-test -- a top-level
#        `if __name__ == "__main__":` (either operand order, a single `==`) AND
#        a string constant `"--self-test"` anywhere in the file, both read from
#        the AST, never by a text grep -- must be NAMED BY PATH in some set
#        member, else the run fails naming it. Named by path = one string
#        constant equal to the entry point's path relative to the repository
#        root, or relative to the member's own directory (posixpath.relpath,
#        exact string equality). A bare filename elsewhere, or a path assembled
#        from several constants, is not a name. (b) checks the naming clause
#        only.
#    A tracked `.py` -- member or not -- that does not parse under the running
#    interpreter fails, naming it.
# 4. The roots are the set's unique dirnames, derived on every run. Each MEMBER
#    runs in its own interpreter (the loader), NON-recursively, one at a time in (root,
#    member) order: the loader imports exactly that one member, loaded from its PATH
#    under a module name that is not its stem (sys.path[0] = the member's root, cwd =
#    the repository root); a member that does not come from its own path fails,
#    naming both. The loader never walks a directory. A member's output is followed
#    by its verdict line and its time line. A loader that ends without a result fails
#    that member alone, by name; the other members still run. Every loader runs under
#    the offline regime below.
# 5. Every member contributes at least one test that executed and passed, else
#    the run fails naming the file. A test counts only if it executed and
#    passed: a failure, an error, a skip, an expected failure or an unexpected
#    success makes the run red, naming the test; so does a `test_*` method whose
#    body we cannot show runs: a generator / async generator function on any
#    class, or a coroutine function on a class that is not
#    IsolatedAsyncioTestCase (calling it runs no body). The only exemption is a
#    coroutine function on an IsolatedAsyncioTestCase.
#
# ----------------------------------------------------------------------------
# THE OFFLINE REGIME
#
# Environment half -- the REGIME KEYS, set for every member's interpreter:
#   PYTHONPATH            the guard's directory, first (inherited entries kept after it)
#   http_proxy/https_proxy  http://127.0.0.1:<a local port the driver holds bound, not listening, for the run>
#   NO_PROXY/no_proxy     absent
#   XDG_CACHE_HOME        a fresh empty directory per member
#   GIT_*                 every variable dropped (the driver's own git calls too)
# Each loader starts from the regime and runs one member, so nothing a member does in
# its own process -- to these keys, the socket guard or anything else -- reaches
# another member. The proxy port is held by one socket bound to 127.0.0.1 with
# neither SO_REUSEADDR nor SO_REUSEPORT, never listening, until the run ends: the
# claim is that no connection to it succeeds during the run (how it fails -- refused
# or timed out -- is the platform's), not that no other socket can bind the port.
#
# Behaviour half -- the socket guard, a `sitecustomize.py` in the guard
# directory, so it is installed at interpreter startup in the loader and in every
# Python child that inherits the regime. In a guarded process these fail with an
# OSError whose message starts "python-suites offline regime:":
#   socket.socket.connect, socket.socket.connect_ex (every family except AF_UNIX:
#   AF_INET, AF_INET6 and any family not known here are denied; AF_UNIX is local
#   IPC, e.g. multiprocessing's forkserver and Manager, and goes through),
#   socket.getaddrinfo, socket.gethostbyname, socket.gethostbyname_ex,
#   socket.gethostbyaddr, socket.getnameinfo.
# The guard installs exactly once per process (a marker on the socket module;
# a nested driver's guard sees it and skips), then chain-loads the next
# `sitecustomize` on sys.path after its own directory, so one that would run
# without the guard still runs. If the guard itself fails to install, the
# process exits 97 (fail closed) -- CPython's `site` would otherwise print the
# error and carry on unguarded. The loader also refuses to run (exit 98) unless
# the marker says the guard is installed exactly once, the table the guard
# published (the functions it installed) is present and non-empty, and every
# entry of it is still in place when the member is about to be imported.
#
# THE STATED LIMIT -- the unguarded-child class: a child whose environment
# differs from the regime (of the nearest enclosing driver run) on any regime key
# -- the guard's PYTHONPATH entry missing or not first, a proxy key changed,
# NO_PROXY/no_proxy present, XDG_CACHE_HOME changed -- however it came to differ,
# or that runs Python with -I / -E / -S, or is not Python. Also outside the claim,
# in a guarded process: socket-layer paths not listed above (`_socket` used
# directly, a raw `sendto`). A green run is the offline measurement for the
# loader and every child outside the class, over the functions listed above.
#
# ----------------------------------------------------------------------------
# THE WRAPPER CONTRACT -- how a command-shaped self-test enters the set
#
# A self-test that is a command rather than a unittest module enters as a thin
# tracked `test_*.py` beside it (the wrapper). The contract:
#   - the command's self-test is reached by the flag `--self-test` from a
#     top-level `if __name__ == "__main__":` guard. `--self-test` is the one
#     normative spelling; `--selftest`, or a guard-less `__main__.py`, does not
#     conform (3(b) does not chase it);
#   - the command's own file is not named `test_*.py` (a member is excluded
#     from 3(b), so its self-test would never be required to run) and defines
#     no unittest.TestCase (3(a) would keep it red);
#   - the wrapper names the command's file by path (step 3(b));
#   - it runs the command through `sys.executable`, without -I / -E / -S, in an
#     environment equal to the regime on every regime key: it may add or change
#     only non-regime keys, and PYTHONPATH only by appending after the guard's
#     entry -- whether through an `env=` it builds or by mutating its own
#     os.environ / os.putenv before spawning;
#   - it asserts exit 0 AND nonzero control and mutant counts as the self-test
#     reports them (a self-test that ran no control is not a pass);
#   - it stays offline.
# Step 3(b) checks the naming clause; the other clauses are the wrapper's own
# test body, reviewed in the wrapper's PR.
#
# The pins for every clause above live in scripts/test_python_suites_{driver,regime,member,ci}.py
# (set members, so they run here too, with the helper modules python_suites_fixtures.py /
# python_suites_readers.py, which are not members; none ever runs this driver on the live tree --
# only on scratch repositories). `scripts/test_python_pin.py` (Step 1's reader and refusal)
# and `scripts/test_tracked_tool_config.py` (T5) are set members outside the pin layer --
# neither imports a pin file, and no pin file imports them.

set -euo pipefail

# Resolve the script's real location (a symlink on PATH must not move the root),
# then the repository root, the same way scripts/trip-wires.sh does.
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
# A relative TMPDIR is relative to the caller's cwd: resolve it before the cd below.
case ${TMPDIR:-} in "" | /*) ;; *) TMPDIR="$PWD/$TMPDIR" ;; esac
cd "$root"

# Step 1: the pin, before anything else. Run with -I -S: the admission is the
# interpreter's own property, so no inherited PYTHONPATH or sitecustomize (an
# enclosing driver's guard included) takes part. The cwd is `$root`, where the
# shim (if any) resolved this `python3`; `python_pin.py` prints what it observed.
if ! command -v python3 >/dev/null 2>&1; then
  echo "python-suites: FAIL pin: no python3 on PATH" >&2
  exit 1
fi
# python_pin.py ends stderr with `python-pin: exit N` on every non-zero exit and with
# `python-pin: admitted X.Y.Z` on exit 0; any other last
# line means python3 did not get that far (e.g. a mise shim refusing an untrusted config, or a
# kill). Its stderr is shown live and teed to a temp file; the trap is installed first so an
# interrupt does not leave the file behind. (bash 3.2: no `wait` on a process substitution.)
pin_err=""
tmp=""
trap 'rm -rf ${tmp:+"$tmp"} ${pin_err:+"$pin_err"}' EXIT
if ! pin_err="$(mktemp "${TMPDIR:-/tmp}/python-suites-pin.XXXXXX")"; then
  pin_err=""
  echo "python-suites: FAIL pin: cannot create a temp file under ${TMPDIR:-/tmp}" >&2
  exit 1
fi
pin_rc=0
{ python3 -I -S "$root/scripts/python_pin.py" 2>&1 1>&3 3>&- | tee "$pin_err" >&2 || pin_rc="${PIPESTATUS[0]}"; } 3>&1
pin_last="$(tail -n 1 "$pin_err")"
if [ "$pin_rc" -ne 0 ]; then
  if [ "$pin_last" = "python-pin: exit $pin_rc" ]; then
    echo "python-suites: FAIL pin: scripts/python_pin.py refused or failed (exit $pin_rc; its output is above)" >&2
  else
    echo "python-suites: FAIL pin: python3 did not end with scripts/python_pin.py's exit line (exit $pin_rc)" >&2
  fi
  exit 1
fi
# Exit 0 is the pin's own only when its last line says so: `python-pin: admitted X.Y.Z`.
case "$pin_last" in
  "python-pin: admitted "*) ;;
  *)
    echo "python-suites: FAIL pin: python3 did not end with scripts/python_pin.py's exit line (exit 0)" >&2
    exit 1
    ;;
esac
echo "python-suites: python3 -VV: $(python3 -VV 2>&1 | tr '\n' ' ')"

tmp="$(mktemp -d "${TMPDIR:-/tmp}/python-suites.XXXXXX")"
mkdir "$tmp/driver" "$tmp/guard"

cat > "$tmp/driver/python_suites.py" <<'PY_DRIVER'
"""Python half of scripts/python-suites.sh -- see that file's header."""

import ast
import importlib.util
import inspect
import json
import os
import posixpath
import subprocess
import sys
import time
import traceback
import unittest
import warnings

PREFIX = "python-suites:"
# The set definition, in one place (the pins read it from here): the git
# pathspec the driver lists, and the regex for the same names on a path string.
MEMBER_PATHSPEC = ":(glob)**/test_*.py"
MEMBER_RE = r"(^|/)test_[^/]*\.py$"
ALL_PY_PATHSPEC = ":(glob)**/*.py"
SELF_TEST_FLAG = "--self-test"
TESTCASE_BASES = ("TestCase", "IsolatedAsyncioTestCase")
GUARD_MARK = "_python_suites_guard_installs"
GUARD_TABLE = "_python_suites_guard_table"  # [(owner, name, installed function)], published by the guard
# The keys the regime sets or clears: regime_env writes each by hand (their values differ),
# and the pins (G6 / G11 and the SM8 kill) read this tuple as the contract, so keep the two in step.
REGIME_KEYS = (
    "PYTHONPATH",
    "http_proxy",
    "https_proxy",
    "NO_PROXY",
    "no_proxy",
    "XDG_CACHE_HOME",
)
MEMBER_MODULE_PREFIX = "python_suites_member_"


def say(msg):
    print("%s %s" % (PREFIX, msg), flush=True)


# --------------------------------------------------------------------------
# Step 3 predicates (also imported by scripts/test_python_suites_driver.py, P6).


def parse(source, path):
    """ast.parse under the running interpreter; SyntaxError propagates."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        return ast.parse(source, filename=path)


def string_constants(tree):
    return {
        n.value
        for n in ast.walk(tree)
        if isinstance(n, ast.Constant) and isinstance(n.value, str)
    }


def _is_main_guard(test):
    if not (
        isinstance(test, ast.Compare)
        and len(test.ops) == 1
        and isinstance(test.ops[0], ast.Eq)
    ):
        return False
    a, b = test.left, test.comparators[0]

    def is_name(n):
        return isinstance(n, ast.Name) and n.id == "__name__"

    def is_main(n):
        return isinstance(n, ast.Constant) and n.value == "__main__"

    return (is_name(a) and is_main(b)) or (is_main(a) and is_name(b))


def is_self_test_entry_point(tree):
    """3(b)'s population: a top-level __main__ guard AND the '--self-test' constant."""
    guard = any(
        isinstance(n, ast.If) and _is_main_guard(n.test) for n in tree.body
    )
    return guard and SELF_TEST_FLAG in string_constants(tree)


def names_by_path(constants, entry, member):
    """Does a member whose string constants are `constants` name `entry` by path?"""
    if entry in constants:
        return True
    rel = posixpath.relpath(entry, posixpath.dirname(member) or ".")
    return rel in constants


def _is_unittest_name(name):
    return name == "unittest" or name.startswith("unittest.")


def testcase_analysis(tree):
    """3(a): ([(name, lineno)], [unresolved]) for one file.

    The first list is the classes whose base resolves in-file to a TestCase /
    IsolatedAsyncioTestCase of any `unittest.*` module. The second lists the
    unittest import forms this resolver cannot follow (a dynamic import of a
    unittest module): the caller fails closed on any."""
    modules = set()  # names bound to unittest or a unittest.* module
    direct = set()  # names bound to TestCase / IsolatedAsyncioTestCase
    unresolved = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for a in node.names:
                if _is_unittest_name(a.name):
                    # `import unittest.mock` binds `unittest`; `... as m` binds the submodule.
                    modules.add(a.asname or "unittest")
        elif isinstance(node, ast.ImportFrom):
            if node.level or not node.module or not _is_unittest_name(node.module):
                continue
            for a in node.names:
                if a.name == "*":
                    direct.update(TESTCASE_BASES)
                elif a.name in TESTCASE_BASES:
                    direct.add(a.asname or a.name)
                else:
                    # any other imported name may be a submodule (`from unittest import mock`)
                    modules.add(a.asname or a.name)
        elif isinstance(node, ast.Call):
            fn = node.func
            callee = fn.id if isinstance(fn, ast.Name) else fn.attr if isinstance(fn, ast.Attribute) else None
            if (
                callee in ("__import__", "import_module")
                and node.args
                and isinstance(node.args[0], ast.Constant)
                and isinstance(node.args[0].value, str)
                and _is_unittest_name(node.args[0].value)
            ):
                unresolved.append("%s(%r) (line %d)" % (callee, node.args[0].value, node.lineno))

    def is_module(expr):
        if isinstance(expr, ast.Name):
            return expr.id in modules
        return isinstance(expr, ast.Attribute) and is_module(expr.value)

    def resolves(expr):
        if isinstance(expr, ast.Name):
            return expr.id in direct
        if isinstance(expr, ast.Attribute):
            return expr.attr in TESTCASE_BASES and is_module(expr.value)
        return False

    def alias_targets(node):
        if isinstance(node, ast.Assign) and resolves(node.value):
            return [t.id for t in node.targets if isinstance(t, ast.Name)]
        if (
            isinstance(node, ast.AnnAssign)
            and node.value is not None
            and isinstance(node.target, ast.Name)
            and resolves(node.value)
        ):
            return [node.target.id]
        return []

    found = {}
    changed = True
    while changed:
        changed = False
        for node in ast.walk(tree):
            if isinstance(node, ast.ClassDef) and node.name not in found:
                if any(resolves(b) for b in node.bases):
                    found[node.name] = node.lineno
                    direct.add(node.name)
                    changed = True
            else:
                for name in alias_targets(node):
                    if name not in direct:
                        direct.add(name)
                        changed = True
    return sorted(found.items(), key=lambda kv: kv[1]), unresolved


def complement_failures(members, trees, all_py):
    """Step 3 over non-members. `trees` maps every parsed tracked .py to its AST."""
    member_set = set(members)
    member_constants = {
        m: string_constants(trees[m]) for m in members if m in trees
    }
    failures = []
    for path in all_py:  # git_lines returns it sorted
        if path in member_set or path not in trees:
            continue
        tree = trees[path]
        classes, unresolved = testcase_analysis(tree)
        if unresolved:
            failures.append(
                "%s imports unittest in a form step 3(a) cannot resolve: %s"
                " (use a plain `import unittest` / `from unittest import ...`)"
                % (path, ", ".join(unresolved))
            )
        if classes:
            failures.append(
                "%s defines unittest.TestCase subclass(es) %s but is not a set member"
                " (step 3(a): rename it test_*.py)"
                % (path, ", ".join("%s (line %d)" % c for c in classes))
            )
        if is_self_test_entry_point(tree) and not any(
            names_by_path(consts, path, m) for m, consts in member_constants.items()
        ):
            failures.append(
                "%s is a %s entry point that no set member names by path"
                " (step 3(b): add a tracked test_*.py wrapper per the contract in"
                " scripts/python-suites.sh)" % (path, SELF_TEST_FLAG)
            )
    return failures


# --------------------------------------------------------------------------
# The driver.


def without_git_env(env):
    """`env` minus every GIT_* variable: the caller's hook / worktree context
    must neither relocate the driver's own git calls (GIT_DIR, GIT_INDEX_FILE,
    ...), reinterpret its pathspecs (GIT_NOGLOB_PATHSPECS, ...) nor reach a
    member's git children."""
    return {k: v for k, v in env.items() if not k.startswith("GIT_")}


def git_lines(root, *args):
    env = without_git_env(os.environ)
    out = subprocess.run(
        ["git", "-C", root] + list(args),
        env=env,
        stdout=subprocess.PIPE,
        check=True,
    ).stdout
    return sorted(p for p in out.decode("utf-8", "surrogateescape").split("\0") if p)


def held_proxy_socket():
    """The socket that holds the proxy port for the run: bound to 127.0.0.1, with
    neither SO_REUSEADDR nor SO_REUSEPORT (no setsockopt; not socket.create_server,
    which CPython makes set SO_REUSEADDR off Windows), never listening. The caller
    closes it at the run's end. The driver's claim is that no connection to the port
    succeeds in between ([C4]: measured on macOS; Linux pending the Ra2 run)."""
    import socket

    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    try:
        s.bind(("127.0.0.1", 0))
    except BaseException:
        s.close()
        raise
    return s


def regime_env(base, guard_dir, port, cache_dir):
    env = without_git_env(base)
    inherited = env.get("PYTHONPATH")
    env["PYTHONPATH"] = guard_dir + (os.pathsep + inherited if inherited else "")
    env["http_proxy"] = "http://127.0.0.1:%d" % port
    env["https_proxy"] = "http://127.0.0.1:%d" % port
    env.pop("NO_PROXY", None)
    env.pop("no_proxy", None)
    env["XDG_CACHE_HOME"] = cache_dir
    return env


def run(root, tmp):
    failures = []

    members = git_lines(root, "ls-files", "-z", "--", MEMBER_PATHSPEC)
    if not members:
        say("FAIL set: git ls-files '%s' is empty -- nothing to run" % MEMBER_PATHSPEC)
        return 1
    all_py = git_lines(root, "ls-files", "-z", "--", ALL_PY_PATHSPEC)
    outside = sorted(set(members) - set(all_py))
    if outside:
        say("FAIL set: member(s) %s missing from the tracked .py population" % ", ".join(outside))
        return 1

    trees = {}
    for path in all_py:
        try:
            with open(os.path.join(root, path), "rb") as f:
                trees[path] = parse(f.read(), path)
        except (OSError, SyntaxError, ValueError) as e:
            failures.append(
                "%s does not parse under Python %d.%d (%s: %s)"
                % (path, sys.version_info[0], sys.version_info[1], type(e).__name__, e)
            )
    failures.extend(complement_failures(members, trees, all_py))

    roots = {}
    for m in members:
        roots.setdefault(posixpath.dirname(m), []).append(m)
    say(
        "%d member(s) in %d root(s); %d tracked .py parsed"
        % (len(members), len(roots), len(trees))
    )

    guard_dir = os.path.join(tmp, "guard")
    script = os.path.abspath(__file__)
    total = 0
    started = time.monotonic()
    holder = held_proxy_socket()
    try:
        port = holder.getsockname()[1]
        k = 0
        for rdir, rmembers in sorted(roots.items()):
            say("root %s (%d member(s))" % (rdir or ".", len(rmembers)))
            for m in sorted(rmembers):
                cache_dir = os.path.join(tmp, "xdg-cache-%d" % k)
                os.mkdir(cache_dir)
                out = os.path.join(tmp, "result-%d.json" % k)
                k += 1
                env = regime_env(os.environ, guard_dir, port, cache_dir)
                sys.stdout.flush()
                sys.stderr.flush()
                t0 = time.monotonic()
                proc = subprocess.run(
                    [sys.executable, script, "load", root, rdir, out, m],
                    env=env,
                    cwd=root,
                )
                elapsed = time.monotonic() - t0
                result = None
                wrote = proc.returncode == 0 and os.path.exists(out)
                if wrote:
                    try:
                        with open(out) as f:
                            result = json.load(f).get(m)
                    except (OSError, ValueError, AttributeError):
                        result = None  # unreadable or not a dict: the member fails, the run goes on
                if not (
                    isinstance(result, dict)
                    and isinstance(result.get("passed"), int)
                    and isinstance(result.get("problems"), list)
                ):
                    result = None
                if result is None:
                    failures.append(
                        "%s: no result from the loader" % m
                        if wrote
                        else "%s: loader exited %d without a result" % (m, proc.returncode)
                    )
                    verdict = "FAIL " + failures[-1]
                else:
                    failures.extend(result["problems"])
                    if result["passed"] == 0:
                        failures.append("%s: no test executed and passed (step 5)" % m)
                    total += result["passed"]
                    verdict = "%s %s: %d test(s) passed" % (
                        "ok  " if result["passed"] and not result["problems"] else "FAIL",
                        m,
                        result["passed"],
                    )
                say(verdict)
                say("time %s %.1f" % (m, elapsed))
    finally:
        holder.close()

    if failures:
        for f in failures:
            say("FAIL " + f)
        say("RED -- %d failure(s)" % len(failures))
        code = 1
    else:
        say("GREEN -- %d member(s), %d test(s) passed, offline" % (len(members), total))
        code = 0
    say("wall %.1f" % (time.monotonic() - started))
    return code


# --------------------------------------------------------------------------
# The per-member loader (runs under the regime).


class _Result(unittest.TestResult):
    def __init__(self, member, modname):
        super().__init__()
        self.member = member
        self.modname = modname
        self.passed = 0
        self.problems = []

    def _name(self, test):
        tid = test.id()
        if tid.startswith(self.modname + "."):
            tid = tid[len(self.modname) + 1 :]
        return "%s::%s" % (self.member, tid)

    def _bad(self, kind, test, detail):
        name = self._name(test)
        say("test %s %s" % (kind, name))
        if detail:
            sys.stdout.write(detail if detail.endswith("\n") else detail + "\n")
        self.problems.append("%s %s" % (kind, name))

    def addSuccess(self, test):
        super().addSuccess(test)
        self.passed += 1
        say("test ok %s" % self._name(test))

    def addFailure(self, test, err):
        super().addFailure(test, err)
        self._bad("FAILED", test, self._exc_info_to_string(err, test))

    def addError(self, test, err):
        super().addError(test, err)
        self._bad("ERROR", test, self._exc_info_to_string(err, test))

    def addSkip(self, test, reason):
        super().addSkip(test, reason)
        self._bad("SKIPPED", test, "skip reason: %s" % reason)

    def addExpectedFailure(self, test, err):
        super().addExpectedFailure(test, err)
        self._bad("EXPECTED-FAILURE", test, "")

    def addUnexpectedSuccess(self, test):
        super().addUnexpectedSuccess(test)
        self._bad("UNEXPECTED-SUCCESS", test, "")

    def addSubTest(self, test, subtest, err):
        super().addSubTest(test, subtest, err)
        if err is not None:
            self._bad("FAILED", subtest, self._exc_info_to_string(err, subtest))


def _never_runs_body(test):
    """The function kind of a test method whose body we cannot show runs, else
    None: a generator / async generator function on any class, or a coroutine
    function on a class that is not IsolatedAsyncioTestCase (calling it only
    creates the coroutine / generator). The one exemption is a coroutine
    function on an IsolatedAsyncioTestCase, which awaits it."""
    method = getattr(test, getattr(test, "_testMethodName", ""), None)
    if method is None:
        return None
    try:
        method = inspect.unwrap(method)
    except ValueError:
        pass
    for kind, check in (
        ("coroutine function", inspect.iscoroutinefunction),
        ("generator function", inspect.isgeneratorfunction),
        ("async generator function", inspect.isasyncgenfunction),
    ):
        if check(method):
            if kind == "coroutine function" and isinstance(test, unittest.IsolatedAsyncioTestCase):
                return None
            return kind
    return None


def _flatten(suite):
    for t in suite:
        if isinstance(t, unittest.TestSuite):
            yield from _flatten(t)
        else:
            yield t


def load(root, rdir, out, member):
    import socket

    if getattr(socket, GUARD_MARK, 0) != 1:
        say(
            "FAIL %s: the offline guard is not installed exactly once"
            " (marker %r) -- refusing to run" % (member, getattr(socket, GUARD_MARK, 0))
        )
        sys.exit(98)
    table = getattr(socket, GUARD_TABLE, None)
    if not table:
        say("FAIL %s: the offline guard published no table -- refusing to run" % member)
        sys.exit(98)
    for owner, name, value in table:
        if getattr(owner, name, None) is not value:
            say(
                "FAIL %s: the offline guard's %s.%s was displaced before the member was"
                " imported -- refusing to run"
                % (member, getattr(owner, "__name__", owner), name)
            )
            sys.exit(98)
    rootdir = os.path.join(root, rdir)
    here = os.path.dirname(os.path.abspath(__file__))
    if sys.path and os.path.abspath(sys.path[0] or ".") == here:
        sys.path[0] = rootdir
    else:
        sys.path.insert(0, rootdir)
    os.chdir(root)
    # Loaded from its PATH under a name that is not its stem: a same-named module
    # elsewhere on sys.path or in sys.modules can never stand in for the member.
    modname = MEMBER_MODULE_PREFIX + posixpath.splitext(posixpath.basename(member))[0]
    r = _Result(member, modname)
    try:
        path = os.path.join(root, member)
        spec = importlib.util.spec_from_file_location(modname, path)
        mod = importlib.util.module_from_spec(spec)
        sys.modules[modname] = mod
        spec.loader.exec_module(mod)
        if os.path.realpath(getattr(mod, "__file__", "") or "") != os.path.realpath(path):
            raise ImportError(
                "member %s loaded from %s, not from %s"
                % (member, getattr(mod, "__file__", None), path)
            )
        loader = unittest.TestLoader()
        suite = loader.loadTestsFromModule(mod)
        for t in _flatten(suite):
            kind = _never_runs_body(t)
            if kind:
                where = (
                    " on a class that is not IsolatedAsyncioTestCase"
                    if kind == "coroutine function"
                    else ""
                )
                r.problems.append(
                    "%s::%s is a %s%s (calling it runs no body)"
                    % (member, t.id()[len(modname) + 1 :], kind, where)
                )
        for e in loader.errors:
            r.problems.append("%s: loader error: %s" % (member, e.strip().splitlines()[-1]))
            sys.stdout.write(e)
        suite.run(r)
    except KeyboardInterrupt:
        raise
    except BaseException:
        tb = traceback.format_exc()
        sys.stdout.write(tb)
        r.problems.append(
            "%s: import failed (%s)" % (member, tb.strip().splitlines()[-1])
        )
    sys.stdout.flush()
    with open(out, "w") as f:
        json.dump({member: {"passed": r.passed, "problems": r.problems}}, f)
    return 0


def main(argv):
    if argv[:1] == ["run"] and len(argv) == 3:
        return run(argv[1], argv[2])
    if argv[:1] == ["load"] and len(argv) == 5:
        return load(argv[1], argv[2], argv[3], argv[4])
    say("FAIL usage: python_suites.py run ROOT TMP | load ROOT RDIR OUT MEMBER")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
PY_DRIVER

cat > "$tmp/guard/sitecustomize.py" <<'PY_GUARD'
# The python-suites offline guard (scripts/python-suites.sh). Installed through
# PYTHONPATH; runs at interpreter startup, before any member loads.
import os
import sys

_MARK = "_python_suites_guard_installs"
_TABLE = "_python_suites_guard_table"


class _OfflineRegimeError(OSError):
    pass


def _deny(what):
    def deny(*args, **kwargs):
        raise _OfflineRegimeError("python-suites offline regime: %s denied" % what)

    deny.__name__ = what.rsplit(".", 1)[-1]
    return deny


def _deny_unless_unix(what, original):
    """connect / connect_ex: AF_UNIX (local IPC: multiprocessing's forkserver
    and Manager, ...) goes through; every other family -- AF_INET, AF_INET6 and
    any family not known here -- is denied (fail closed)."""
    import socket

    unix = getattr(socket, "AF_UNIX", None)
    deny = _deny(what)

    def guarded(self, *args, **kwargs):
        if unix is not None and self.family == unix:
            return original(self, *args, **kwargs)
        return deny()

    guarded.__name__ = what.rsplit(".", 1)[-1]
    return guarded


def _install():
    import socket

    if getattr(socket, _MARK, 0):
        return
    table = [
        (socket.socket, "connect", _deny_unless_unix("socket.connect", socket.socket.connect)),
        (socket.socket, "connect_ex", _deny_unless_unix("socket.connect_ex", socket.socket.connect_ex)),
    ] + [
        (socket, name, _deny("socket." + name))
        for name in (
            "getaddrinfo",
            "gethostbyname",
            "gethostbyname_ex",
            "gethostbyaddr",
            "getnameinfo",
        )
    ]
    for owner, name, fn in table:
        setattr(owner, name, fn)
    setattr(socket, _TABLE, table)  # the loader checks these are still in place
    setattr(socket, _MARK, getattr(socket, _MARK, 0) + 1)


def _chain_next_sitecustomize():
    here = os.path.dirname(os.path.abspath(__file__))
    rest = None
    for i, p in enumerate(sys.path):
        if os.path.abspath(p or ".") == here:
            rest = sys.path[i + 1 :]
            break
    if rest is None:
        return
    import importlib.util
    from importlib.machinery import PathFinder

    spec = PathFinder.find_spec("sitecustomize", rest)
    if spec is None or spec.loader is None:
        return
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)


try:
    _install()
except BaseException as e:  # fail closed: `site` would print this and carry on
    sys.stderr.write(
        "python-suites: FAIL the offline guard did not install (%s: %s);"
        " refusing to run unguarded\n" % (type(e).__name__, e)
    )
    sys.stderr.flush()
    os._exit(97)
_chain_next_sitecustomize()
PY_GUARD

python3 -I "$tmp/driver/python_suites.py" run "$root" "$tmp"
