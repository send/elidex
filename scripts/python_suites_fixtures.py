"""Shared fixtures for the python-suites pins (slice A-iii, memo §6).

Imported by the four pin files (`test_python_suites_{driver,regime,member,ci}.py`).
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
import os
import posixpath
import shutil
import subprocess
import sys
import tempfile
import textwrap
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


def _launch(argv, *, env, purpose, cwd=None, timeout=LAUNCH_TIMEOUT):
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
        stdout, _ = proc.communicate(timeout=timeout)
    except BaseException:
        try:
            os.killpg(proc.pid, 9)
        except OSError:
            pass
        proc.communicate()
        raise
    return proc.returncode, stdout.decode("utf-8", "replace")


# ---------------------------------------------------------------------------
# Scratch repositories.


class Scratch:
    def __init__(self, case, files):
        self.dir = case.tmpdir("python-suites-pin-")
        (self.dir / "scripts").mkdir()
        # A source mutant (the SM tests) sets `case.driver_override` to the mutated text of
        # scripts/python_suites_driver.py; scripts/python-suites.sh is always the live one.
        shutil.copy(str(DRIVER), str(self.dir / "scripts" / "python-suites.sh"))
        override = getattr(case, "driver_override", None)
        if override is None:
            shutil.copy(str(DRIVER_PY), str(self.dir / DRIVER_PY.relative_to(REPO)))
        else:
            (self.dir / DRIVER_PY.relative_to(REPO)).write_text(override, encoding="utf-8")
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

    def run(self, extra_env=None, purpose="driver"):
        e = base_env()
        e.update(extra_env or {})
        return _launch(
            ["bash", self.dir / "scripts" / "python-suites.sh"],
            env=e,
            cwd=self.dir,
            purpose=purpose,
        )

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
        self.driver_override = mutated_driver(mid)
        try:
            yield
        finally:
            self.driver_override = None

    def assertMutantKilled(self, mid, *scenes):
        """Each scene (a pin's body, green on the live driver) must be red on source mutant `mid`."""
        with self.mutant(mid):
            for scene in scenes:
                with self.assertRaises(AssertionError, msg="%s survived %s" % (mid, scene.__name__)):
                    scene()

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
# Source mutants of the member-interpreter driver (PR-a, memo §6.3): id -> ((find, replace), ...).
# Every find occurs exactly once in the live scripts/python_suites_driver.py (`mutated_driver` asserts
# it: a stale row is red).
# Each id is killed by pins in one of the pin files, which pick theirs from this one table.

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
    # XDG_CACHE_HOME shared by the members of a root
    "SM6": (
        (
            '                cache_dir = os.path.join(tmp, "xdg-cache-%d" % k)\n                os.mkdir(cache_dir)\n',
            '                cache_dir = os.path.join(tmp, "xdg-cache-" + rdir.replace("/", "_"))\n'
            "                os.makedirs(cache_dir, exist_ok=True)\n",
        ),
    ),
    # the proxy port is released as soon as it is read (the old closed_local_port)
    "SM7": (("        port = holder.getsockname()[1]\n", "        port = holder.getsockname()[1]\n        holder.close()\n"),),
    # the loader gets the driver's environment, not the member's regime
    "SM8": (("env = regime_env(os.environ, guard_dir, port, cache_dir)", "env = dict(os.environ)"),),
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
    # a loader that ends without a result stops the rest of the root
    "SM14": (("                say(verdict)\n", "                say(verdict)\n                if result is None:\n                    break\n"),),
    # the verdict lines come after every member
    "SM15": (
        ("                say(verdict)\n", "                late.append(verdict)\n"),
        ("    started = time.monotonic()\n", "    started = time.monotonic()\n    late = []\n"),
        ("    if failures:\n        for f in failures:", "    for v in late:\n        say(v)\n    if failures:\n        for f in failures:"),
    ),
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
    # 3(b) does not leave the driver's own file out of its population
    "SM26": (('        if path != "scripts/python_suites_driver.py" and is_self_test_entry_point(tree)', "        if is_self_test_entry_point(tree)"),),
}


def mutated_driver(mid):
    """The live scripts/python_suites_driver.py text with mutant `mid` applied; each find must occur exactly once."""
    text = DRIVER_PY.read_text(encoding="utf-8")
    for find, replace in SM_MUTANTS[mid]:
        if text.count(find) != 1:
            raise AssertionError("stale row %s: its find text must occur exactly once in %s" % (mid, DRIVER_PY.name))
        text = text.replace(find, replace)
    return text
