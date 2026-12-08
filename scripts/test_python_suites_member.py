"""Member-interpreter pins for scripts/python-suites.sh (tools-test PR-a, plan
docs/plans/2026-12-tools-test-parallel-members-pr-a-member-interpreter.md, §6.2 / §6.3).

Q14 (one member, one interpreter), Q17 (per-member regime: cache directory and the held proxy
port), Q18 (a loader that dies is that member's failure alone), Q21 (the report's order),
Q23 (the held socket's shape), Q24 (a displaced guard entry is refused) and the source mutants
SM1 / SM6 / SM7 / SM14 / SM15 / SM19 / SM20 / SM21 / SM22
(the table is `python_suites_fixtures.SM_MUTANTS`; SM1 / SM8 / SM12 are also killed by pins in
the regime and driver files, and SM26 only by a pin in the driver file). Every driver-executing pin builds a scratch git repository.
PR-b (plan docs/plans/2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md §6.1) set J
explicitly in Q14, made Q17 (c2) an event check and added the jobs line to Q21; the closed list of
SM_MUTANTS is checked here, against every pin file's kill tests (§6.3).
"""

from __future__ import annotations

import ast
import json
import os
import re
import socket
import unittest

from python_suites_fixtures import (
    DRIVER_PY,
    G7_VERDICT_PREFIXES,
    PIN_FILES,
    REPO,
    SCRATCH_HELPERS,
    SM_MUTANTS,
    DriverCase,
    PASSING,
    load_driver_module,
)

# ---------------------------------------------------------------------------
# Q14: one member, one interpreter.

Q14_MARK = SCRATCH_HELPERS + """
import sys
import unittest
"""

# The pid file goes through write_atomic (a temporary name, then os.replace): with J = 2 the
# checker may open it the moment it appears, and must never read it empty.
Q14_SET = """\
        sys._python_suites_pin_mark = "set"
        os.environ["PYSUITES_PIN_VAR"] = "set"
        os.chdir("/")
        write_atomic("pid", str(os.getpid()))
"""

# With J = 2 the two members start together: the checker waits (cap H) for the setter's pid file.
Q14_CHECK = """\
        self.assertIsNone(getattr(sys, "_python_suites_pin_mark", None))
        self.assertNotIn("PYSUITES_PIN_VAR", os.environ)
        self.assertEqual(os.path.realpath(os.getcwd()), os.path.realpath(os.environ["PYSUITES_PIN_REPO"]))
        wait_for("pid", CAP, "the checker waits for the setter's pid file")
        with open(os.path.join(OUT, "pid")) as f:
            self.assertNotEqual(f.read(), str(os.getpid()))
"""

Q14_A = Q14_MARK + """

class A(unittest.TestCase):
    def test_sets(self):
%s""" % Q14_SET

Q14_B = Q14_MARK + """

class B(unittest.TestCase):
    def test_checks(self):
%s""" % Q14_CHECK

# Leak control: the same snippets in one member (one process) are red.
Q14_LEAK = Q14_MARK + """

class Leak(unittest.TestCase):
    def test_a_sets(self):
%s
    def test_b_checks(self):
%s""" % (Q14_SET, Q14_CHECK)

# ---------------------------------------------------------------------------
# Q17: per-member regime.

Q17_CACHE = SCRATCH_HELPERS.replace("%", "%%") + """
import unittest

NAME = %r


class C(unittest.TestCase):
    def test_cache(self):
        d = os.environ["XDG_CACHE_HOME"]
        self.assertTrue(os.path.isdir(d))
        self.assertEqual(os.listdir(d), [])
        open(os.path.join(d, "mark"), "w").close()
        port = os.environ["http_proxy"].rsplit(":", 1)[1]
        # pid and pgid for (c2): the loader is its own process group's leader (header INTERRUPTION).
        write_atomic(NAME + ".json", json.dumps({"xdg": d, "port": port, "pid": os.getpid(), "pgid": os.getpgrp()}))
"""

Q17_PROBE = (
    "import socket, sys\n"
    "s = socket.socket()\n"
    "s.settimeout(float(sys.argv[2]))\n"
    "try:\n"
    "    s.connect(('127.0.0.1', int(sys.argv[1])))\n"
    "    print('CONNECTED')\n"
    "except OSError as e:\n"
    "    print('NOT', type(e).__name__, e.errno)\n"
)

Q17_PREAMBLE = """
import errno
import json
import os
import socket
import subprocess
import sys
import unittest

OUT = os.environ["PYSUITES_PIN_OUT"]
PORT = int(os.environ["http_proxy"].rsplit(":", 1)[1])
PROBE = %r
PROBE_TIMEOUT = "1.5"


def probe(port):
    # An unguarded child: `-I` drops PYTHONPATH, so the guard is not installed.
    p = subprocess.run(
        [sys.executable, "-I", "-c", PROBE, str(port), PROBE_TIMEOUT],
        stdout=subprocess.PIPE,
        timeout=60,
    )
    return p.stdout.decode().strip()

""" % Q17_PROBE

Q17_BIND = Q17_PREAMBLE + """
class Ii(unittest.TestCase):
    def test_default_bind_is_in_use(self):
        s = socket.socket()
        try:
            with self.assertRaises(OSError) as cm:
                s.bind(("127.0.0.1", PORT))
            self.assertEqual(cm.exception.errno, errno.EADDRINUSE)
        finally:
            s.close()
"""

# The [C4] matrix, one holder at a time: bind -> listen if bound -> probe -> close.
Q17_MATRIX = Q17_PREAMBLE + """
class Iii(unittest.TestCase):
    def measure(self, rows):
        for addr in ("127.0.0.1", "0.0.0.0"):
            for opts in ((), ("SO_REUSEADDR",), ("SO_REUSEPORT",), ("SO_REUSEADDR", "SO_REUSEPORT")):
                if any(not hasattr(socket, o) for o in opts):
                    continue
                s = socket.socket()
                row = {"addr": addr, "opts": list(opts)}
                try:
                    for o in opts:
                        s.setsockopt(socket.SOL_SOCKET, getattr(socket, o), 1)
                    try:
                        s.bind((addr, PORT))
                        row["bind"] = "ok"
                    except OSError as e:
                        row["bind"] = "errno %s" % e.errno
                    if row["bind"] == "ok":
                        try:
                            s.listen(8)
                            row["listen"] = "ok"
                        except OSError as e:
                            row["listen"] = "errno %s" % e.errno
                    row["probe"] = probe(PORT)
                finally:
                    s.close()
                rows.append(row)

    def test_no_connection_succeeds_for_any_binder(self):
        rows = []
        try:
            self.measure(rows)
        finally:
            # Written even when a row raises, so the rows measured so far still reach Ra2.
            with open(os.path.join(OUT, "iii.json"), "w") as f:
                json.dump(rows, f)
        connected = [r for r in rows if r["probe"] == "CONNECTED"]
        self.assertEqual(connected, [], rows)
        self.assertEqual(len(rows), 8 if hasattr(socket, "SO_REUSEPORT") else 4)

    def test_control_the_probe_sees_a_listener(self):
        srv = socket.socket()
        srv.bind(("127.0.0.1", 0))
        srv.listen(8)
        try:
            self.assertEqual(probe(srv.getsockname()[1]), "CONNECTED")
        finally:
            srv.close()
"""

# ---------------------------------------------------------------------------
# Q18 / Q21.

Q18_EXIT = "import os\n\nos._exit(3)\n"

Q21_A = PASSING + "\n    def test_two(self):\n        pass\n"

ORDERED = (
    r"^python-suites: 2 member\(s\) in 1 root\(s\); \d+ tracked \.py parsed$",
    r"^python-suites: jobs [12] \((PYSUITES_JOBS|process_cpu_count\(\)=(\d+|None))\)$",
    r"^python-suites: root q21 \(2 member\(s\)\)$",
    r"^python-suites: test ok q21/test_a\.py::T\.test_passes$",
    r"^python-suites: test ok q21/test_a\.py::T\.test_two$",
    r"^python-suites: ok   q21/test_a\.py: 2 test\(s\) passed$",
    r"^python-suites: time q21/test_a\.py \d+\.\d$",
    r"^python-suites: test ok q21/test_b\.py::T\.test_passes$",
    r"^python-suites: ok   q21/test_b\.py: 1 test\(s\) passed$",
    r"^python-suites: time q21/test_b\.py \d+\.\d$",
    r"^python-suites: GREEN -- 2 member\(s\), 3 test\(s\) passed, offline$",
    r"^python-suites: wall \d+\.\d$",
)


def assert_holder_shape(case, sock):
    """Q23: the socket holds 127.0.0.1 with neither SO_REUSEADDR nor SO_REUSEPORT set."""
    case.assertEqual(sock.getsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR), 0)
    if hasattr(socket, "SO_REUSEPORT"):
        case.assertEqual(sock.getsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT), 0)
    case.assertEqual(sock.getsockname()[0], "127.0.0.1")


class TestMemberInterpreterPins(DriverCase, unittest.TestCase):
    def out_dir(self):
        return self.tmpdir("python-suites-pin-out-")

    def run_with_out(self, s, out, jobs=None):
        env = {"PYSUITES_PIN_OUT": str(out), "PYSUITES_PIN_REPO": str(s.dir)}
        if jobs is not None:
            env["PYSUITES_JOBS"] = str(jobs)
        return s.run(env)

    def q14_scene(self):
        # Every form sets J (PR-b plan §6.1 Q14): one member at a time, two at once (the checker
        # waits for the setter's pid file), and the leak control (one member) one at a time.
        for jobs in (1, 2):
            s = self.scratch({"q14/test_a.py": Q14_A, "q14/test_b.py": Q14_B})
            self.assertGreen(self.run_with_out(s, self.out_dir(), jobs))
        leak = self.scratch({"q14l/test_leak.py": Q14_LEAK})
        self.assertRed(self.run_with_out(leak, self.out_dir(), 1), "Leak.test_b_checks")

    def test_Q14_one_member_one_interpreter(self):
        self.q14_scene()

    def q17_cache_scene(self):
        out = self.out_dir()
        s = self.scratch(
            {"q17/test_a.py": Q17_CACHE % "a", "q17/test_b.py": Q17_CACHE % "b"}
        )
        self.assertGreen(self.run_with_out(s, out))
        a, b = (json.loads((out / n).read_text()) for n in ("a.json", "b.json"))
        self.assertNotEqual(a["xdg"], b["xdg"])  # (members' directories differ)
        self.assertEqual(a["port"], b["port"])  # (i) the run's one port

    def test_Q17_each_member_has_its_own_empty_cache_directory_and_the_run_one_port(self):
        self.q17_cache_scene()

    def q17_ii_scene(self):
        self.assertGreen(self.run_with_out(self.scratch({"q17b/test_ii.py": Q17_BIND}), self.out_dir()))

    def test_Q17_ii_default_bind_to_the_held_port_is_in_use(self):
        self.q17_ii_scene()

    def q17_iii_scene(self):
        out = self.out_dir()
        self.assertGreen(self.run_with_out(self.scratch({"q17m/test_iii.py": Q17_MATRIX}), out))
        for row in json.loads((out / "iii.json").read_text()):
            print("python-suites pin Q17 (iii):", json.dumps(row))

    def test_Q17_iii_no_connection_to_the_held_port_succeeds_for_any_binder(self):
        self.q17_iii_scene()
        # (c2) nothing of the run outlives it, checked as an event that does not depend on who binds
        # the freed port next (the check PR-b plan §6.1's Q17 row decided): once the scratch driver
        # has returned (`_launch` reaped it), the loader's process group is gone. The loader must
        # lead its group first -- otherwise killpg(pid, 0) is ESRCH while it lives, a vacuous pass.
        # Outside the check: a descendant that left the group (header INTERRUPTION's stated limit);
        # this member starts none, and the held socket is the driver's alone (not inherited).
        out = self.out_dir()
        s = self.scratch({"q17c/test_a.py": Q17_CACHE % "a"})
        self.assertGreen(self.run_with_out(s, out))
        ids = json.loads((out / "a.json").read_text())
        self.assertEqual(ids["pgid"], ids["pid"], ids)
        with self.assertRaises(ProcessLookupError):
            os.killpg(ids["pid"], 0)

    def q18_scene(self):
        s = self.scratch(
            {"q18/test_a.py": Q18_EXIT, "q18/test_b.py": PASSING, "q18x/test_c.py": PASSING}
        )
        code, out = s.run()
        self.assertRed((code, out), "q18/test_a.py: loader exited 3 without a result")
        self.assertIn("python-suites: ok   q18/test_b.py: 1 test(s) passed", out)
        self.assertIn("python-suites: ok   q18x/test_c.py: 1 test(s) passed", out)
        self.assertNotNamed(out, "q18/test_b.py", "q18x/test_c.py")

    def test_Q18_a_loader_that_dies_fails_that_member_alone(self):
        self.q18_scene()

    def q21_scene(self):
        s = self.scratch({"q21/test_a.py": Q21_A, "q21/test_b.py": PASSING})
        code, out = s.run()
        self.assertEqual(code, 0, out)
        lines = [l for l in out.splitlines() if l.startswith("python-suites: ")]
        lines = [l for l in lines if "python3 -VV" not in l]
        self.assertEqual(len(lines), len(ORDERED), out)
        for line, pattern in zip(lines, ORDERED):
            self.assertRegex(line, pattern)
        # time and wall lines are not verdict lines, and there is one time line per member.
        for l in lines:
            if " time " in l or " wall " in l:
                self.assertFalse(l.startswith(G7_VERDICT_PREFIXES), l)
        self.assertEqual(len([l for l in lines if l.startswith("python-suites: time ")]), 2)

    def test_Q21_report_order_per_member(self):
        self.q21_scene()

    def test_Q23_held_socket_has_neither_reuse_option_and_the_right_address(self):
        self.q23_scene()
        # Control: CPython's socket.create_server sets SO_REUSEADDR off Windows, so the same check is red on it.
        if os.name == "posix":
            ctl = socket.create_server(("127.0.0.1", 0))
            self.addCleanup(ctl.close)
            with self.assertRaises(AssertionError):
                assert_holder_shape(self, ctl)

    def q23_scene(self):
        # On a mutated driver the held socket comes from the mutated driver's own function.
        s = load_driver_module((getattr(self, "overrides", None) or {}).get(DRIVER_PY)).held_proxy_socket()
        self.addCleanup(s.close)
        assert_holder_shape(self, s)

    def q24_scene(self):
        # A chained sitecustomize (after the guard on PYTHONPATH) puts the original connect back at
        # startup: the loader refuses (98) and names the member; the same root without it is green.
        undo = self.tmpdir("python-suites-undo-")
        (undo / "sitecustomize.py").write_text(
            "import socket, _socket\nsocket.socket.connect = _socket.socket.connect\n", encoding="utf-8"
        )
        s = self.scratch({"q24/test_ok.py": PASSING})
        code, out = s.run({"PYTHONPATH": self.pythonpath_after(undo)})
        self.assertNotEqual(code, 0, out)
        self.assertIn("loader exited 98", out)
        self.assertIn("FAIL q24/test_ok.py: the offline guard's socket.connect was displaced", out)
        self.assertIn("-- refusing to run", out)
        self.assertNotIn("test ok", out)
        # The same undo that also deletes the published table is refused too (an empty check is no check).
        (undo / "sitecustomize.py").write_text(
            "import socket, _socket\nsocket.socket.connect = _socket.socket.connect\n"
            "del socket._python_suites_guard_table\n",
            encoding="utf-8",
        )
        code, out = self.scratch({"q24/test_ok.py": PASSING}).run({"PYTHONPATH": self.pythonpath_after(undo)})
        self.assertNotEqual(code, 0, out)
        self.assertIn("FAIL q24/test_ok.py: the offline guard published no table -- refusing to run", out)
        self.assertNotIn("test ok", out)
        self.assertGreen(self.scratch({"q24/test_ok.py": PASSING}).run())

    def test_Q24_a_displaced_guard_entry_is_refused_before_the_member_is_imported(self):
        self.q24_scene()

    def test_SM_table_is_closed_over_the_pin_files(self):
        # The one table, closed (PR-b plan §6.3): its ids are exactly the union of the ids the pin
        # files' kill tests name. One id may be killed in several files (SM1: member and regime).
        named = {}
        for rel in PIN_FILES:
            if not os.path.basename(rel).startswith("test_"):
                continue  # the helper modules hold the table, they kill nothing
            tree = ast.parse((REPO / rel).read_text(encoding="utf-8"))
            for n in ast.walk(tree):
                if isinstance(n, ast.Constant) and isinstance(n.value, str) and re.fullmatch(r"SM\d+", n.value):
                    named.setdefault(n.value, set()).add(os.path.basename(rel))
        self.assertEqual(sorted(SM_MUTANTS, key=lambda m: int(m[2:])), list(SM_MUTANTS))
        self.assertEqual(set(named), set(SM_MUTANTS), named)
        # PR-b's twenty-eight: each is killed in exactly one pin file (SM35 / SM36 in the driver's, the
        # others in the scheduling or the interruption one). Spelled as numbers, so this file names none.
        pr_b = [2, 3, 4, 5, 9, 10, 11, 13, 16, 17, 18, 23, 24, 25, 28, 32, 35, 36, 37, 38, 39, 42, 47, 48, 49, 50, 51, 52]
        for mid in ["SM%d" % n for n in pr_b]:
            self.assertEqual(len(named.get(mid, set())), 1, (mid, named.get(mid)))
        # Retired numbers stay unused: SM27 (PR-b's foreign-directory mutant, gone with `run ROOT TMP`)
        # and the job-control mutants the follow-up #11-tools-test-job-control-parity adds.
        retired = [27, 29, 30, 31, 33, 34, 40, 41, 43, 44, 45, 46]
        self.assertEqual([n for n in retired if "SM%d" % n in SM_MUTANTS], [])

    def test_SM_mutants_are_killed(self):
        # The live-driver run of each scene is its own pin above. SM8 is killed by G1 / G6 and
        # SM12 by P10 and SM26 by P5b (regime and driver files); SM1 is also killed there, by G11 and G14 (a).
        # SM19 is killed by Q23 alone (Q17 (iii) does not see the option on macOS), SM20 by
        # Q17 (iii) alone (Q23 does not see listen), SM7 by (ii) and (iii) independently.
        kills = {
            "SM1": (self.q14_scene,),
            "SM6": (self.q17_cache_scene,),
            "SM7": (self.q17_ii_scene, self.q17_iii_scene),
            "SM14": (self.q18_scene,),
            "SM15": (self.q21_scene,),
            "SM19": (self.q23_scene,),
            "SM20": (self.q17_iii_scene,),
            "SM21": (self.q24_scene,),
            "SM22": (self.q24_scene,),
        }
        for mid, scenes in kills.items():
            with self.subTest(mid=mid):
                self.assertMutantKilled(mid, *scenes)
