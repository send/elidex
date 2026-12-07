"""Interruption pins for scripts/python-suites.sh (tools-test PR-b, plan
docs/plans/2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md, §6.2 / §6.3).

Q19 (an interrupted run leaves no loader behind: every live loader's group is stopped and reaped,
finished members are reported, unfinished ones are named, the exit is 128 + the signal number),
Q22 (the driver owns the temporary directory: the caller's PID is the driver's after `exec`, the
directory exists while a loader runs and is gone once the driver has ended -- interrupted, green or
red) and the source mutants SM9 / SM13 / SM16 / SM17 / SM18 (the table is
`python_suites_fixtures.SM_MUTANTS`). Q22 asserts on Q19's runs (one tree, not paid twice).

Time: only events and order are asserted, every wait for an event the driver causes is capped at H,
and a cap that runs out is `hung: <wait> after <cap> s`. The one exception (plan §6, MIN-1): Q19 (3)
/ Q22 (2) need `b`'s SIGINT handler to run within the driver's grace -- it writes its mark first,
before anything else, so a miss is red naming Q19 (3). A member waiting for a mark that never comes
caps itself at twice the scene's cap, and so does the child that ignores SIGINT; SM17's run, whose
expected failure is the hang, uses H_M. The recorded groups are killed after every scene run.
"""

from __future__ import annotations

import json
import os
import signal
import unittest

from python_suites_fixtures import (
    H,
    H_M,
    PASSING,
    SCRATCH_HELPERS,
    DriverCase,
    RecordedGroups,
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
"""

Q19_A = PASSING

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
        record_ids("b", ppid=os.getppid(), tmp=REGIME_TMP, children=[c.pid for c in children])
        print("q19 b: running", flush=True)
        try:
            wait_for("never", 2 * CAP, "b waits for a mark that never comes")
        except KeyboardInterrupt:
            for c in children:
                c.wait()
            raise
"""

Q19_C = Q19_PRELUDE + """
class C(unittest.TestCase):
    def test_c(self):
        record_ids("c", tmp=REGIME_TMP)
        print("q19 c: running", flush=True)
        wait_for("never", 2 * CAP, "c waits for a mark that never comes")
"""

Q19_D = PASSING

# Q22's green and red runs: one member that records the run's directory.
Q22_GREEN = Q19_PRELUDE + """
class G(unittest.TestCase):
    def test_records(self):
        record_ids("g", tmp=REGIME_TMP)
"""

Q22_RED = Q22_GREEN + """
    def test_fails(self):
        self.fail("planted")
"""

# path -> (signal, how it is sent, the driver started with SIGINT ignored, b starts the SIGINT-ignoring child)
PATHS = {
    "i": (signal.SIGINT, "group", False, False),
    "ii": (signal.SIGTERM, "pid", False, True),
    "iii": (signal.SIGHUP, "pid", False, False),
    "iv": (signal.SIGTERM, "pid", True, False),
}

ORDER = (
    "python-suites: ok   q19/test_a.py: 1 test(s) passed",
    "q19 b: running",
    "python-suites: FAIL q19/test_b.py: interrupted (still running)",
    "q19 c: running",
    "python-suites: FAIL q19/test_c.py: interrupted (still running)",
    "python-suites: FAIL q19/test_d.py: interrupted (not started)",
)


def gone(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return True
    except PermissionError:
        return True  # not ours: the pid was reused
    return False


class TestInterruptionPins(DriverCase, unittest.TestCase):
    def q19_scene(self, path, cap=H):
        sig, how, ignore_sigint, ignoring_child = PATHS[path]
        out = self.tmpdir("python-suites-pin-q19-")
        groups = RecordedGroups(out)
        env = {"PYSUITES_PIN_OUT": str(out), "PYSUITES_PIN_CAP": str(cap), "PYSUITES_JOBS": "2"}
        if ignoring_child:
            env["PYSUITES_PIN_IGNORING_CHILD"] = "1"
        # J = 2: `a` ends and `c` takes its slot; `b` and `c` hold both slots, so `d` never starts.
        files = {"q19/test_a.py": Q19_A, "q19/test_b.py": Q19_B, "q19/test_c.py": Q19_C, "q19/test_d.py": Q19_D}

        def during(proc):
            wait_until(
                lambda: all(os.path.exists(os.path.join(out, "ids-%s.json" % n)) for n in "bc"),
                cap,
                "the pid files of b and c",
            )
            # Q22 (1): `b`'s parent is the PID the pin started -- the driver, since the shell exec'd it.
            self.assertEqual(read_ids(out, "b")["ppid"], proc.pid, "Q22 (1): b's parent is not the started PID")
            if how == "group":
                os.killpg(proc.pid, sig)
            else:
                os.kill(proc.pid, sig)

        try:
            code, text = self.recorded_run(
                self.scratch(files), groups, env, cap=cap, during=during, ignore_sigint=ignore_sigint
            )
            # (3) `b` got SIGINT and its handler ran (its first act is the mark); Q22 (2) the run's
            # directory still existed then. (Checked first: a driver that removes the directory
            # early may also lose its report, and the directory is what this row is about.)
            mark = os.path.join(out, "b-sigint")
            self.assertTrue(os.path.exists(mark), "Q19 (3): b has no KeyboardInterrupt mark\n" + text)
            with open(mark) as f:
                self.assertTrue(json.load(f)["tmp_existed"], "Q22 (2): the directory was gone at b's SIGINT")
            # (1) the driver ended, with 128 + the signal number.
            self.assertEqual(code, 128 + sig, text)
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
            # Q22 (3) the directory is gone once the driver has ended.
            self.assertFalse(os.path.exists(b["tmp"]), "Q22 (3): %s outlived the driver" % b["tmp"])
        finally:
            groups.kill()

    def test_Q19_Q22_i_sigint_to_the_process_group(self):
        self.q19_scene("i")

    def test_Q19_Q22_ii_sigterm_to_the_pid_with_a_child_that_ignores_sigint(self):
        self.q19_scene("ii")

    def test_Q19_Q22_iii_sighup_to_the_pid(self):
        self.q19_scene("iii")

    def test_Q19_Q22_iv_sigterm_to_a_driver_started_with_sigint_ignored(self):
        self.q19_scene("iv")

    def test_Q22_directory_gone_after_a_green_and_a_red_run(self):
        for body, green in ((Q22_GREEN, True), (Q22_RED, False)):
            out = self.tmpdir("python-suites-pin-q22-")
            groups = RecordedGroups(out)
            try:
                result = self.recorded_run(self.scratch({"q22/test_g.py": body}), groups, {"PYSUITES_PIN_OUT": str(out)})
                if green:
                    self.assertGreen(result)
                else:
                    self.assertRed(result, "q22/test_g.py::G.test_fails")
                tmp = read_ids(out, "g")["tmp"]
                self.assertFalse(os.path.exists(tmp), "Q22 (3): %s outlived the driver" % tmp)
            finally:
                groups.kill()

    def test_SM_mutants_are_killed(self):
        # Every mutant runs path (ii) only (the four paths are the pins above). SM17's expected
        # failure is the hang of the scratch run, so its run uses H_M and the kill must name it.
        def q19_ii_scene():
            self.q19_scene("ii")

        def q19_ii_scene_hm():
            self.q19_scene("ii", H_M)

        for mid in ("SM9", "SM13", "SM16", "SM18"):
            with self.subTest(mid=mid):
                self.assertMutantKilled(mid, q19_ii_scene)
        with self.subTest(mid="SM17"):
            self.assertMutantKilled("SM17", q19_ii_scene_hm, hung="scratch run")
