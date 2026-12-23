"""Tests of `scripts/gate_results.py`: each case of the comparison, red and green. The base report is cut from
a real one (cargo-nextest 0.9.130, `-p elidex-indexeddb --profile ci`): the head and two of its 50 tests. The
elements of the red cases are those of nextest's documentation (nexte.st/docs/machine-readable/junit)."""

import contextlib
import io
import os
import tempfile
import unittest

import gate_files
import gate_results

BINARY = "elidex-indexeddb"
NAME = "cursor::tests::continue_with_target_key"
TEST = f"{BINARY} {NAME}"
JOB = """[[job]]
name = "check"
legs = { Linux = "ubuntu-latest", macOS = "macos-latest" }
"""


def table(state="live"):
    return (JOB + f'[[row]]\ngate = "G1"\nid = "I4"\nstate = "{state}"\n'
            f'slot = "#11-acac-exact-true-spec-alignment"\nchecks = [{{ job = "check", test = "{TEST}" }}]\n').encode()


def case(name=NAME, children=""):
    return (f'        <testcase name="{name}" classname="{BINARY}" timestamp="2026-12-23T22:38:16.231+09:00" time="0.028">'
            f'{children}\n        </testcase>\n')


def report(*cases, suite=BINARY):
    return (f'<?xml version="1.0" encoding="UTF-8"?>\n<testsuites name="nextest-run" tests="50" failures="0" errors="0" '
            'uuid="b16e314e-4c58-4ea3-aaf4-b15797da71ce" timestamp="2026-12-23T22:38:16.229+09:00" time="0.100">\n'
            f'    <testsuite name="{suite}" tests="50" disabled="0" errors="0" failures="0">\n{"".join(cases)}'
            '    </testsuite>\n</testsuites>\n').encode()


OTHER = case("backend::tests::auto_increment_key")
GREEN = report(case(), OTHER)
# name: (report, green, what an output line says of the required test)
CASES = {
    "passed": (GREEN, True, None),
    "passed with output": (report(case(children="<system-out>o</system-out><system-err/><properties/>")), True, None),
    "not in the report": (report(OTHER), False, "did not run"),
    "a name under another binary": (report(case().replace(BINARY, "elidex-css"), OTHER), False, "did not run"),
    "passed on a retry": (report(case(children="<flakyFailure/>"), OTHER), False, "not a clean pass"),
    "failed": (report(case(children="<failure/>"), OTHER), False, "not a clean pass"),
    "failed with reruns": (report(case(children="<failure/><rerunFailure/>"), OTHER), False, "not a clean pass"),
    "an error": (report(case(children="<error/>"), OTHER), False, "not a clean pass"),
    "skipped": (report(case(children="<skipped/>"), OTHER), False, "not a clean pass"),
    "an unknown element": (report(case(children="<later/>"), OTHER), False, "not a clean pass"),
    "twice": (report(case(), case()), False, "in the report 2 times"),
}
# Red whether or not a row names a test.
BROKEN = {
    "missing": None,
    "empty": b"",
    "not XML": b"not xml",
    "truncated": GREEN[:-20],
    "no testcase": report(),
    "no clean pass": report(case(children="<failure/>")),
    "only a setup script": report(case(), suite="@setup-script:db"),
}


class Comparison(unittest.TestCase):
    def test_a_required_test(self):
        for state in ("live", "pending"):
            for name, (data, green, says) in CASES.items():
                with self.subTest(name, state=state):
                    passed, lines = gate_results.compare(table(state), data, "check", "Linux")
                    self.assertEqual(passed, green, lines)
                    self.assertIn("1 required", lines[0])
                    if says:
                        self.assertIn(f"RED: {TEST}: {says}", lines)

    def test_a_broken_report(self):
        for name, data in BROKEN.items():
            for rows in (table(), JOB.encode()):
                with self.subTest(name, rows=rows):
                    passed, lines = gate_results.compare(rows, data, "check", "Linux")
                    self.assertFalse(passed, lines)

    def test_no_row_names_a_test(self):
        passed, lines = gate_results.compare(JOB.encode(), GREEN, "check", "macOS")
        self.assertTrue(passed, lines)
        self.assertIn("0 required, 2 tests", lines[0])

    def test_a_test_of_another_job_is_not_required(self):
        rows = (table().replace(b'job = "check"', b'job = "other"')
                + JOB.replace('"check"', '"other"').encode())
        passed, lines = gate_results.compare(rows, report(OTHER), "check", "Linux")
        self.assertTrue(passed, lines)
        self.assertIn("0 required", lines[0])

    def test_a_job_or_leg_the_table_does_not_list(self):
        for job, leg in (("tools", "Linux"), ("check", "Windows")):
            with self.subTest(job=job, leg=leg):
                self.assertFalse(gate_results.compare(table(), GREEN, job, leg)[0])

    def test_a_table_that_breaks_a_form_rule(self):
        for data in (None, b"[", table().replace(b'"live"', b'"done"')):
            with self.subTest(data):
                passed, lines = gate_results.compare(data, GREEN, "check", "Linux")
                self.assertFalse(passed, lines)
                self.assertRegex(lines[1], "^F[1-9]:")


class Command(unittest.TestCase):
    def test_the_exit_status_and_the_two_files(self):
        with tempfile.TemporaryDirectory() as root:
            for path, data in ((gate_files.TABLE, table()), (gate_results.REPORT, GREEN)):
                os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
                with open(os.path.join(root, path), "wb") as f:
                    f.write(data)
            argv = ["--job", "check", "--leg", "Linux"]
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(gate_results.main(argv, root), 0)
                os.remove(os.path.join(root, gate_results.REPORT))
                self.assertEqual(gate_results.main(argv, root), 1)


if __name__ == "__main__":
    unittest.main()
