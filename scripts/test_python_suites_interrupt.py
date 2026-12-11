"""Interruption pins for scripts/python-suites.sh (tools-test PR-b, plan
docs/plans/2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md, §4.3 / §6.2).

Q19 (a) and (b), tier (3): a SIGTERM to the run's process group (a), or to the driver's PID alone
(b), stops the run. Every loader is in the driver's own process group; each runs its member's
cleanup (the member's directory still existing, since the driver removes it only after it has
reaped the loaders); no loader outlives the driver; the run's directory is gone; the run fails
with the one stopped line and exits 1, never GREEN. There are no source mutants: the stop path is
not in tier (1), so SM_MUTANTS holds none for it.

Time: only events are asserted. Every wait for an event the driver causes is capped at H, and a
cap that runs out is `hung: <wait> after <cap> s`. A member waiting for a mark that never comes
caps itself at twice the scene's cap. The recorded groups are killed after every scene run, and
each scene's scratch driver makes its temporary directory under the test's own (TMPDIR).

No crash report: no process here is sent a core-writing signal.
"""

from __future__ import annotations

import json
import os
import signal
import unittest

from python_suites_fixtures import (
    H,
    SCRATCH_HELPERS,
    DriverCase,
    gone,
    read_ids,
    read_json,
    wait_until,
)

Q19_MEMBER = SCRATCH_HELPERS + """
import unittest

NAME = os.path.splitext(os.path.basename(__file__))[0][len("test_"):]
REGIME_TMP = os.path.dirname(os.environ["PYTHONPATH"].split(os.pathsep)[0])


def cleanup():
    write_atomic("cleanup-%s.json" % NAME, json.dumps({"tmp_existed": os.path.isdir(REGIME_TMP)}))


class M(unittest.TestCase):
    def test_waits(self):
        self.addCleanup(cleanup)
        record_ids(NAME)
        wait_for("never", 2 * CAP, NAME + " waits for a mark that never comes")
"""


class TestInterruptionPins(DriverCase, unittest.TestCase):
    def q19_scene(self, to_group):
        scratch = self.scratch({"q19/test_a.py": Q19_MEMBER, "q19/test_b.py": Q19_MEMBER})
        tmp = self.tmpdir("python-suites-pin-tmp-")
        with self.recorded("python-suites-pin-q19-") as rec:
            out = rec.out
            env = {"PYSUITES_PIN_OUT": out, "PYSUITES_PIN_CAP": str(H), "PYSUITES_JOBS": "2", "TMPDIR": str(tmp)}

            def during(proc):
                wait_until(
                    lambda: all(os.path.exists(os.path.join(out, "ids-%s.json" % n)) for n in "ab"), H, "the pid files of a and b"
                )
                rec.record()
                for n in "ab":  # (g1) the loaders are in the run's own process group
                    self.assertEqual(read_ids(out, n)["pgid"], proc.pid, "Q19 (g1): loader %s is not in the driver's group" % n)
                if to_group:
                    os.killpg(proc.pid, signal.SIGTERM)
                else:
                    proc.send_signal(signal.SIGTERM)

            code, text = rec.run(scratch, env, during=during)
            self.assertEqual(code, 1, text)  # (1)
            self.assertIn("FAIL run: stopped by a signal", text)
            self.assertNotIn("GREEN", text)
            for n in "ab":
                mark = os.path.join(out, "cleanup-%s.json" % n)  # (2)
                self.assertTrue(os.path.exists(mark), "Q19 (2): %s's cleanup did not run:\n%s" % (n, text))
                self.assertTrue(read_json(out, "cleanup-%s.json" % n)["tmp_existed"], "Q19 (2): the directory went before %s's cleanup" % n)
                self.assertTrue(gone(read_ids(out, n)["pid"]), "Q19 (3): loader %s outlived the driver" % n)
            self.assertEqual(os.listdir(str(tmp)), [], "Q19 (4): the run's directory outlived the driver")

    def test_Q19_a_sigterm_to_the_process_group(self):
        self.q19_scene(True)

    def test_Q19_b_sigterm_to_the_driver_alone(self):
        self.q19_scene(False)
