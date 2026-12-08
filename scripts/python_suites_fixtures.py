"""Shared fixtures for the python-suites pins (slice A-iii, memo §6).

Imported by the six pin files (`test_python_suites_{driver,regime,member,sched,interrupt,ci}.py`).
This module is NOT a set member and defines no `unittest.TestCase` subclass:
the driver's complement check (a) fails any tracked non-`test_*.py` file that
does, so `DriverCase` is a plain mixin that each pin class combines with
`unittest.TestCase`. It carries no `--self-test` constant either (check (b)).

Every process the pins start goes through `_launch` (pinned by G9), which
refuses a launch that changes a regime key unless its purpose is one of the
named members of the unguarded-child class (`UNGUARDED_LAUNCHES`).
"""

# pyright: reportAttributeAccessIssue=false

from __future__ import annotations

import atexit
import contextlib
import json
import os
import posixpath
import shutil
import signal
import subprocess
import sys
import tempfile
import textwrap
import time
import types
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
DRIVER = REPO / "scripts" / "python-suites.sh"
DRIVER_PY = REPO / "scripts" / "python_suites_driver.py"
GUARD = REPO / "scripts" / "python_suites_guard.py"
LAUNCH_TIMEOUT = 600

# Every file that is part of the pins (members and helper modules). P6 and G9
# read all of them, so splitting the pins cannot hide a stray launch or a
# credited entry point in one of the pieces. P6 also checks the list is closed:
# a scripts/ module a pin file imports, or a file importing a pin helper, is listed.
PIN_FILES = (
    "scripts/test_python_suites_driver.py",
    "scripts/test_python_suites_regime.py",
    "scripts/test_python_suites_member.py",
    "scripts/test_python_suites_sched.py",
    "scripts/test_python_suites_interrupt.py",
    "scripts/test_python_suites_ci.py",
    "scripts/python_suites_fixtures.py",
    "scripts/python_suites_readers.py",
)

# ---------------------------------------------------------------------------
# The driver's own Python half, loaded from its file (P6 calls its
# predicates; REGIME_KEYS comes from it so the pins and the driver cannot
# disagree on the key set).


def load_driver_module(text=None):
    """The driver's Python half `text` (default: the live scripts/python_suites_driver.py) as a module."""
    if text is None:
        text = DRIVER_PY.read_text(encoding="utf-8")
    mod = types.ModuleType("python_suites_driver")
    exec(compile(text, str(DRIVER_PY), "exec"), mod.__dict__)
    return mod


DRV = load_driver_module()
REGIME_KEYS = DRV.REGIME_KEYS
GUARD_MSG = "python-suites offline regime"


# ---------------------------------------------------------------------------
# Launch accounting (G9).

# The named members of the unguarded-child class that this file launches. The
# G10 fixture member's own override children (`G10_MEMBER`) are the other named
# members; they are launched by that scratch member, not here.
UNGUARDED_LAUNCHES = {
    "g9-baseline": "a plant run outside the regime (regime keys stripped), "
    "against a loopback listener only, to show the plant can fire",
    "g6-inherited-driver": "the driver launched with inherited NO_PROXY / "
    "no_proxy / proxy / XDG_CACHE_HOME values; its descendants are under the "
    "inner driver's regime (G7)",
}


# The directories a pin-file child resolves programs from: the admitted interpreter's directory
# first (so `python3` is the interpreter running the pins, never a mise shim), then the two
# directories that hold `bash`, `git` and the POSIX utilities the scratch driver calls on both
# macOS and ubuntu-24.04.
CHILD_PATH = os.pathsep.join((os.path.dirname(sys.executable), "/usr/bin", "/bin"))


# The mise isolation of every pin-file child (invariant I7 (iii)). The variable names are copied from
# scripts/python_pin_testing.py (MISE_DIRS / MISE_VARS), which a pin file must not import (P6); the
# driver pin loads that helper by path and asserts the two lists agree.
MISE_DIR_VARS = (
    ("MISE_DATA_DIR", "data"),
    ("MISE_CACHE_DIR", "cache"),
    ("MISE_STATE_DIR", "state"),
    ("MISE_CONFIG_DIR", "config"),
)
MISE_GLOBAL_VAR = "MISE_GLOBAL_CONFIG_FILE"
# Dropped from the caller's environment: a bash start-up file (BASH_ENV / ENV) or an exported
# function (BASH_FUNC_*) reaches a scratch bash driver and can rewrite PATH past CHILD_PATH.
DROPPED_PREFIXES = ("GIT_", "MISE_", "BASH_FUNC_")
DROPPED_NAMES = ("BASH_ENV", "ENV")

_iso_root = None


def mise_isolation_root():
    """One temp root for the process lifetime (made at first use, removed at exit)."""
    global _iso_root
    if _iso_root is None:
        _iso_root = tempfile.mkdtemp(prefix="python-suites-mise-")
        atexit.register(shutil.rmtree, _iso_root, True)
    return _iso_root


def base_env():
    """The caller's environment, isolated: no GIT_* / MISE_* / BASH_FUNC_* / BASH_ENV / ENV, PATH = CHILD_PATH.

    Invariant I7 (iii) (plan docs/plans/2026-10-python-pin-pr1-pin-and-gate.md, 4.3): a scratch
    driver whose PATH reached a mise shim would run the real mise in a tree holding a copied
    `.tool-versions`. Every launch of a pin file takes its environment from here, and whatever
    mise a child reaches (a distro package in /usr/bin included) WRITES only under one temp
    root (its data, state, config and cache directories and its global config file; it may
    still read system or ancestor config), is offline, and installs nothing.

    The one process-lifetime root is intentional: every launch of the process shares it, so what a
    mise writes under it outlives no launch's tree and nothing outside it, and the root is removed
    once, at exit."""
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.startswith(DROPPED_PREFIXES) and k not in DROPPED_NAMES
    }
    env["PATH"] = CHILD_PATH
    root = mise_isolation_root()
    for name, sub in MISE_DIR_VARS:
        d = os.path.join(root, "mise-" + sub)
        os.makedirs(d, exist_ok=True)
        env[name] = d
    g = os.path.join(root, "mise-global.toml")
    open(g, "w").close()
    env[MISE_GLOBAL_VAR] = g
    env["MISE_OFFLINE"] = "1"
    env["MISE_AUTO_INSTALL"] = "false"
    return env


def regime_changes(env, ref=None):
    """Regime keys on which `env` differs from `ref` (default: this process).

    PYTHONPATH is unchanged when it equals the reference or only appends after
    it (the contract's one allowed PYTHONPATH change); with no reference
    PYTHONPATH (this file run outside any driver, so no guard entry to keep
    first) any value is an append."""
    ref = os.environ if ref is None else ref
    changed = []
    for k in REGIME_KEYS:
        old, new = ref.get(k), env.get(k)
        if k == "PYTHONPATH" and new and (not old or new.startswith(old + os.pathsep)):
            continue
        if old != new:
            changed.append(k)
    return changed


def _launch(argv, *, env, purpose, cwd=None, timeout=LAUNCH_TIMEOUT, during=None):
    """Run `argv` in its own session and return (exit status, combined output). `during(proc)`,
    if given, runs once the process has started (e.g. to signal it). On any exception -- a timeout
    or `during` failing -- the process group gets SIGINT, the driver's grace plus a margin, then
    SIGKILL (the driver's own order, header INTERRUPTION), and the exception propagates; but an
    assert that failed in `during` before it sent any signal (`before_signals`) gets SIGKILL at
    once: the driver is not stopping then, so the grace would wait for nothing. A KeyboardInterrupt
    (the outer driver stopping this pin's loader) gets SIGTERM to the scratch driver's PID and no
    wait: SIGKILL to its group would kill the scratch driver but not its loaders (each in its own
    session), leaving orphans, while SIGTERM is held on every scene path (path (iv) ignores only
    SIGINT and SIGHUP; a run without a scene launcher keeps the disposition the pin inherited), so
    the scratch driver stops its own loaders by its normal stop steps; it is
    in its own session, so the outer SIGKILL does not reach it. The RecordedGroups cleanup stays."""
    changed = regime_changes(env)
    if changed and purpose not in UNGUARDED_LAUNCHES:
        raise AssertionError(
            "launch %r (purpose %r) changes regime key(s) %s but is not a named "
            "member of the unguarded-child class" % (argv, purpose, changed)
        )
    # Its own session, so a timeout kills the whole process group (a driver's descendants included),
    # not only the child `subprocess.run` would kill.
    proc = subprocess.Popen(
        [str(a) for a in argv],
        env=env,
        cwd=None if cwd is None else str(cwd),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )
    try:
        if during is not None:
            during(proc)
        stdout, _ = proc.communicate(timeout=timeout)
    except BaseException as e:
        if isinstance(e, KeyboardInterrupt):
            try:
                proc.send_signal(signal.SIGTERM)  # checks returncode first: never a reused PID
            except OSError:
                pass
            raise
        steps = ((signal.SIGINT, DRV.GRACE + 2.5), (signal.SIGKILL, None))
        if getattr(e, BEFORE_SIGNALS, False):
            steps = steps[1:]
        for sig, wait in steps:
            try:
                os.killpg(proc.pid, sig)
            except OSError:
                pass
            try:
                proc.communicate(timeout=wait)
                break
            except subprocess.TimeoutExpired:
                continue
        raise
    return proc.returncode, stdout.decode("utf-8", "replace")


BEFORE_SIGNALS = "python_suites_before_signals"


@contextlib.contextmanager
def before_signals():
    """The asserts a `_launch` callback makes after it has recorded the scratch members' pid files
    and before it sends its first signal: one that fails there marks its AssertionError, so
    `_launch` cleans up at once with SIGKILL (plan §4.4) -- the run is red already."""
    try:
        yield
    except AssertionError as e:
        setattr(e, BEFORE_SIGNALS, True)
        raise


# ---------------------------------------------------------------------------
# Scratch repositories.


class Scratch:
    def __init__(self, case, files):
        self.dir = case.tmpdir("python-suites-pin-")
        (self.dir / "scripts").mkdir()
        # A source mutant (the SM tests) sets `case.overrides` to {path: mutated text} for the files
        # the mutant changes (scripts/python_suites_driver.py, scripts/python-suites.sh); the others
        # are the live files.
        overrides = getattr(case, "overrides", None) or {}
        for src in (DRIVER, DRIVER_PY):
            if src in overrides:
                (self.dir / src.relative_to(REPO)).write_text(overrides[src], encoding="utf-8")
            else:
                shutil.copy(str(src), str(self.dir / src.relative_to(REPO)))
        # The driver's Step 1 reads the pin and runs its reader from its own tree (scratch
        # repositories x I1): each scratch tree holds the live pin and the live reader.
        shutil.copy(str(REPO / ".tool-versions"), str(self.dir / ".tool-versions"))
        shutil.copy(str(REPO / "scripts" / "python_pin.py"), str(self.dir / "scripts" / "python_pin.py"))
        shutil.copy(str(GUARD), str(self.dir / GUARD.relative_to(REPO)))
        for rel, body in files.items():
            p = self.dir / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(textwrap.dedent(body).lstrip("\n"), encoding="utf-8")
        self.git("-c", "init.defaultBranch=main", "init", "-q")
        self.git("add", "-A")

    def git(self, *args):
        code, out = _launch(["git"] + list(args), env=base_env(), cwd=self.dir, purpose="git")
        if code != 0:
            raise AssertionError("git %s failed: %s" % (args, out))
        return out

    def members(self):
        out = self.git("ls-files", "-z", "--", DRV.MEMBER_PATHSPEC)
        return sorted(p for p in out.split("\0") if p)

    def run(self, extra_env=None, purpose="driver", timeout=LAUNCH_TIMEOUT, during=None, ignore=None, mask=(), core_soft=0):
        """The scratch driver; an `extra_env` value of None removes that key. With `ignore` (a
        tuple of signal numbers, () for none) the driver starts behind NO_CORE_IGNORING: the four
        stop signals at SIG_DFL except those in `ignore` (as a shell's background job ignores SIGINT,
        or `nohup` SIGHUP), the signal mask exactly `mask`, and RLIMIT_CORE's soft limit `core_soft`
        (0, so no core file; path (iv) of the interruption pins sets 1, plan §4.4)."""
        e = base_env()
        for k, v in (extra_env or {}).items():
            if v is None:
                e.pop(k, None)
            else:
                e[k] = v
        argv = ["bash", self.dir / "scripts" / "python-suites.sh"]
        if ignore is not None:
            argv = [
                sys.executable,
                "-c",
                NO_CORE_IGNORING,
                ",".join(str(int(n)) for n in ignore),
                ",".join(str(int(n)) for n in mask),
                str(int(core_soft)),
            ] + argv
        return _launch(argv, env=e, cwd=self.dir, purpose=purpose, timeout=timeout, during=during)

    def baseline(self, member, extra_env=None):
        """G9: run one member outside the regime; it must be green."""
        env = {k: v for k, v in base_env().items() if k not in REGIME_KEYS}
        env.update(extra_env or {})
        rel = posixpath.dirname(member)
        mod = posixpath.splitext(posixpath.basename(member))[0]
        return _launch(
            [sys.executable, "-m", "unittest", "-v", mod],
            env=env,
            cwd=self.dir / rel,
            purpose="g9-baseline",
        )


# The launcher `Scratch.run(ignore=...)` puts in front of the driver: it sets RLIMIT_CORE's soft limit
# (argv[3], the hard limit kept), sets all four stop signals to SIG_DFL, so a SIG_IGN inherited from
# nohup or a background job never reaches the driver unasked, then ignores the signals in argv[1]
# (maybe none) and sets the signal mask to exactly argv[2] (maybe empty) -- whatever the pin's own
# were; it execs, so the PID `_launch` started is still the driver's.
NO_CORE_IGNORING = (
    "import os, resource, signal, sys\n"
    "resource.setrlimit(resource.RLIMIT_CORE, (int(sys.argv[3]), resource.getrlimit(resource.RLIMIT_CORE)[1]))\n"
    "for n in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT):\n"
    "    signal.signal(n, signal.SIG_DFL)\n"
    "for n in filter(None, sys.argv[1].split(',')):\n"
    "    signal.signal(int(n), signal.SIG_IGN)\n"
    "signal.pthread_sigmask(signal.SIG_SETMASK, [int(n) for n in filter(None, sys.argv[2].split(','))])\n"
    "os.execvp(sys.argv[4], sys.argv[4:])\n"
)


# ---------------------------------------------------------------------------
# Shared by the scheduling and interruption pins (tools-test PR-b, plan §6 / §4.4): the hang cap,
# the pid / mark files and the cleanup of the process groups a scratch run's members recorded.

# The one hang cap of the live-driver path (plan §6): every wait for an event the driver causes.
H = 120.0
# The cap of a mutant run whose expected failure IS a hang (SM2, SM17, SM24, SM47, SM51), so each costs H_M, not H.
H_M = 20.0

# Source for scratch members (pasted in): files written under a temporary name, then `os.replace`d,
# so a reader never sees a partial file; a wait that runs out fails as `hung: <what> after <cap> s`.
SCRATCH_HELPERS = """
import json
import os
import time

OUT = os.environ["PYSUITES_PIN_OUT"]
CAP = float(os.environ.get("PYSUITES_PIN_CAP", "%g"))


def write_atomic(name, text):
    path = os.path.join(OUT, name)
    tmp = "%%s.%%d.tmp" %% (path, os.getpid())
    with open(tmp, "w") as f:
        f.write(text)
    os.replace(tmp, path)


def record_ids(name, **extra):
    # The pin kills the recorded groups after the run (python_suites_fixtures.RecordedGroups).
    write_atomic("ids-%%s.json" %% name, json.dumps(dict(extra, pid=os.getpid(), pgid=os.getpgrp())))


def wait_for(name, cap, what):
    path = os.path.join(OUT, name)
    end = time.monotonic() + cap
    while not os.path.exists(path):
        if time.monotonic() > end:
            raise AssertionError("hung: %%s after %%g s" %% (what, cap))
        time.sleep(0.05)
""" % H


def wait_until(pred, cap, what):
    """Wait for `pred()`; running out of `cap` is `AssertionError("hung: <what> after <cap> s")`."""
    end = time.monotonic() + cap
    while not pred():
        if time.monotonic() > end:
            raise AssertionError("hung: %s after %g s" % (what, cap))
        time.sleep(0.05)


def gone(pid):
    """Is process `pid` gone? PermissionError reads as gone here: a scratch member's pid that now
    names a process this user may not signal was reused after ours ended."""
    try:
        os.kill(pid, 0)
    except (ProcessLookupError, PermissionError):
        return True
    return False


def read_json(out, filename):
    with open(os.path.join(str(out), filename)) as f:
        return json.load(f)


def read_ids(out, name):
    """The ids a scratch member recorded with `record_ids(name)` (after it has written them)."""
    return read_json(out, "ids-%s.json" % name)


class RecordedGroups:
    """The process groups the members of one scratch run recorded (`ids-*.json` under `out`).

    `run` is one scratch run of the scene; `prune` (after every run returns) forgets the groups that
    no longer exist, so an ID kept is one still alive, which the system does not reuse; `kill` (on
    leaving `DriverCase.recorded`, assert failures included) sends SIGKILL to every group kept. Only recorded IDs are signalled -- never a
    name pattern -- and never this process's own group. An orphan left after the SIGKILL is
    reaped by init."""

    def __init__(self, out):
        self.out = str(out)
        self.pgids = set()
        self.pids = set()  # the members' own PIDs and their children's, for the crash-report check
        self.read = set()  # the ids files already recorded: a group `prune` dropped never comes back

    def record(self):
        for name in sorted(set(os.listdir(self.out)) - self.read):
            if name.startswith("ids-") and name.endswith(".json"):
                try:
                    ids = read_json(self.out, name)
                    g = ids.get("pgid")
                except (OSError, ValueError, AttributeError):
                    continue
                self.read.add(name)
                self.pids.update(p for p in [ids.get("pid")] + list(ids.get("children", [])) if isinstance(p, int))
                if isinstance(g, int) and g > 1 and g != os.getpgrp():
                    self.pgids.add(g)

    def run(self, scratch, extra_env, cap=H, **kw):
        """`scratch.run` with `_launch`'s cap = `cap` (its timeout is reported as the hang it is),
        pruning the members' recorded groups after it returns."""
        try:
            return scratch.run(extra_env, timeout=cap, **kw)
        except subprocess.TimeoutExpired:
            raise AssertionError("hung: scratch run after %g s" % cap) from None
        finally:
            self.prune()

    def prune(self):
        self.record()
        for g in sorted(self.pgids):
            try:
                os.killpg(g, 0)
            except (ProcessLookupError, PermissionError):
                self.pgids.discard(g)

    def kill(self):
        for g in sorted(self.pgids):
            try:
                os.killpg(g, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
        self.pgids.clear()


# The driver's verdict-line prefixes (G7 in the regime pins, Q21 in the member pins).
G7_VERDICT_PREFIXES = ("python-suites: test ", "python-suites: FAIL ", "python-suites: ok ", "python-suites: RED")


def fail_lines(out):
    return [l for l in out.splitlines() if l.startswith("python-suites: FAIL")]


class DriverCase:
    """Mixin: combine as `class X(DriverCase, unittest.TestCase)`. It has no
    TestCase base (complement check (a)), so the `assert*` / `addCleanup` calls
    below resolve only on the combined class: the one attribute-access rule is
    switched off for this file (see the pyright comment at the top)."""

    maxDiff = None

    def scratch(self, files):
        return Scratch(self, files)

    def tmpdir(self, prefix):
        """A fresh directory, removed when the test ends."""
        d = Path(tempfile.mkdtemp(prefix=prefix))
        self.addCleanup(shutil.rmtree, str(d), True)
        return d

    @staticmethod
    def pythonpath_after(d):
        """PYTHONPATH with `d` appended after any inherited entries (the contract's one allowed change)."""
        inherited = os.environ.get("PYTHONPATH")
        return (inherited + os.pathsep if inherited else "") + str(d)

    def assertGreen(self, result):
        code, out = result
        self.assertEqual(code, 0, out)
        self.assertIn("python-suites: GREEN", out, out)
        self.assertEqual(fail_lines(out), [], out)

    def assertRed(self, result, *names):
        code, out = result
        self.assertNotEqual(code, 0, out)
        fl = fail_lines(out)
        for n in names:
            self.assertTrue(any(n in l for l in fl), "%r not named in FAIL lines:\n%s" % (n, out))
        return out

    def assertNotNamed(self, out, *names):
        fl = fail_lines(out)
        for n in names:
            self.assertFalse(any(n in l for l in fl), "%r wrongly named:\n%s" % (n, out))

    @contextlib.contextmanager
    def mutant(self, mid):
        """`Scratch` runs source mutant `mid` (SM_MUTANTS) inside the block, the live driver after it."""
        texts = mutated_texts(mid)
        self.overrides = texts
        try:
            yield
        finally:
            self.overrides = None

    def assertMutantKilled(self, mid, *scenes, reason=None):
        """Each scene (a pin's body, green on the live driver) must be red on source mutant `mid`. With
        `reason`, the failure must also be that one: its message contains `reason`, a mark the scene
        builds (`hung: <wait> after` for a hang, `(d1) ...` and the like), so another red does not count."""
        with self.mutant(mid):
            for scene in scenes:
                with self.assertRaises(AssertionError, msg="%s survived %s" % (mid, scene.__name__)) as cm:
                    scene()
                if reason is not None:
                    self.assertIn(reason, str(cm.exception), "%s: red, but not for %r" % (mid, reason))

    @contextlib.contextmanager
    def recorded(self, prefix):
        """One scheduling / interruption scene run: a `RecordedGroups` over a fresh directory (its
        `out`, the members' PYSUITES_PIN_OUT), whose groups are killed on leaving the block."""
        groups = RecordedGroups(self.tmpdir(prefix))
        try:
            yield groups
        finally:
            groups.kill()

    def assertBaselineGreen(self, scratch, member, extra_env=None):
        code, out = scratch.baseline(member, extra_env)
        self.assertEqual(code, 0, "baseline (unguarded) run of %s is not green:\n%s" % (member, out))
        self.assertNotIn("skipped", out, out)


PASSING = """
import unittest


class T(unittest.TestCase):
    def test_passes(self):
        self.assertTrue(True)
"""


# ---------------------------------------------------------------------------
# Source mutants of the driver (tools-test PR-a and PR-b, their plans' §6.3): id -> ((find, replace), ...).
# Every find occurs exactly once in the live scripts/python_suites_driver.py and
# scripts/python-suites.sh together (`mutated_texts` asserts it: a stale row is red); the bash
# part's mutant (SM13) is a row of the same table.
# Each id is killed by pins in one of the pin files, which pick theirs from this one table.
# The table is closed: its ids are exactly those the pin files' kill tests name
# (test_python_suites_member.py).

SM_MUTANTS = {
    # one interpreter per root again: the loader first runs the root's earlier members in-process
    "SM1": (
        (
            "    os.chdir(root)\n    # Loaded from its PATH",
            "    os.chdir(root)\n"
            "    for _f in sorted(os.listdir(rootdir)):\n"
            "        _p = posixpath.join(rdir, _f)\n"
            "        if _f.startswith('test_') and _f.endswith('.py') and _p < member:\n"
            "            _s = importlib.util.spec_from_file_location('prior_' + _f[:-3], os.path.join(root, _p))\n"
            "            _m = importlib.util.module_from_spec(_s)\n"
            "            _s.loader.exec_module(_m)\n"
            "            unittest.TestLoader().loadTestsFromModule(_m).run(unittest.TestResult())\n"
            "    # Loaded from its PATH",
        ),
    ),
    # J is ignored: one member at a time
    "SM2": (("len(live) < jobs", "len(live) < 1"),),
    # no bound: every member at once
    "SM3": (("len(live) < jobs", "len(live) < len(order)"),),
    # blocks are released in the order members finish
    "SM4": (
        (
            "            while rel in done:\n                release(rel)\n                rel += 1\n",
            "            rel = getattr(collect, 'n', 0)\n",
        ),
        (
            "                del live[k]\n",
            "                del live[k]\n                release(k)\n                collect.n = getattr(collect, 'n', 0) + 1\n",
        ),
    ),
    # a member's output is streamed, not held as a block
    "SM5": (("stdout=f, stderr=subprocess.STDOUT,", "stdout=None, stderr=None,"),),
    # XDG_CACHE_HOME shared by the members of a root
    "SM6": (
        (
            '        cache_dir = member_file(k, "xdg-cache")\n        os.mkdir(cache_dir)\n',
            '        cache_dir = os.path.join(tmp, "xdg-cache-" + rdir.replace("/", "_"))\n'
            "        os.makedirs(cache_dir, exist_ok=True)\n",
        ),
    ),
    # the proxy port is released as soon as it is read (the old closed_local_port)
    "SM7": (("        port = holder.getsockname()[1]\n", "        port = holder.getsockname()[1]\n        holder.close()\n"),),
    # the loader gets the driver's environment, not the member's regime
    "SM8": (("env = regime_env(base, guard_dir, port, cache_dir)", "env = dict(os.environ)"),),
    # the driver leaves without stopping or reaping its loaders (on a stop signal too)
    "SM9": (("        stop_loaders(loaders)  # at every ending", "        pass  # at every ending"),),
    # PYSUITES_JOBS reaches the loaders
    "SM10": (("    base.pop(JOBS_VAR, None)  # the driver's alone (header step 4)\n", ""),),
    # a bad PYSUITES_JOBS silently falls back to the default
    "SM11": (('        return None, "%s=%r is not a positive decimal integer of at most six digits" % (JOBS_VAR, raw)\n', "        raw = None\n"),),
    # a member is imported by its name, not loaded from its path
    "SM12": (
        (
            "        spec = importlib.util.spec_from_file_location(modname, path)\n"
            "        mod = importlib.util.module_from_spec(spec)\n"
            "        sys.modules[modname] = mod\n"
            "        spec.loader.exec_module(mod)\n",
            "        mod = importlib.import_module(posixpath.splitext(posixpath.basename(member))[0])\n"
            "        sys.modules[modname] = mod\n",
        ),
    ),
    # the shell runs the driver as its child again (no `exec`): the PID the caller started is the shell's
    "SM13": (
        (
            'exec python3 -I "$root/scripts/python_suites_driver.py" run',
            'python3 -I "$root/scripts/python_suites_driver.py" run',
        ),
    ),
    # a loader that ends without a result ends the run: no later member is started or reported
    "SM14": (
        (
            "                release(rel)\n                rel += 1\n",
            "                seen = len(failures)\n"
            "                release(rel)\n"
            "                no_result = len(failures) > seen and failures[-1].endswith((\"without a result\", \"from the loader\"))\n"
            "                rel = len(order) if no_result else rel + 1\n",
        ),
    ),
    # the verdict lines are held back and come after every member
    "SM15": (
        ("        say(verdict)\n", "        late.append(verdict)\n"),
        ("    total = 0\n    started = time.monotonic()\n", "    total = 0\n    started = time.monotonic()\n    late = []\n"),
        ("    if failures:\n        for f in failures:", "    for v in late:\n        say(v)\n    if failures:\n        for f in failures:"),
    ),
    # on a stop signal the directory goes before the loaders are stopped
    "SM16": (("        stop_loaders(loaders)  #", "        shutil.rmtree(tmp, ignore_errors=True)\n        stop_loaders(loaders)  #"),),
    # no SIGKILL after the grace
    "SM17": (("    kill_loaders(loaders)  # SIGKILL after the grace\n", "    for proc in loaders:\n        proc.wait()\n"),),
    # a member still running at the stop is named without its output so far
    "SM18": (("                block(k)  # its output so far\n", "                pass\n"),),
    # the held socket sets SO_REUSEADDR
    "SM19": (
        (
            '        s.bind(("127.0.0.1", 0))\n',
            "        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)\n" '        s.bind(("127.0.0.1", 0))\n',
        ),
    ),
    # the held socket listens
    "SM20": (("    return s\n", "    s.listen(1)\n    return s\n"),),
    # the loader does not check that the guard's entries are still in place
    "SM21": (("        if getattr(owner, name, None) is not value:\n", "        if False:\n"),),
    "SM22": (("    if not table:\n", "    if False:\n"),),
    # SIGQUIT is not a stop signal: neither blocked nor attended (PR-b, PM 1644)
    "SM23": (
        (
            "STOP_SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT)",
            "STOP_SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)",
        ),
    ),
    # the stop steps signal only the live loaders' groups, not a finished loader's (PR-b, PM 1645)
    "SM24": (
        (
            "        if proc.returncode is None:\n            _signal_group(proc.pid, signal.SIGINT)",
            "        if _exit_status(proc) is None:\n            _signal_group(proc.pid, signal.SIGINT)",
        ),
        (
            "        if proc.returncode is None:\n            _signal_group(proc.pid, signal.SIGKILL)",
            "        if _exit_status(proc) is None:\n            _signal_group(proc.pid, signal.SIGKILL)",
        ),
    ),
    # a stop signal inherited as ignored is blocked and answered anyway (HELD is all four)
    "SM25": (
        (
            "    HELD = frozenset(s for s in STOP_SIGNALS if signal.getsignal(s) is not signal.SIG_IGN)\n",
            "    HELD = frozenset(STOP_SIGNALS)\n",
        ),
    ),
    # 3(b) does not leave the driver's own file out of its population
    "SM26": (('        if path != "scripts/python_suites_driver.py" and is_self_test_entry_point(tree)', "        if is_self_test_entry_point(tree)"),),
    # the ending does not re-send the first stop signal: it exits 128 + N (PR-b, PM 1650 (1))
    "SM28": (("        os.kill(os.getpid(), first)\n", "        pass\n"),),
    # the shell makes the run's directory before `exec` again (PR-b, PM 1650 (3))
    "SM32": (('rm -f "$pin_err"\n', 'mktemp -d "${TMPDIR:-/tmp}/python-suites.XXXXXX" >/dev/null\nrm -f "$pin_err"\n'),),
    # a failed copy of the guard does not stop the run (fail open; PR-b, PM condition (a))
    "SM35": (("        if failure is not None:\n", "        if failure is not None and False:\n"),),
    # a failed copy exits 1 without removing the directory it made (PR-b, PM condition (a))
    "SM36": (
        (
            '            print("%s FAIL %s" % (PREFIX, failure), file=sys.stderr, flush=True)\n',
            '            print("%s FAIL %s" % (PREFIX, failure), file=sys.stderr, flush=True)\n            tmp = None\n',
        ),
    ),
    # the ending leaves core files on (its step 1 dropped)
    "SM37": (("    resource.setrlimit(resource.RLIMIT_CORE, (0, resource.getrlimit(resource.RLIMIT_CORE)[1]))\n", "    pass\n"),),
    # a loader starts with the driver's mask (HELD blocked), not the one the driver was started with
    "SM38": (("                preexec_fn=_restore_mask,\n", ""),),
    # with no stop signal taken, the ending does not unblock: one still pending is never answered
    "SM39": (("{first} if first is not None else HELD)", "{first} if first is not None else ())"),),
    # with a stop signal taken, the ending unblocks every HELD one, not that one alone
    "SM42": (("{first} if first is not None else HELD)", "HELD)"),),
    # the grace is never cut short: a second stop signal taken does not end it (PR-b draft 4.12)
    "SM47": (("        if Stops.count >= 2:\n            break\n", ""),),
    # the grace is cut on a count above the one at its start, not on two taken in all (6e02fed9's form)
    "SM48": (
        (
            "    deadline = time.monotonic() + GRACE\n    while time.monotonic() < deadline:\n        attend()\n        if Stops.count >= 2:\n",
            "    deadline = time.monotonic() + GRACE\n    seen = Stops.count\n    while time.monotonic() < deadline:\n        attend()\n        if Stops.count > seen:\n",
        ),
    ),
    # the loader leaves an inherited ignored SIGINT ignored: no KeyboardInterrupt reaches its member
    "SM49": (("    signal.signal(signal.SIGINT, signal.default_int_handler)\n", ""),),
    # after KeyboardInterrupt the loader does not run the current test's cleanups
    "SM50": (("            r.current.doCleanups()\n", "            pass\n"),),
    # the SIGKILL after the grace reaches only the live loaders' groups, not a finished loader's
    "SM51": (
        (
            "        if proc.returncode is None:\n            _signal_group(proc.pid, signal.SIGKILL)",
            "        if _exit_status(proc) is None:\n            _signal_group(proc.pid, signal.SIGKILL)",
        ),
    ),
    # the stop steps' SIGINT goes to the loader's PID, not to its process group
    "SM52": (("            _signal_group(proc.pid, signal.SIGINT)\n", "            os.kill(proc.pid, signal.SIGINT)\n"),),
}


def mutated_texts(mid):
    """{path: text} of the files mutant `mid` changes (DRIVER_PY, DRIVER), the others left out;
    each find must occur exactly once in the two live files together."""
    text = {path: path.read_text(encoding="utf-8") for path in (DRIVER_PY, DRIVER)}
    touched = set()
    for find, replace in SM_MUTANTS[mid]:
        hits = [path for path in text if find in text[path]]
        if len(hits) != 1 or text[hits[0]].count(find) != 1:
            raise AssertionError(
                "stale row %s: its find text must occur exactly once in %s and %s" % (mid, DRIVER_PY.name, DRIVER.name)
            )
        text[hits[0]] = text[hits[0]].replace(find, replace)
        touched.add(hits[0])
    return {path: text[path] for path in touched}
