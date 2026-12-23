"""The pins W1 to W6 of the jobs that end with the comparison
(`gate_job_problems` / `nextest_problems` in
`python_suites_readers.py`): the workflow keeps running the comparison of the test results with the gate
table. Plan of record: docs/plans/2026-12-gc1-gate-table-and-known-failures.md (§4.5)."""

from __future__ import annotations

import unittest

from python_suites_fixtures import REPO
from python_suites_readers import gate_job_problems, nextest_problems

TABLE = """[[job]]
name = "check"
legs = { Linux = "ubuntu-latest", macOS = "macos-latest" }
"""
TEST_STEP = (
    "      - name: Run tests\n"
    "        run: cargo nextest run --workspace --all-features --profile ci\n"
)
PYTHON_STEP = (
    "      - uses: actions/setup-python@v7\n"
    "        with:\n"
    "          python-version-file: .tool-versions\n"
)
COMPARE_STEP = (
    "      - name: Compare\n"
    "        run: python scripts/gate_results.py --job check --leg ${{ runner.os }}\n"
)
CI = (
    "name: CI\n\njobs:\n"
    "  check:\n"
    "    name: Check\n"
    "    needs: changes\n"
    "    if: x\n"
    "    timeout-minutes: 20\n"
    "    strategy:\n"
    "      fail-fast: false\n"
    "      matrix:\n"
    "        os: [ubuntu-latest, macos-latest]\n"
    "    runs-on: ${{ matrix.os }}\n"
    "    steps:\n"
    "      - uses: actions/checkout@v6\n"
    + TEST_STEP
    + PYTHON_STEP
    + COMPARE_STEP
)
# pin: [(what to replace in CI, with what)]
EDITS = {
    "W1": [
        ("  check:\n", "  other:\n"),
        ("    if: x\n", "    if: x\n    continue-on-error: true\n"),
        ("    if: x\n", "    if: x\n    env:\n      A: b\n"),
        ("    if: x\n", "    if: x\n    defaults:\n      run:\n        shell: sh\n"),
        ("    if: x\n", "    if: x\n    container: alpine\n"),
        ("    steps:\n", "    steps:\n      - checkout\n"),
    ],
    "W2": [
        (TEST_STEP, ""),
        (TEST_STEP, TEST_STEP + TEST_STEP),
        ("--profile ci\n", "--profile ci cors\n"),
        ("--profile ci\n", "--profile ci || true\n"),
        (TEST_STEP, TEST_STEP + "        if: false\n"),
        (TEST_STEP, TEST_STEP + "        env:\n          A: b\n"),
    ],
    "W3": [
        (COMPARE_STEP, ""),
        (COMPARE_STEP, COMPARE_STEP + "        if: runner.os == 'Linux'\n"),
        (COMPARE_STEP, COMPARE_STEP + "      - name: After\n        run: echo\n"),
        ("${{ runner.os }}\n", "${{ runner.os }} || true\n"),
        ("--job check", "--job tools"),
        ("      - name: Compare\n        run:", "      - run:"),
        ("        run: python", "        run: |-\n          python"),
        (PYTHON_STEP, ""),
        (PYTHON_STEP, PYTHON_STEP + "        if: runner.os == 'Linux'\n"),
        ("python-version-file: .tool-versions", "python-version: 3.15"),
        (PYTHON_STEP, PYTHON_STEP + "      - name: Build\n        run: cargo build\n"),
    ],
    "W4": [
        ("fail-fast: false", "fail-fast: true"),
        ("      fail-fast: false\n", ""),
        ('fail-fast: false', 'fail-fast: "false"'),
        ("[ubuntu-latest, macos-latest]", "[ubuntu-latest]"),
        ("[ubuntu-latest, macos-latest]", "[ubuntu-latest, macos-latest, windows-latest]"),
        ("      matrix:\n", "      matrix:\n        exclude:\n          - os: macos-latest\n"),
        ("runs-on: ${{ matrix.os }}", "runs-on: ubuntu-latest"),
        ("actions/checkout@v6\n", "actions/checkout@v6\n        continue-on-error: true\n"),
        (COMPARE_STEP, COMPARE_STEP + "        continue-on-error: true\n"),
    ],
}
NEXTEST = (
    "[profile.default]\n"
    'slow-timeout = { period = "60s", terminate-after = 8 }\n'
    "[profile.ci]\n"
    "fail-fast = false\n"
    "[profile.ci.junit]\n"
    'path = "junit.xml"\n'
)
END = 'path = "junit.xml"\n'
# (what to replace in NEXTEST, with what, what a problem names)
NEXTEST_EDITS = [
    (END, 'path = "other.xml"\n', "junit.path"),
    ("[profile.ci.junit]\n" + END, "", "junit.path"),
    ("fail-fast = false\n", 'fail-fast = false\nrun-extra-args = ["--list"]\n', "profile.ci.run-extra-args"),
    (END, END + '[[profile.ci.scripts]]\nfilter = "all()"\nrun-wrapper = "x"\n', "profile.ci.scripts.[].run-wrapper"),
    (END, END + '[scripts.wrapper.x]\ncommand = "true"\n', "scripts.wrapper.x.command"),
    ("fail-fast = false\n", "fail-fast = false\nretries = 2\n", "profile.ci.retries"),
    (END, END + "[profile.other]\nfail-fast = false\n", "profile.other.fail-fast"),
    ("terminate-after = 8 }", 'terminate-after = 8, on-timeout = "pass" }', "profile.default.slow-timeout.on-timeout"),
    (END, END + '[[profile.default.overrides]]\nfilter = "all()"\n', "profile.default.overrides.[].filter"),
    ("fail-fast = false\n", 'fail-fast = false\ndefault-filter = "all()"\n', "profile.ci.default-filter"),
]


class TestGateJobPins(unittest.TestCase):
    def assertPin(self, pin, problems):
        self.assertTrue(any(p.startswith(pin + ":") for p in problems), f"{pin} not in {problems}")

    def test_W1_to_W4_red_cases(self):
        self.assertEqual(gate_job_problems(CI, TABLE), [])
        for pin, edits in EDITS.items():
            for old, new in edits:
                with self.subTest(pin, old=old, new=new):
                    self.assertIn(old, CI)
                    self.assertPin(pin, gate_job_problems(CI.replace(old, new, 1), TABLE))

    def test_W4_a_leg_missing_from_the_table(self):
        self.assertPin("W4", gate_job_problems(CI, TABLE.replace(', macOS = "macos-latest"', "")))

    def test_W5(self):
        self.assertEqual(nextest_problems(NEXTEST), [])
        for old, new, named in NEXTEST_EDITS:
            with self.subTest(old=old, new=new):
                self.assertIn(old, NEXTEST)
                problems = nextest_problems(NEXTEST.replace(old, new, 1))
                self.assertPin("W5", problems)
                self.assertTrue(any(named in p for p in problems), f"{named} not in {problems}")

    def test_W6(self):
        for table in ("", TABLE.replace('"check"', '"tools"')):
            with self.subTest(table):
                self.assertPin("W6", gate_job_problems(CI, table))

    def test_the_live_files(self):
        def read(path):
            return (REPO / path).read_text(encoding="utf-8")

        self.assertEqual(gate_job_problems(read(".github/workflows/ci.yml"), read("gates/table.toml")), [])
        self.assertEqual(nextest_problems(read(".config/nextest.toml")), [])


if __name__ == "__main__":
    unittest.main()
