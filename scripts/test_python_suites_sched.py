"""Scheduling pins for scripts/python-suites.sh (tools-test PR-b, plan
docs/plans/2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md, §6.2 / §6.3).

Q15 (members run at once, at most J of them), Q16 (the report does not depend on J or on which
member finishes first: each member's output is one block, released in (root, member) order),
Q20 (PYSUITES_JOBS is checked and never reaches a loader) and the source mutants SM2 / SM3 /
SM4 / SM5 / SM10 / SM11 (the table is `python_suites_fixtures.SM_MUTANTS`). A correct driver's run
here gets no signal (the interruption pins are test_python_suites_interrupt.py).

Time: on the live driver's path only events and order are asserted. Every wait for an event the
driver causes is capped at H; a cap that runs out is `hung: <wait> after <cap> s`. The two windows
(Q15 (ii)'s presence window, Q16's wait for `c`'s start mark) end green when they run out: their
length only sets how strongly SM3 / SM4 are seen. SM2's run, whose expected failure is the hang,
uses H_M. Every scratch member that records its ids is stopped by its recorded group after its run.
"""

from __future__ import annotations

import re
import unittest

from python_suites_fixtures import H, H_M, SCRATCH_HELPERS, DriverCase, fail_lines

# ---------------------------------------------------------------------------
# Q15 (i): two members overlap. Each waits for the other's mark, so with J = 2 both waits end on
# the other's write; one at a time, `a` waits for a mark `b` cannot write yet.

Q15_A = SCRATCH_HELPERS + """
import unittest


class A(unittest.TestCase):
    def test_a(self):
        record_ids("a")
        write_atomic("a-start", "")
        if not os.environ.get("PYSUITES_PIN_SOLO"):
            wait_for("b-mark", CAP, "a waits for b's mark")
        write_atomic("a-end", "")
"""

Q15_B = SCRATCH_HELPERS + """
import unittest


class B(unittest.TestCase):
    def test_b(self):
        record_ids("b")
        wait_for("a-start", CAP, "b waits for a's start")
        self.assertFalse(os.path.exists(os.path.join(OUT, "a-end")), "a ended before b started")
        write_atomic("b-mark", "")
"""

# Q15 (ii): three members, J = 2. Each is present in a shared directory for a window and fails if
# it sees three present at once (a window, not a hang cap: on a correct driver it runs out green).
Q15_WINDOW = 5.0
Q15_PRESENT = SCRATCH_HELPERS.replace("%", "%%") + """
import unittest

NAME = %r


class P(unittest.TestCase):
    def test_present(self):
        d = os.path.join(OUT, "present")
        mine = os.path.join(d, NAME)
        open(mine, "w").close()
        try:
            end = time.monotonic() + %r
            while time.monotonic() < end:
                self.assertLess(len(os.listdir(d)), 3, "three members present at once")
                time.sleep(0.05)
        finally:
            os.remove(mine)
"""

# ---------------------------------------------------------------------------
# Q16 (plan §6.2, draft 4.5): `a` prints a line, waits (a window) for `c`'s START mark, then prints
# a line on stderr; `b` prints one line; `c` writes its start mark first, then prints one line. With
# J = 2, `a` and `b` start; `c` starts only once the driver has seen `b` end and freed its slot, so
# "the driver sees b end -> c starts -> a ends" is ordered by events alone (not by the driver's poll
# interval or by how long b's interpreter takes to shut down).

Q16_A = SCRATCH_HELPERS + """
import sys
import unittest


class A(unittest.TestCase):
    def test_a(self):
        record_ids("a")
        print("q16 a: first line", flush=True)
        if not os.environ.get("PYSUITES_PIN_SOLO"):
            try:
                wait_for("c-start", CAP, "a waits for c's start")
            except AssertionError:
                pass  # a window: running out only weakens what SM4 / SM5 can show
        print("q16 a: last line, on stderr", file=sys.stderr, flush=True)
"""

Q16_B = SCRATCH_HELPERS + """
import unittest


class B(unittest.TestCase):
    def test_b(self):
        record_ids("b")
        print("q16 b: its line", flush=True)
"""

Q16_C = SCRATCH_HELPERS + """
import unittest


class C(unittest.TestCase):
    def test_c(self):
        write_atomic("c-start", "")
        record_ids("c")
        print("q16 c: its line", flush=True)
"""

# ---------------------------------------------------------------------------
# Q20.

Q20_MEMBER = """
import os
import unittest


class E(unittest.TestCase):
    def test_no_jobs_variable(self):
        self.assertNotIn("PYSUITES_JOBS", os.environ)
"""

Q20_BAD = ("0", "-1", "x", "", " 2", "1000000")


def masked(out):
    """The report with the values that may differ between runs hidden: the time and wall values
    and the jobs line's value (the jobs line is not a verdict line)."""
    out = re.sub(r"(?m)^(python-suites: (time \S+|wall)) \d+\.\d$", r"\1 <s>", out)
    return re.sub(r"(?m)^python-suites: jobs .*$", "python-suites: jobs <j>", out)


class TestSchedulingPins(DriverCase, unittest.TestCase):
    def env(self, out, jobs, **extra):
        e = {"PYSUITES_PIN_OUT": str(out), "PYSUITES_JOBS": str(jobs)}
        e.update(extra)
        return e

    def q15_overlap_scene(self, cap=H):
        # (i) J = 2: green, both waits end on the other's write. Control: one at a time, `a` not
        # waiting -- `b` starts after `a` ended and says so.
        s = self.scratch({"q15/test_a.py": Q15_A, "q15/test_b.py": Q15_B})
        for jobs, extra, red in ((2, {}, False), (1, {"PYSUITES_PIN_SOLO": "1"}, True)):
            with self.recorded("python-suites-pin-q15-") as rec:
                result = rec.run(s, self.env(rec.out, jobs, PYSUITES_PIN_CAP=str(cap), **extra))
                if red:
                    self.assertIn("a ended before b started", self.assertRed(result, "q15/test_b.py::B.test_b"))
                else:
                    self.assertGreen(result)

    def test_Q15_i_members_overlap(self):
        self.q15_overlap_scene()

    def q15_bound_scene(self):
        # (ii) three members, J = 2: never three present at once.
        out = self.tmpdir("python-suites-pin-q15b-")
        (out / "present").mkdir()
        files = {"q15b/test_%s.py" % n: Q15_PRESENT % (n, Q15_WINDOW) for n in ("a", "b", "c")}
        self.assertGreen(self.scratch(files).run(self.env(out, 2)))

    def test_Q15_ii_at_most_J_at_once(self):
        self.q15_bound_scene()

    def q16_scene(self):
        runs = {}
        s = self.scratch({"q16/test_a.py": Q16_A, "q16/test_b.py": Q16_B, "q16/test_c.py": Q16_C})
        for jobs, extra in ((2, {}), (1, {"PYSUITES_PIN_SOLO": "1"})):
            with self.recorded("python-suites-pin-q16-") as rec:
                code, runs[jobs] = rec.run(s, self.env(rec.out, jobs, **extra))
                self.assertEqual(code, 0, runs[jobs])
        # The same report, byte for byte, whatever J and whichever member ended first.
        self.assertEqual(masked(runs[2]), masked(runs[1]))
        lines = runs[2].splitlines()
        first, last = lines.index("q16 a: first line"), lines.index("q16 a: last line, on stderr")
        # One block: a's two lines are adjacent (nothing of b's or c's between them), and the stderr line
        # is inside the block, before a's verdict line.
        self.assertEqual(last, first + 1, runs[2])
        self.assertLess(last, lines.index("python-suites: ok   q16/test_a.py: 1 test(s) passed"), runs[2])
        self.assertLess(last, lines.index("q16 b: its line"), runs[2])
        self.assertLess(last, lines.index("q16 c: its line"), runs[2])

    def test_Q16_report_does_not_depend_on_J_or_on_finishing_order(self):
        self.q16_scene()

    def q20_scene(self):
        # One tree for every run: the runs differ only in their environment.
        s = self.scratch({"q20/test_a.py": Q20_MEMBER, "q20/test_b.py": Q20_MEMBER})
        for bad in Q20_BAD:
            code, out = s.run({"PYSUITES_JOBS": bad})
            self.assertNotEqual(code, 0, out)
            self.assertIn(
                "python-suites: FAIL jobs: PYSUITES_JOBS=%r is not a positive decimal integer of at most six digits" % bad,
                fail_lines(out),
                out,
            )
            self.assertFalse([l for l in out.splitlines() if l.startswith("python-suites: test ")], out)
        # Set: J from it, and no loader sees it.
        code, out = s.run({"PYSUITES_JOBS": "2"})
        self.assertGreen((code, out))
        self.assertIn("python-suites: jobs 2 (PYSUITES_JOBS)", out.splitlines())
        # Unset: J from the CPUs this process may use.
        code, out = s.run({"PYSUITES_JOBS": None})
        self.assertGreen((code, out))
        jobs = [l for l in out.splitlines() if l.startswith("python-suites: jobs ")]
        self.assertEqual(len(jobs), 1, out)
        self.assertRegex(jobs[0], r"^python-suites: jobs \d+ \(process_cpu_count\(\)=")
        # Six digits is accepted; J is capped by the set size (a narrowed JOBS_RE is caught here).
        code, out = s.run({"PYSUITES_JOBS": "999999"})
        self.assertGreen((code, out))
        self.assertIn("python-suites: jobs 2 (PYSUITES_JOBS)", out.splitlines())

    def test_Q20_jobs_override_is_checked_and_not_inherited(self):
        self.q20_scene()

    def test_SM_mutants_are_killed(self):
        # The live-driver run of each scene is its own pin above. SM2's expected failure is the hang
        # of a's wait, so its run uses H_M and the kill must name that wait.
        def q15_overlap_scene_hm():
            self.q15_overlap_scene(H_M)

        self.assertMutantKilled("SM2", q15_overlap_scene_hm, reason="hung: a waits for b's mark after")
        kills = {
            "SM3": (self.q15_bound_scene,),
            "SM4": (self.q16_scene,),
            "SM5": (self.q16_scene,),
            "SM10": (self.q20_scene,),
            "SM11": (self.q20_scene,),
        }
        for mid, scenes in kills.items():
            with self.subTest(mid=mid):
                self.assertMutantKilled(mid, *scenes)
