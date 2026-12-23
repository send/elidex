"""The comparison, the last step of a job of the gate table: every test the table requires of the job
passed in this run's report.
The table is read and checked by `scripts/gate_files.py`; the report is nextest's JUnit file.

A test passed when it is in the report once and its `<testcase>` has no child but `HARMLESS`. Required
are the tests that a row of any state assigns to the job; there is no exemption.
"""

import argparse
import collections
import os
import sys
import xml.etree.ElementTree as ET

import gate_files

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# Written by `[profile.ci.junit]` of the nextest configuration.
REPORT = "target/nextest/ci/junit.xml"
# A closed list: any other child, one that nextest adds later included, is not a pass.
HARMLESS = {"system-out", "system-err", "properties"}
# nextest lists a setup script as a suite of its own; it is no test.
SETUP_SCRIPT = "@setup-script:"


def results(report):
    """{test ID: [clean pass?, one per appearance]} of the report's bytes."""
    out = collections.defaultdict(list)
    for suite in ET.fromstring(report).findall("testsuite"):
        if suite.get("name", "").startswith(SETUP_SCRIPT):
            continue
        for case in suite.findall("testcase"):
            out[f"{case.get('classname')} {case.get('name')}"].append(all(child.tag in HARMLESS for child in case))
    return out


def compare(table, report, job, leg):
    """(passed, report lines) for the bytes of the table and of the report (None: a missing file)."""
    head = f"gate results: job {job}, leg {leg}"
    problems = gate_files.problems(table, b"", b"", ())
    if problems:
        return False, [head] + problems
    document = gate_files.read_table(table)
    legs = {entry["name"]: entry["legs"] for entry in document["job"]}
    if leg not in legs.get(job, {}):
        return False, [f"{head}: the table has no such job and leg"]
    if report is None:
        return False, [f"{head}: there is no report at {REPORT}"]
    try:
        found = results(report)
    except ET.ParseError as e:
        return False, [f"{head}: the report is not XML: {e}"]
    required = sorted({check["test"] for row in document["row"] for check in row.get("checks", []) if check["job"] == job})
    count = sum(map(len, found.values()))
    lines = [f"{head}: {len(required)} required, {count} tests in the report"]
    if not any(map(any, found.values())):
        lines.append("RED: the report holds no clean pass")
    for test in required:
        passes = found.get(test, [])
        if not passes:
            lines.append(f"RED: {test}: did not run")
        elif len(passes) > 1:
            lines.append(f"RED: {test}: in the report {len(passes)} times")
        elif not passes[0]:
            lines.append(f"RED: {test}: not a clean pass")
    return len(lines) == 1, lines


def main(argv, root=REPO):
    parser = argparse.ArgumentParser(description="compare this run's test report with the gate table")
    parser.add_argument("--job", required=True)
    parser.add_argument("--leg", required=True)
    args = parser.parse_args(argv)
    table, report = (gate_files.read_bytes(os.path.join(root, path)) for path in (gate_files.TABLE, REPORT))
    passed, lines = compare(table, report, args.job, args.leg)
    print("\n".join(lines))
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
