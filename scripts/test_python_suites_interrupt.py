"""Interruption pins for scripts/python-suites.sh (tools-test PR-b, plan
docs/plans/2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md, §6.2 / §6.3).

Q19 (an interrupted run leaves no loader behind: every loader's group is stopped and reaped,
finished members are reported, unfinished ones are named, the exit is 128 + the signal number),
Q22 (the driver owns the temporary directory: the caller's PID is the driver's after `exec`, the
directory exists while a loader runs and is gone once the driver has ended -- interrupted, green or
red), Q25 (the four stop signals, one per Q19 path, and a stop signal inherited as ignored gets no
handler), Q26 (a finished loader's group is stopped too: a child a member left in it is gone after
the run) and the source mutants SM9 / SM13 / SM16 / SM17 / SM18 / SM23 / SM24 / SM25 (the table is
`python_suites_fixtures.SM_MUTANTS`). Q22, Q25 and Q26 assert on Q19's runs and on Q22's green and
red runs (one tree, not paid twice).

Time: only events and order are asserted, every wait for an event the driver causes is capped at H,
and a cap that runs out is `hung: <wait> after <cap> s`. The one exception (plan §6, MIN-1): Q19 (3)
/ Q22 (2) need `b`'s SIGINT handler to run within the driver's grace -- it writes its mark first,
before anything else, so a miss is red naming Q19 (3). A member waiting for a mark that never comes
caps itself at twice the scene's cap, and so does the child that ignores SIGINT; SM17's and SM24's
runs, whose expected failure is a hang, use H_M. The recorded groups are killed after every scene
run, and each scene's scratch driver makes its temporary directory under the test's own (TMPDIR),
so one a killed driver leaves behind goes with the test.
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
            record_ids("b", ppid=os.getppid(), tmp=REGIME_TMP, children=[c.pid for c in children])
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
        record_ids("c", tmp=REGIME_TMP)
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
# SIGINT-ignoring child; the stop signal that decides the status). Q25: one stop signal per path.
# On (iv) the driver inherits SIGHUP as ignored, so it installs no handler for it: the SIGHUP sent
# first is discarded and SIGQUIT is the first stop signal (131). A driver that handled SIGHUP anyway
# would end 129 (its handler runs first, and the first stop signal decides).
PATHS = {
    "i": ((signal.SIGINT,), "group", (), False, signal.SIGINT),
    "ii": ((signal.SIGTERM,), "pid", (), True, signal.SIGTERM),
    "iii": ((signal.SIGHUP,), "pid", (), False, signal.SIGHUP),
    "iv": ((signal.SIGHUP, signal.SIGQUIT), "pid", (signal.SIGINT, signal.SIGHUP), False, signal.SIGQUIT),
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


class TestInterruptionPins(DriverCase, unittest.TestCase):
    def scene_env(self, out, cap):
        """The members' out directory and cap, and TMPDIR under the test's own directory (outside
        the scratch work tree): a driver killed before its cleanup leaves its directory there."""
        return {"PYSUITES_PIN_OUT": out, "PYSUITES_PIN_CAP": str(cap), "TMPDIR": str(self.tmpdir("python-suites-pin-tmp-"))}

    def assertChildGone(self, out, name, cap):
        """Q26: the child member `name`'s loader left in its group is gone once the driver has ended
        (stopped with the group, then reaped by init)."""
        pid = read_ids(out, name)["pid"]
        wait_until(lambda: gone(pid), cap, "leftover child")

    def q19_scene(self, path, cap=H):
        sigs, how, ignore, ignoring_child, status_sig = PATHS[path]
        # J = 2: `a` ends and `c` takes its slot; `b` and `c` hold both slots, so `d` never starts.
        files = {"q19/test_a.py": Q19_A, "q19/test_b.py": Q19_B, "q19/test_c.py": Q19_C, "q19/test_d.py": Q19_D}
        with self.recorded("python-suites-pin-q19-") as rec:
            out = rec.out
            env = dict(self.scene_env(out, cap), PYSUITES_JOBS="2")
            if ignoring_child:
                env["PYSUITES_PIN_IGNORING_CHILD"] = "1"

            def during(proc):
                wait_until(
                    lambda: all(os.path.exists(os.path.join(out, "ids-%s.json" % n)) for n in "bc"),
                    cap,
                    "the pid files of b and c",
                )
                # Q22 (1): `b`'s parent is the PID the pin started -- the driver, since the shell exec'd it.
                self.assertEqual(read_ids(out, "b")["ppid"], proc.pid, "Q22 (1): b's parent is not the started PID")
                for sig in sigs:
                    if how == "group":
                        os.killpg(proc.pid, sig)
                    else:
                        os.kill(proc.pid, sig)

            code, text = rec.run(self.scratch(files), env, cap=cap, during=during, ignore=ignore)
            # (1), its first half (Q25): the driver was not killed by a signal left at its default
            # action (a negative status here), and did not end by a stop signal other than this
            # path's. Checked before the marks: a driver that took the wrong signal as its first
            # stop may also cut the grace short.
            other = [128 + n for n in STOP_SIGNALS if n != status_sig]
            self.assertFalse(code < 0 or code in other, "Q19 (1) / Q25: status %d, not %d\n%s" % (code, 128 + status_sig, text))
            # (3) `b` got SIGINT and its handler ran (its first act is the mark); Q22 (2) the run's
            # directory still existed then. (Checked first: a driver that removes the directory
            # early may also lose its report, and the directory is what this row is about.)
            mark = os.path.join(out, "b-sigint")
            self.assertTrue(os.path.exists(mark), "Q19 (3): b has no KeyboardInterrupt mark\n" + text)
            with open(mark) as f:
                self.assertTrue(json.load(f)["tmp_existed"], "Q22 (2): the directory was gone at b's SIGINT")
            # (1) the driver ended, with 128 + the number of the first stop signal it handled (Q25).
            self.assertEqual(code, 128 + status_sig, text)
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

    def test_Q19_Q22_Q25_Q26_i_sigint_to_the_process_group(self):
        self.q19_scene("i")

    def test_Q19_Q22_Q25_Q26_ii_sigterm_to_the_pid_with_a_child_that_ignores_sigint(self):
        self.q19_scene("ii")

    def test_Q19_Q22_Q25_Q26_iii_sighup_to_the_pid(self):
        self.q19_scene("iii")

    def test_Q19_Q22_Q25_Q26_iv_sighup_then_sigquit_to_a_driver_started_with_sigint_and_sighup_ignored(self):
        self.q19_scene("iv")

    def q22_scene(self, green, cap=H):
        body = Q22_GREEN if green else Q22_RED
        with self.recorded("python-suites-pin-q22-") as rec:
            result = rec.run(self.scratch({"q22/test_g.py": body}), self.scene_env(rec.out, cap), cap=cap)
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

    def test_SM_mutants_are_killed(self):
        # Every mutant runs path (ii) only (the four paths are the pins above). SM17's expected
        # failure is the hang of the scratch run, so its run uses H_M and the kill must name it.
        def q19_ii_scene():
            self.q19_scene("ii")

        def q19_ii_scene_hm():
            self.q19_scene("ii", H_M)

        def q19_iv_scene():
            self.q19_scene("iv")

        def q22_green_scene_hm():
            self.q22_scene(True, H_M)

        for mid in ("SM9", "SM13", "SM16", "SM18"):
            with self.subTest(mid=mid):
                self.assertMutantKilled(mid, q19_ii_scene)
        with self.subTest(mid="SM17"):
            self.assertMutantKilled("SM17", q19_ii_scene_hm, hung="scratch run")
        # Q25: path (iv) -- SIGQUIT left at its default action kills the driver (SM23); a handler on
        # the inherited SIG_IGN makes the discarded SIGHUP the first stop signal, 129 (SM25).
        for mid in ("SM23", "SM25"):
            with self.subTest(mid=mid):
                self.assertMutantKilled(mid, q19_iv_scene)
        # Q26: only the live loaders' groups are stopped, so the green run's leftover child stays.
        with self.subTest(mid="SM24"):
            self.assertMutantKilled("SM24", q22_green_scene_hm, hung="leftover child")
