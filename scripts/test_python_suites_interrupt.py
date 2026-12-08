"""Interruption pins for scripts/python-suites.sh (tools-test PR-b, plan
docs/plans/2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md, §6.2 / §6.3).

Q19 (an interrupted run leaves no loader behind: every loader's group is stopped and reaped,
finished members are reported, unfinished ones are named, and the driver ends by the first stop
signal), Q22 (the driver owns the temporary directory: the caller's PID is the driver's after
`exec`, the directory exists while a loader runs and is gone once the driver has ended --
interrupted, green or red), Q25 (the four stop signals, one per Q19 path; a stop signal inherited as
ignored is neither blocked nor answered), Q26 (a finished loader's group is stopped too), Q27 (a
stop signal before the driver's block leaves nothing behind), Q29 (a loader runs with the mask the
driver was started with), Q30 (a stop signal that arrives once the ending has begun still ends the
run by that signal; with one taken, the driver always ends by it) and the source mutants SM9 / SM13
/ SM16 / SM17 / SM18 / SM23 / SM24 / SM25 / SM28 / SM32 / SM37 / SM38 / SM39 / SM42 (the table is
`python_suites_fixtures.SM_MUTANTS`). Q22, Q25, Q26, Q29 and Q30's second half assert on Q19's runs
and on Q22's green and red runs (one tree, not paid twice).

Time: only events and order are asserted, every wait for an event the driver causes is capped at H,
and a cap that runs out is `hung: <wait> after <cap> s`. The one exception (plan §6, MIN-1): Q19 (3)
/ Q22 (2) need `b`'s SIGINT handler to run within the driver's grace -- it writes its mark first,
before anything else, so a miss is red naming Q19 (3). A member waiting for a mark that never comes
caps itself at twice the scene's cap, and so does the child that ignores SIGINT; SM17's and SM24's
runs, whose expected failure is a hang, use H_M. The recorded groups are killed after every scene
run, and each scene's scratch driver makes its temporary directory under the test's own (TMPDIR),
so one a killed driver leaves behind goes with the test. An assert that fails before the first
signal is sent ends the scratch run at once with SIGKILL (`before_signals`, plan §4.4).

No crash report (plan §6): no process here is sent a core-writing signal at its default action.
The one SIGQUIT (path (iv)) goes to a driver whose block of it the pin has read first, from the
fault injection (d1); the ending's re-send there is replaced by (d2), which writes its mark and
`os._exit`s. The fault injections apply to the scratch copy of the driver only. On macOS the module
checks afterwards that no new report under ~/Library/Logs/DiagnosticReports names a pin PID (r1).
"""

from __future__ import annotations

import contextlib
import json
import os
import resource
import signal
import sys
import time
import unittest
from pathlib import Path

from python_suites_fixtures import (
    DRIVER_PY,
    H,
    H_M,
    PASSING,
    SCRATCH_HELPERS,
    DriverCase,
    before_signals,
    gone,
    read_ids,
    wait_until,
)

Q19_PRELUDE = SCRATCH_HELPERS + """
import signal
import subprocess
import sys
import unittest

# The run's temporary directory: the parent of the guard's directory, PYTHONPATH's first entry.
REGIME_TMP = os.path.dirname(os.environ["PYTHONPATH"].split(os.pathsep)[0])


def mask():
    return sorted(int(s) for s in signal.pthread_sigmask(signal.SIG_BLOCK, []))
"""

# Q26: a member that leaves a child in its own group (no new session, not waited for) and ends green.
# The child records its ids, then waits for a mark that never comes (twice the cap).
LEAVES_A_CHILD = Q19_PRELUDE + """
LEFT = (
    "import json, os, sys, time\\n"
    "p = os.path.join(sys.argv[1], 'ids-%s.json' % sys.argv[2])\\n"
    "t = '%s.%d.tmp' % (p, os.getpid())\\n"
    "with open(t, 'w') as f:\\n"
    "    f.write(json.dumps({'pid': os.getpid(), 'pgid': os.getpgrp()}))\\n"
    "os.replace(t, p)\\n"
    "time.sleep(float(sys.argv[3]))  # python_suites_pin_child\\n"
)


def leave_a_child(name):
    subprocess.Popen([sys.executable, "-c", LEFT, OUT, name, str(2 * CAP)])
    wait_for("ids-%s.json" % name, CAP, "%s's child records its ids" % name)
"""

Q19_A = LEAVES_A_CHILD + """
class A(unittest.TestCase):
    def test_a(self):
        leave_a_child("a-child")
"""

# b: its own SIGINT handler (the mark first), one child, on path (ii) also a child that ignores
# SIGINT; after KeyboardInterrupt it waits for its children, so on path (ii) only the driver's
# SIGKILL to the group ends it.
Q19_B = Q19_PRELUDE + """
CHILD = "import sys, time; time.sleep(float(sys.argv[1]))  # python_suites_pin_child"
IGNORING = (
    "import signal, sys, time; signal.signal(signal.SIGINT, signal.SIG_IGN); "
    "print('ready', flush=True); time.sleep(float(sys.argv[1]))  # python_suites_pin_child"
)


class B(unittest.TestCase):
    def test_b(self):
        def on_sigint(signum, frame):
            write_atomic("b-sigint", json.dumps({"tmp_existed": os.path.isdir(REGIME_TMP)}))
            raise KeyboardInterrupt

        signal.signal(signal.SIGINT, on_sigint)
        children = [subprocess.Popen([sys.executable, "-c", CHILD, str(2 * CAP)])]
        if os.environ.get("PYSUITES_PIN_IGNORING_CHILD"):
            ignoring = subprocess.Popen([sys.executable, "-c", IGNORING, str(2 * CAP)], stdout=subprocess.PIPE)
            ignoring.stdout.readline()  # SIGINT is ignored from here on
            children.append(ignoring)
        try:
            # The line first: the pin signals once the ids are written, and ORDER needs the line.
            # Inside the try, so a SIGINT between here and the wait still waits for the children.
            print("q19 b: running", flush=True)
            record_ids("b", ppid=os.getppid(), tmp=REGIME_TMP, children=[c.pid for c in children], mask=mask())
            wait_for("never", 2 * CAP, "b waits for a mark that never comes")
        except KeyboardInterrupt:
            for c in children:
                c.wait()
            raise
"""

Q19_C = Q19_PRELUDE + """
class C(unittest.TestCase):
    def test_c(self):
        print("q19 c: running", flush=True)  # before the ids, as in b
        record_ids("c", tmp=REGIME_TMP, mask=mask())
        wait_for("never", 2 * CAP, "c waits for a mark that never comes")
"""

Q19_D = PASSING

# Q22's green and red runs: one member that records the run's directory and leaves a child (Q26).
Q22_GREEN = LEAVES_A_CHILD + """
class G(unittest.TestCase):
    def test_records(self):
        record_ids("g", tmp=REGIME_TMP)
        leave_a_child("g-child")
"""

Q22_RED = Q22_GREEN + """
    def test_fails(self):
        self.fail("planted")
"""

# path -> (the signals sent, in order; how; the signals the driver starts with ignored; b starts the
# SIGINT-ignoring child; the stop signal that ends the driver; the mask the driver starts with;
# RLIMIT_CORE's soft limit it starts with). Q25: one stop signal per path. On (iv) the driver
# inherits SIGINT and SIGHUP as ignored, so it blocks neither: the SIGHUP sent first is discarded and
# SIGQUIT is the first stop signal. Q29: on (i) the driver starts with SIGUSR1 blocked, which its
# loaders must get back. (iv) starts with the soft core limit 1, so (d1)'s non-zero and (d2)'s 0 show
# the driver's own step 1.
PATHS = {
    "i": ((signal.SIGINT,), "group", (), False, signal.SIGINT, (signal.SIGUSR1,), 0),
    "ii": ((signal.SIGTERM,), "pid", (), True, signal.SIGTERM, (), 0),
    "iii": ((signal.SIGHUP,), "pid", (), False, signal.SIGHUP, (), 0),
    "iv": ((signal.SIGHUP, signal.SIGQUIT), "pid", (signal.SIGINT, signal.SIGHUP), False, signal.SIGQUIT, (), 1),
}

# Written out by hand on purpose: an expectation independent of the implementation (the header's INTERRUPTION), not read from DRV.
STOP_SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT)  # header INTERRUPTION

ORDER = (
    "python-suites: ok   q19/test_a.py: 1 test(s) passed",
    "q19 b: running",
    "python-suites: FAIL q19/test_b.py: interrupted (still running)",
    "q19 c: running",
    "python-suites: FAIL q19/test_c.py: interrupted (still running)",
    "python-suites: FAIL q19/test_d.py: interrupted (not started)",
)

# ---------------------------------------------------------------------------
# Fault injections into the scratch copy of the driver (plan §6, §6.2): each find occurs exactly once
# in the tracked driver (asserted), and the tracked file gets no test-only branch.

# The mark (d1) / (d2) write, one statement run with the driver's own `signal` and STOP_SIGNALS: the
# four stop signals' dispositions, the blocked set, RLIMIT_CORE's soft limit and the stop signal N.
MARK = """
import json, os, resource
p = os.path.join(os.environ["PYSUITES_PIN_OUT"], NAME + ".json")
disp = {}
for s in STOP_SIGNALS:
    h = signal.getsignal(s)
    disp[str(int(s))] = "SIG_IGN" if h is signal.SIG_IGN else "SIG_DFL" if h is signal.SIG_DFL else "other"
m = {"n": N, "soft": resource.getrlimit(resource.RLIMIT_CORE)[0], "disp": disp,
     "blocked": sorted(int(s) for s in signal.pthread_sigmask(signal.SIG_BLOCK, []))}
with open(p + ".tmp", "w") as f:
    f.write(json.dumps(m))
os.replace(p + ".tmp", p)
"""


def mark_statement(indent, name, n):
    return "%sexec(%r, {'signal': signal, 'STOP_SIGNALS': STOP_SIGNALS, 'NAME': %r, 'N': %s})\n" % (indent, MARK, name, n)


# The setting's statement 2 (the SIGINT disposition), after which (d1) writes its mark.
SETTING_2 = "        signal.signal(signal.SIGINT, signal.SIG_DFL)\n"
D1 = (SETTING_2, SETTING_2 + mark_statement("    ", "d1", "None"))
# The ending's re-send (step 2): (d2) writes its mark and exits 128 + N there instead.
RESEND = "        os.kill(os.getpid(), first)\n"
D2 = (RESEND, mark_statement("        ", "d2", "int(first)") + "        os._exit(128 + first)\n")
# The setting's statement 1b (the block): Q27 sends SIGTERM to the driver itself just before it.
BLOCK = "    INHERITED_MASK = signal.pthread_sigmask(signal.SIG_BLOCK, HELD)\n"
Q27_TERM = (BLOCK, "    signal.raise_signal(signal.SIGTERM)\n" + BLOCK)
# The ending's step 1: Q30 sends a stop signal to the driver itself just before it.
STEP_1 = "    resource.setrlimit(resource.RLIMIT_CORE, (0, resource.getrlimit(resource.RLIMIT_CORE)[1]))\n"


def before_step_1(sig):
    return (STEP_1, "    os.kill(os.getpid(), signal.%s)\n" % sig.name + STEP_1)


# ---------------------------------------------------------------------------
# (r1) No crash report names a pin PID (macOS). The PIDs this module started or read from its scratch
# members' ids files, and this process.

PIN_PIDS = {os.getpid()}
REPORTS = Path.home() / "Library" / "Logs" / "DiagnosticReports"
# `bug_type`s of reports that are not crashes and may carry no `pid` in their body: only these may be
# set aside as not the pin's for want of a pid. 298 (a jetsam event) is the one seen on the pin's
# machine with no pid (2026-12-08); 211 (analytics) and 288 (a stackshot) are the other non-crash
# kinds. Any other type without a pid is unreadable, hence red.
NO_PID_TYPES = ("211", "288", "298")


def ips_verdict(text, pids):
    """'pin', 'other' or 'unreadable' for one report: a header line of JSON, then a JSON body. A pin
    PID as its `pid` or `parentPid` is the pin's whatever its type (first); a report without a
    `pid` is another's only when its type is a non-crash one (NO_PID_TYPES)."""
    head, _, body = text.partition("\n")
    try:
        header, fields = json.loads(head), json.loads(body)
    except ValueError:
        return "unreadable"
    if not isinstance(header, dict) or not isinstance(fields, dict) or "bug_type" not in header:
        return "unreadable"
    if fields.get("pid") in pids or fields.get("parentPid") in pids:
        return "pin"
    if "pid" in fields:
        return "other"
    return "other" if str(header["bug_type"]) in NO_PID_TYPES else "unreadable"


def reports():
    return {p.name for p in REPORTS.glob("*.ips")} if REPORTS.is_dir() else set()


_reports_before = set()


def setUpModule():
    global _reports_before
    if sys.platform == "darwin":
        _reports_before = reports()


def tearDownModule():
    if sys.platform != "darwin":
        return
    bad = []
    for name in sorted(reports() - _reports_before):
        end = time.monotonic() + 2.0  # a report may still be being written: re-read every 0.2 s
        while True:
            try:
                verdict = ips_verdict((REPORTS / name).read_text(encoding="utf-8", errors="replace"), PIN_PIDS)
            except OSError:
                verdict = "unreadable"
            if verdict != "unreadable" or time.monotonic() > end:
                break
            time.sleep(0.2)
        if verdict != "other":
            bad.append("%s (%s)" % (name, verdict))
    if bad:
        raise AssertionError("(r1) new crash report(s) of a pin process or unreadable: %s" % ", ".join(bad))


def remember_pids(out):
    """Every PID the scene's scratch members recorded (their own and their children's), for (r1)."""
    for name in os.listdir(out):
        if name.startswith("ids-") and name.endswith(".json"):
            try:
                with open(os.path.join(out, name)) as f:
                    ids = json.load(f)
            except (OSError, ValueError):
                continue
            PIN_PIDS.update(p for p in [ids.get("pid")] + list(ids.get("children", [])) if isinstance(p, int))


class TestInterruptionPins(DriverCase, unittest.TestCase):
    def scene_env(self, out, cap):
        """The members' out directory and cap, and TMPDIR under the test's own directory (outside
        the scratch work tree): a driver killed before its cleanup leaves its directory there."""
        return {"PYSUITES_PIN_OUT": out, "PYSUITES_PIN_CAP": str(cap), "TMPDIR": str(self.tmpdir("python-suites-pin-tmp-"))}

    @contextlib.contextmanager
    def injected(self, *pairs):
        """`Scratch` copies the driver (a mutant's text, if one is active) with the fault injections
        `pairs` ((find, replace), each find exactly once in the tracked driver and in that text)."""
        tracked = DRIVER_PY.read_text(encoding="utf-8")
        before = self.overrides if hasattr(self, "overrides") else None
        text = (before or {}).get(DRIVER_PY, tracked)
        for find, replace in pairs:
            self.assertEqual(tracked.count(find), 1, "fault injection: %r is not once in the tracked driver" % find)
            self.assertEqual(text.count(find), 1, "fault injection: %r is not once in the driver run" % find)
            text = text.replace(find, replace)
        self.overrides = {**(before or {}), DRIVER_PY: text}
        try:
            yield
        finally:
            self.overrides = before

    def assertChildGone(self, out, name, cap):
        """Q26: the child member `name`'s loader left in its group is gone once the driver has ended
        (stopped with the group, then reaped by init)."""
        pid = read_ids(out, name)["pid"]
        wait_until(lambda: gone(pid), cap, "leftover child")

    def read_mark(self, out, name):
        path = os.path.join(out, name + ".json")
        self.assertTrue(os.path.exists(path), "(%s) the driver wrote no mark" % name)
        with open(path) as f:
            return json.load(f)

    def assertD1(self, d1):
        """Path (iv), before any signal: the block is SIGTERM and SIGQUIT exactly (the inherited
        ignored SIGINT and SIGHUP are not blocked), the dispositions are as inherited, and the soft
        core limit is the launcher's non-zero one."""
        blocked = set(d1["blocked"])
        self.assertIn(int(signal.SIGQUIT), blocked, "(d1) SIGQUIT is not blocked: %r" % d1)
        self.assertNotIn(int(signal.SIGHUP), blocked, "(d1) SIGHUP is blocked though inherited as ignored: %r" % d1)
        self.assertNotIn(int(signal.SIGINT), blocked, "(d1) SIGINT is blocked though inherited as ignored: %r" % d1)
        self.assertEqual(blocked, {int(signal.SIGTERM), int(signal.SIGQUIT)}, "(d1) blocked set: %r" % d1)
        self.assertEqual(d1["disp"], self.inherited_dispositions(), "(d1) dispositions: %r" % d1)
        self.assertNotEqual(d1["soft"], 0, "(d1) RLIMIT_CORE soft is 0 at start: %r" % d1)

    @staticmethod
    def inherited_dispositions():
        ign = (signal.SIGINT, signal.SIGHUP)
        return {str(int(s)): "SIG_IGN" if s in ign else "SIG_DFL" for s in STOP_SIGNALS}

    def assertD2(self, d2):
        """Path (iv), at the ending's re-send: N is SIGQUIT, step 1 has set the soft core limit to 0,
        the dispositions are untouched and SIGQUIT is still blocked."""
        self.assertEqual(d2["n"], int(signal.SIGQUIT), "(d2) N: %r" % d2)
        self.assertEqual(d2["soft"], 0, "(d2) RLIMIT_CORE soft is %s: %r" % (d2["soft"], d2))
        self.assertEqual(d2["disp"], self.inherited_dispositions(), "(d2) dispositions: %r" % d2)
        self.assertIn(int(signal.SIGQUIT), d2["blocked"], "(d2) SIGQUIT is not blocked at the re-send: %r" % d2)

    def q19_scene(self, path, cap=H):
        sigs, how, ignore, ignoring_child, first, mask, soft = PATHS[path]
        injections = ()
        if path == "i":
            injections = (before_step_1(signal.SIGHUP),)  # Q30: a second stop signal, once the ending began
        elif path == "iv":
            # The launcher sets soft 1 under the inherited hard limit: a hard limit of 0 leaves (d2)'s
            # check vacuous, so it is red, not skipped.
            hard = resource.getrlimit(resource.RLIMIT_CORE)[1]
            self.assertNotEqual(hard, 0, "path (iv): RLIMIT_CORE's hard limit is 0, the launcher cannot set soft 1")
            self.assertEqual(DRIVER_PY.read_text(encoding="utf-8").count("os.kill("), 1, "path (iv): os.kill( is not once (the re-send)")
            injections = (D1, D2)
        # J = 2: `a` ends and `c` takes its slot; `b` and `c` hold both slots, so `d` never starts.
        files = {"q19/test_a.py": Q19_A, "q19/test_b.py": Q19_B, "q19/test_c.py": Q19_C, "q19/test_d.py": Q19_D}
        with self.recorded("python-suites-pin-q19-") as rec, self.injected(*injections):
            out = rec.out
            env = dict(self.scene_env(out, cap), PYSUITES_JOBS="2")
            if ignoring_child:
                env["PYSUITES_PIN_IGNORING_CHILD"] = "1"

            def during(proc):
                PIN_PIDS.add(proc.pid)
                # b, c and the child a left (Q26): every loader of this run, recorded before any assert
                # that may end the run at once (no loader starts after these: b and c hold both slots).
                names = ("b", "c", "a-child")
                wait_until(
                    lambda: all(os.path.exists(os.path.join(out, "ids-%s.json" % n)) for n in names),
                    cap,
                    "the pid files of b, c and a's child",
                )
                rec.record()
                with before_signals():
                    # Q22 (1): `b`'s parent is the PID the pin started -- the driver, since the shell exec'd it.
                    self.assertEqual(read_ids(out, "b")["ppid"], proc.pid, "Q22 (1): b's parent is not the started PID")
                    if path == "i":
                        # Q29: the loaders' mask is the one the driver was started with: SIGUSR1, no stop signal.
                        for n in "bc":
                            got = read_ids(out, n)["mask"]
                            self.assertEqual(got, [int(signal.SIGUSR1)], "(m1) loader mask is %r in %s, not [SIGUSR1]" % (got, n))
                    if path == "iv":
                        self.assertD1(self.read_mark(out, "d1"))
                for sig in sigs:
                    if how == "group":
                        os.killpg(proc.pid, sig)
                    else:
                        os.kill(proc.pid, sig)

            try:
                code, text = rec.run(
                    self.scratch(files), env, cap=cap, during=during, ignore=ignore, mask=mask, core_soft=soft
                )
            finally:
                remember_pids(out)
            # (1) first: the driver ended by this path's first stop signal N (Q25), so a calling script
            # stops too: −N. Not 128 + N (SM28), not another signal (on (i), the SIGHUP pending since
            # the ending began must not win, SM42). Checked before the marks: a driver that took the
            # wrong signal as its first stop may also cut the grace short. Path (iv): the re-send is
            # replaced by (d2), which exits 128 + N.
            if path == "iv":
                self.assertEqual(code, 128 + first, "Q19 (1): status is %d, not %d\n%s" % (code, 128 + first, text))
                self.assertD2(self.read_mark(out, "d2"))
            elif path == "i":
                self.assertEqual(code, -first, "(e2) status is %d, not %d\n%s" % (code, -first, text))
            else:
                self.assertEqual(code, -first, "Q19 (1): status is %d, not %d\n%s" % (code, -first, text))
            # (3) `b` got SIGINT and its handler ran (its first act is the mark); Q22 (2) the run's
            # directory still existed then. (Checked first: a driver that removes the directory
            # early may also lose its report, and the directory is what this row is about.)
            mark = os.path.join(out, "b-sigint")
            self.assertTrue(os.path.exists(mark), "Q19 (3): b has no KeyboardInterrupt mark\n" + text)
            with open(mark) as f:
                self.assertTrue(json.load(f)["tmp_existed"], "Q22 (2): the directory was gone at b's SIGINT")
            # (2) finished, still running (after its output so far), not started -- in that order.
            lines = text.splitlines()
            for line in ORDER:
                self.assertIn(line, lines, text)
            at = [lines.index(line) for line in ORDER]
            self.assertEqual(at, sorted(at), text)
            # (4) b, its children and c are gone (b and c reaped by the driver, b's children by b or init).
            b, c = read_ids(out, "b"), read_ids(out, "c")
            pids = [b["pid"], c["pid"]] + b["children"]
            wait_until(lambda: all(gone(p) for p in pids), cap, "b, its children and c to be gone")
            rec.prune()  # plan 4.4: the groups seen gone are dropped from the record
            # Q22 (3) the directory is gone once the driver has ended.
            self.assertFalse(os.path.exists(b["tmp"]), "Q22 (3): %s outlived the driver" % b["tmp"])
            # Q26: the child `a` left in its finished loader's group is gone (in the scene's body,
            # before the recorded groups are killed on leaving the block).
            self.assertChildGone(out, "a-child", cap)
            rec.prune()

    def test_Q19_Q22_Q25_Q26_Q29_Q30_i_sigint_to_the_process_group(self):
        self.q19_scene("i")

    def test_Q19_Q22_Q25_Q26_ii_sigterm_to_the_pid_with_a_child_that_ignores_sigint(self):
        self.q19_scene("ii")

    def test_Q19_Q22_Q25_Q26_iii_sighup_to_the_pid(self):
        self.q19_scene("iii")

    def test_Q19_Q22_Q25_Q26_iv_sighup_then_sigquit_to_a_driver_started_with_sigint_and_sighup_ignored(self):
        self.q19_scene("iv")

    def launch_recorder(self, proc):
        PIN_PIDS.add(proc.pid)

    def q22_scene(self, green, cap=H):
        body = Q22_GREEN if green else Q22_RED
        with self.recorded("python-suites-pin-q22-") as rec:
            try:
                scratch = self.scratch({"q22/test_g.py": body})
                result = rec.run(scratch, self.scene_env(rec.out, cap), cap=cap, during=self.launch_recorder, ignore=())
            finally:
                remember_pids(rec.out)
            if green:
                self.assertGreen(result)
            else:
                self.assertRed(result, "q22/test_g.py::G.test_fails")
            tmp = read_ids(rec.out, "g")["tmp"]
            self.assertFalse(os.path.exists(tmp), "Q22 (3): %s outlived the driver" % tmp)
            # Q26: the child the finished member left in its group is gone after the run.
            self.assertChildGone(rec.out, "g-child", cap)
            rec.prune()

    def test_Q22_Q26_green_and_red_runs(self):
        self.q22_scene(True)
        self.q22_scene(False)

    def one_member_scene(self, injection):
        """One green member (PASSING), the four stop signals at SIG_DFL, `injection` applied:
        (exit status, output, the scene's TMPDIR)."""
        with self.recorded("python-suites-pin-one-") as rec, self.injected(injection):
            env = self.scene_env(rec.out, H)
            code, text = rec.run(self.scratch({"one/test_ok.py": PASSING}), env, during=self.launch_recorder, ignore=())
            return code, text, env["TMPDIR"]

    def q27_scene(self):
        # Q27: a stop signal (SIGTERM) after every step before the block, just before it: the driver
        # ends at the signal's default action and leaves nothing -- no directory, no pin file.
        code, text, tmpdir = self.one_member_scene(Q27_TERM)
        self.assertEqual(code, -signal.SIGTERM, "Q27 (1): status is %d, not -15\n%s" % (code, text))
        self.assertEqual(sorted(os.listdir(tmpdir)), [], "Q27 (2): left in TMPDIR\n" + text)

    def test_Q27_a_stop_signal_before_the_block_leaves_nothing(self):
        self.q27_scene()

    def q30_scene(self):
        # Q30: a stop signal (SIGTERM) pending since the ending began, with none taken: every member
        # reported, the directory gone, and the run still ends by that signal (step 3's unblock).
        code, text, tmpdir = self.one_member_scene(before_step_1(signal.SIGTERM))
        self.assertEqual(code, -signal.SIGTERM, "(e1) status is %d, not -15\n%s" % (code, text))
        self.assertIn("python-suites: GREEN", text, text)
        self.assertEqual(sorted(os.listdir(tmpdir)), [], "Q30 (3): left in TMPDIR\n" + text)

    def test_Q30_a_stop_signal_once_the_ending_began_ends_the_run(self):
        self.q30_scene()

    def test_r1_ips_parser_controls(self):
        # (r1)'s parser on literals, in memory (no file is written): a crash names its pid and
        # parentPid; a non-crash type without a pid is another's; an unknown type without one is
        # unreadable; a pin PID decides before the type does.
        me = os.getpid()
        crash = '{"bug_type":"309","name":"python3"}\n{"pid": 4242, "parentPid": 4241, "procName": "python3"}'
        self.assertEqual(json.loads(crash.partition("\n")[2])["pid"], 4242)
        self.assertEqual(ips_verdict(crash, {4242}), "pin")
        self.assertEqual(ips_verdict(crash, {4241}), "pin")
        self.assertEqual(ips_verdict(crash, {me}), "other")
        self.assertEqual(ips_verdict('{"bug_type":"298"}\n{"memoryStatus": {}}', {me}), "other")
        self.assertEqual(ips_verdict('{"bug_type":"999999"}\n{"memoryStatus": {}}', {me}), "unreadable")
        self.assertEqual(ips_verdict('{"bug_type":"298"}\n{"pid": %d}' % me, {me}), "pin")
        self.assertEqual(ips_verdict('{"bug_type":"309"}\n{"pid": 4', {me}), "unreadable")

    def test_SM_mutants_are_killed_on_path_ii(self):
        # Path (ii) only (the four paths are the pins above). SM13 is red before any signal (Q22 (1)).
        # SM17's expected failure is the hang of the scratch run, so its run uses H_M.
        def q19_ii_scene():
            self.q19_scene("ii")

        def q19_ii_scene_hm():
            self.q19_scene("ii", H_M)

        for mid in ("SM9", "SM13", "SM16", "SM18"):
            with self.subTest(mid=mid):
                self.assertMutantKilled(mid, q19_ii_scene)
        with self.subTest(mid="SM17"):
            self.assertMutantKilled("SM17", q19_ii_scene_hm, reason="hung: scratch run after")

    def test_SM_mutants_are_killed_on_path_i(self):
        def q19_i_scene():
            self.q19_scene("i")

        # SM28: 128 + N, not the signal; SM42: the pending SIGHUP wins; SM38: the loaders block HELD.
        for mid, reason in (("SM28", "(e2) status is 130"), ("SM42", "(e2) status is -1"), ("SM38", "(m1) loader mask is")):
            with self.subTest(mid=mid):
                self.assertMutantKilled(mid, q19_i_scene, reason=reason)

    def test_SM_mutants_are_killed_on_path_iv(self):
        # Q25: both red before any signal, by (d1); SIGQUIT is never sent to them. SM37 by (d2).
        def q19_iv_scene():
            self.q19_scene("iv")

        for mid, reason in (
            ("SM23", "(d1) SIGQUIT is not blocked"),
            ("SM25", "(d1) SIGHUP is blocked though inherited as ignored"),
            ("SM37", "(d2) RLIMIT_CORE soft is 1"),
        ):
            with self.subTest(mid=mid):
                self.assertMutantKilled(mid, q19_iv_scene, reason=reason)

    def test_SM_mutants_are_killed_on_the_one_member_runs(self):
        # SM24 (Q26): only the live loaders' groups are stopped, so the green run's leftover child
        # stays; SM32 (Q27): the shell made the directory; SM39 (Q30): the pending SIGTERM is never
        # unblocked.
        def q22_green_scene_hm():
            self.q22_scene(True, H_M)

        with self.subTest(mid="SM24"):
            self.assertMutantKilled("SM24", q22_green_scene_hm, reason="hung: leftover child after")
        with self.subTest(mid="SM32"):
            self.assertMutantKilled("SM32", self.q27_scene, reason="Q27 (2)")
        with self.subTest(mid="SM39"):
            self.assertMutantKilled("SM39", self.q30_scene, reason="(e1) status is 0")
