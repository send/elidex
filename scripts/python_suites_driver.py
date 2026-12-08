# The python-suites driver. scripts/python-suites.sh exec's this file; it copies itself to
# driver/python_suites.py in the temporary directory it makes, and each loader runs that copy.
"""Python half of scripts/python-suites.sh -- see that file's header."""

import signal
import sys

# Header INTERRUPTION: the signals the driver answers. The driver blocks STOP_SIGNALS first and
# installs no handler; attend() reads the pending ones. A stop signal that was ignored at start is
# left unblocked and ignored. A loader (`load`) blocks nothing.
STOP_SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT)

if sys.argv[1:2] == ["run"] and len(sys.argv) == 3:  # `run ROOT`, read from argv alone
    HELD = frozenset(s for s in STOP_SIGNALS if signal.getsignal(s) is not signal.SIG_IGN)
    INHERITED_MASK = signal.pthread_sigmask(signal.SIG_BLOCK, HELD)
    if signal.SIGINT in HELD:  # CPython's default_int_handler off: no KeyboardInterrupt in the driver
        signal.signal(signal.SIGINT, signal.SIG_DFL)
    # The bytes each loader runs (driver/python_suites.py in the run's directory), read once.
    try:
        with open(__file__, "rb") as _f:
            SOURCE = _f.read()
    except OSError:
        SOURCE = None

import ast
import importlib.util
import inspect
import json
import os
import posixpath
import re
import resource
import shutil
import subprocess
import tempfile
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
# Header step 4: the one override of J, read and checked here and never passed to a loader.
JOBS_VAR = "PYSUITES_JOBS"
JOBS_RE = re.compile(r"[1-9][0-9]{0,5}")
# Header INTERRUPTION: the grace (driver-defined) between the SIGINT to the loaders' groups
# and the SIGKILL to every group.
GRACE = 5.0
POLL = 0.05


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
        if path != "scripts/python_suites_driver.py" and is_self_test_entry_point(tree) and not any(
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
    succeeds in between ([C4]: measured on macOS; on Linux by PR #915's Ra2 run, all 8 ECONNREFUSED)."""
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


def jobs_setting(n):
    """(J, source) for a set of n members, or (None, failure) for a bad override."""
    raw = os.environ.get(JOBS_VAR)
    if raw is not None and not JOBS_RE.fullmatch(raw):
        return None, "%s=%r is not a positive decimal integer of at most six digits" % (JOBS_VAR, raw)
    if raw is not None:
        j, source = int(raw), JOBS_VAR
    else:
        cpus = os.process_cpu_count()
        j, source = max(1, (cpus or 0) // 2), "process_cpu_count()=%s" % cpus
    return min(j, n), source


def _exit_status(proc):
    """Loader `proc`'s exit status, None while it runs. Observed without reaping it (WNOWAIT):
    until it is reaped its PID, and so its group's ID, is not reused, so a signal to the group
    never reaches an unrelated one."""
    r = os.waitid(os.P_PID, proc.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT)
    if r is None:
        return None
    return r.si_status if r.si_code == os.CLD_EXITED else -r.si_status


def _signal_group(pid, sig):
    """`sig` to loader `pid`'s group. ESRCH: the group is gone. EPERM: macOS refuses a group
    that holds only its zombie leader; the ID is still this driver's unreaped child's, so it
    names no other group, and nothing is left that the driver could stop."""
    try:
        os.killpg(pid, sig)
    except (ProcessLookupError, PermissionError):
        pass


def kill_loaders(loaders):
    """SIGKILL to the group of every loader not yet reaped, then reap every loader."""
    for proc in loaders:
        if proc.returncode is None:
            _signal_group(proc.pid, signal.SIGKILL)
    for proc in loaders:
        proc.wait()


class Stops:
    """The stop signals attend() has taken: the first one (its number) and how many. Only attend()
    writes them."""

    first = None
    count = 0


def attend():
    """Header INTERRUPTION: the one place the driver answers a stop signal, at the head of the
    scheduler's loop and of the grace's. Each pending stop signal is taken with sigwait (clearing
    it, so a second of the same number shows), in STOP_SIGNALS order; the first ever taken is the
    one the driver ends by. A pending signal outside HELD (one inherited blocked and ignored) is
    not looked at."""
    pend = signal.sigpending() & HELD
    for s in STOP_SIGNALS:
        if s in pend:
            signal.sigwait({s})
            Stops.count += 1
            if Stops.first is None:
                Stops.first = s


def _restore_mask():
    """In a loader's child before its exec: back to the mask the driver was started with, so the
    loader and its member see what the driver's caller gave (HELD is the driver's alone)."""
    signal.pthread_sigmask(signal.SIG_SETMASK, INHERITED_MASK)


def stop_loaders(loaders):
    """SIGINT to the group of every loader not yet reaped, the grace (until every loader has
    exited, cut short once two stop signals have been taken in all -- an absolute count, whatever
    path came here), SIGKILL to those groups, then reap every loader."""
    for proc in loaders:
        if proc.returncode is None:
            _signal_group(proc.pid, signal.SIGINT)
    deadline = time.monotonic() + GRACE
    while time.monotonic() < deadline:
        attend()
        if Stops.count >= 2:
            break
        if all(proc.returncode is not None or _exit_status(proc) is not None for proc in loaders):
            break
        time.sleep(POLL)
    kill_loaders(loaders)  # SIGKILL after the grace


def _read(path):
    with open(path, "rb") as f:
        return f.read()


def install(root, tmp):
    """The driver's copy of itself and the guard's, into the run's directory `tmp`: the FAIL text
    of the first that fails (fail closed), else None. Each loader runs the driver's copy."""
    guard_src = os.path.join(root, "scripts", "python_suites_guard.py")

    def put(sub, name, data, refusal, src):
        try:
            if data is None:
                raise OSError("unreadable when the driver started")
            os.mkdir(os.path.join(tmp, sub))
            with open(os.path.join(tmp, sub, name), "xb") as f:
                f.write(data)
        except OSError:
            return refusal % src
        return None

    try:
        guard = _read(guard_src)
    except OSError:
        guard = None  # put() refuses it the same way
    return put(
        "driver", "python_suites.py", SOURCE, "driver: cannot install the driver from %s -- refusing to run", __file__
    ) or put(
        "guard", "sitecustomize.py", guard, "guard: cannot install the offline guard from %s -- refusing to run unguarded", guard_src
    )


def finish(code):
    """Header INTERRUPTION: the four steps every ending of `run` takes, in this order: core files
    off; the first stop signal taken, if any, re-sent to the driver itself (pending, since it is
    blocked); unblock -- that signal alone if there is one, which ends the driver at its default
    action, else every HELD one, so one still pending ends it too; then the ending's own exit
    status (128 + the signal only if the unblock returned)."""
    for stream in (sys.stdout, sys.stderr):
        if stream is None:  # an interpreter started with fd 1 or 2 closed
            continue
        try:
            stream.flush()
        except OSError:
            pass  # a reader that closed the pipe: the steps still run
    resource.setrlimit(resource.RLIMIT_CORE, (0, resource.getrlimit(resource.RLIMIT_CORE)[1]))
    first = Stops.first
    if first is not None:
        os.kill(os.getpid(), first)
    signal.pthread_sigmask(signal.SIG_UNBLOCK, {first} if first is not None else HELD)
    return 128 + first if first is not None else code


def run(root):
    """Header INTERRUPTION: the driver makes the run's directory (its signals blocked already),
    and whatever the ending, every loader is reaped (`schedule`) before the directory goes (here);
    a stop signal ends the driver by that signal (128 + its number only if re-sending it returns)."""
    # An inherited SIG_IGN would reap the loaders by itself, freeing a group ID still to be signalled.
    signal.signal(signal.SIGCHLD, signal.SIG_DFL)
    tmp = error = None
    code = 1
    try:
        tmp = tempfile.mkdtemp(prefix="python-suites.", dir=os.environ.get("TMPDIR") or "/tmp")
        failure = install(root, tmp)
        if failure is not None:
            print("%s FAIL %s" % (PREFIX, failure), file=sys.stderr, flush=True)
        else:
            code = schedule(root, tmp)
    except BaseException:  # the groups are stopped and reaped by now (schedule)
        error = traceback.format_exc()
    if tmp is not None:  # only the directory this run made
        shutil.rmtree(tmp, ignore_errors=True)
    if error is not None:
        if sys.stderr is not None:  # fd 2 closed at start: nothing to write to, finish() still runs
            try:
                sys.stderr.write(error)
                sys.stderr.flush()
            except OSError:
                pass
    return finish(code)


def schedule(root, tmp):
    failures = []

    members = git_lines(root, "ls-files", "-z", "--", MEMBER_PATHSPEC)
    if not members:
        say("FAIL set: git ls-files '%s' is empty -- nothing to run" % MEMBER_PATHSPEC)
        return 1
    jobs, source = jobs_setting(len(members))
    if jobs is None:
        say("FAIL jobs: " + source)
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
    order = [(rdir, m) for rdir, rmembers in sorted(roots.items()) for m in sorted(rmembers)]
    say(
        "%d member(s) in %d root(s); %d tracked .py parsed"
        % (len(members), len(roots), len(trees))
    )
    say("jobs %d (%s)" % (jobs, source))

    guard_dir = os.path.join(tmp, "guard")
    script = os.path.join(tmp, "driver", "python_suites.py")  # install() wrote it
    base = dict(os.environ)
    base.pop(JOBS_VAR, None)  # the driver's alone (header step 4)
    total = 0
    started = time.monotonic()
    live = {}  # k -> (loader, start time) while it runs, at most `jobs`
    loaders = []  # every loader started, reaped only after the last signal to its group
    # k -> (exit status, seconds, None) once its loader has ended, or (None, None, "still running" /
    # "not started") once the run is stopped; not yet reported
    done = {}
    shown = None  # the root whose heading was shown last

    def member_file(k, stem, ext=""):
        """Member k's file (or directory) in the run's directory."""
        return os.path.join(tmp, "%s-%d%s" % (stem, k, ext))

    def heading(k):
        rdir = order[k][0]
        nonlocal shown
        if shown != rdir:
            shown = rdir
            say("root %s (%d member(s))" % (rdir or ".", len(roots[rdir])))

    def block(k):
        with open(member_file(k, "block", ".txt"), "rb") as f:
            data = f.read()
        if data and not data.endswith(b"\n"):
            data += b"\n"
        sys.stdout.flush()
        sys.stdout.buffer.write(data)
        sys.stdout.buffer.flush()

    def start(k):
        rdir, m = order[k]
        cache_dir = member_file(k, "xdg-cache")
        os.mkdir(cache_dir)
        out = member_file(k, "result", ".json")
        env = regime_env(base, guard_dir, port, cache_dir)
        with open(member_file(k, "block", ".txt"), "ab") as f:  # O_APPEND guarantees appending only for writes through this descriptor (inherited by the loader and its children); a child that reopens /dev/stdout by path gets a new description and may truncate or overwrite
            proc = subprocess.Popen(
                [sys.executable, script, "load", root, rdir, out, m],
                env=env,
                cwd=root,
                stdout=f, stderr=subprocess.STDOUT,
                start_new_session=True,
                preexec_fn=_restore_mask,
            )
        live[k] = (proc, time.monotonic())
        loaders.append(proc)

    def release(k):
        """Member k's heading (if its root's is not out yet), its block, its verdict line and, if
        its loader ended, its time line."""
        nonlocal total
        m = order[k][1]
        out = member_file(k, "result", ".json")
        returncode, elapsed, interrupted = done.pop(k)
        heading(k)
        if interrupted is not None:
            if interrupted == "still running":
                block(k)  # its output so far
            failures.append("%s: interrupted (%s)" % (m, interrupted))
            say("FAIL " + failures[-1])
            return
        block(k)
        result = None
        wrote = returncode == 0 and os.path.exists(out)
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
                else "%s: loader exited %d without a result" % (m, returncode)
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

    def collect():
        """Move the loaders that have ended from `live` to `done`."""
        for k, (proc, t0) in list(live.items()):
            status = _exit_status(proc)
            if status is not None:
                done[k] = (status, time.monotonic() - t0, None)
                del live[k]

    holder = held_proxy_socket()
    try:
        port = holder.getsockname()[1]
        nxt = rel = 0  # the next member to start / to report
        # One pass: attend, the wait, the ends seen and released, the free slots filled.
        while rel < len(order):
            attend()
            if Stops.first is not None:
                break
            time.sleep(POLL)
            collect()
            while rel in done:
                release(rel)
                rel += 1
            while nxt < len(order) and len(live) < jobs:
                start(nxt)
                nxt += 1
        collect()  # only after a stop signal: one more look, a loader may have ended
        for k in range(rel, len(order)):
            if k not in done:
                done[k] = (None, None, "still running" if k in live else "not started")
        stop_loaders(loaders)  # at every ending: a finished loader's group may still hold descendants
        for k in range(rel, len(order)):
            release(k)
    except BaseException:  # the groups are stopped the same way as at every other ending
        try:
            stop_loaders(loaders)
        except BaseException:
            kill_loaders(loaders)
        raise
    finally:
        holder.close()

    if failures:
        for f in failures:
            say("FAIL " + f)
        say("RED -- %d failure(s)" % len(failures))
        code = 1
    elif Stops.first is not None:  # every member was reported before the stop was seen
        say("RED -- stopped by signal %d" % Stops.first)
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
        self.current = None  # the test last started

    def startTest(self, test):
        super().startTest(test)
        self.current = test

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

    # Header INTERRUPTION: the driver stops a loader with SIGINT. CPython keeps an
    # inherited SIG_IGN, so put the handler back: the member then gets
    # KeyboardInterrupt and runs its own cleanup (SIG_DFL would skip it).
    signal.signal(signal.SIGINT, signal.default_int_handler)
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
        # unittest re-raises KeyboardInterrupt before the test's doCleanups(): run them here.
        if r.current is not None:
            r.current.doCleanups()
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
    if argv[:1] == ["run"] and len(argv) == 2:
        return run(argv[1])
    if argv[:1] == ["load"] and len(argv) == 5:
        return load(argv[1], argv[2], argv[3], argv[4])
    say("FAIL usage: python_suites.py run ROOT | load ROOT RDIR OUT MEMBER")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
