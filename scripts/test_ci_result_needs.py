"""Pins the `ci-result` job ("CI result") of `.github/workflows/ci.yml`.

`ci-result` is the aggregate a required-status-check rule can name: it passes
when every job it `needs:` passed or was skipped. A job missing from its
`needs:` is never read, so that job's failure would leave "CI result" green.
These pins turn the rule "`needs:` lists every other job" into a check, and
keep `if: always()` (without it the aggregate is skipped, not failed, when a
job it needs fails). Reads `ci.yml` through the text reader in
`python_suites_readers.py`.
"""

from __future__ import annotations

import unittest

from python_suites_fixtures import REPO
from python_suites_readers import Workflow

AGGREGATE = "ci-result"


def ci_result_problems(text):
    """The defects of the aggregate job in a workflow text, as strings."""
    wf = Workflow(text)
    job = wf.job(AGGREGATE)
    if job is None:
        return ["no %r job" % AGGREGATE]
    problems = []
    needs = job.get("needs")
    listed = [needs] if isinstance(needs, str) else list(needs or [])
    others = set(wf.jobs) - {AGGREGATE}
    missing = sorted(others - set(listed))
    unknown = sorted(set(listed) - others)
    if missing:
        problems.append("needs: is missing %s" % ", ".join(missing))
    if unknown:
        problems.append("needs: names no such job %s" % ", ".join(unknown))
    if str(job.get("if")) != "always()":
        problems.append("if: is not always()")
    return problems


ON = "on:\n  push:\n    branches: [main]\n"


def workflow(jobs):
    return "name: CI\n\n" + ON + "\njobs:\n" + jobs


def job(name, extra=""):
    return "  %s:\n    runs-on: ubuntu-latest\n%s    steps:\n      - run: \"true\"\n" % (name, extra)


AGG_OK = job(AGGREGATE, "    if: always()\n    needs: [a, b]\n")


class CiResultNeeds(unittest.TestCase):
    def test_live_ci_yml(self):
        text = (REPO / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        self.assertEqual(ci_result_problems(text), [])

    def test_fixture_clean(self):
        self.assertEqual(ci_result_problems(workflow(job("a") + job("b") + AGG_OK)), [])

    def test_job_missing_from_needs_is_red(self):
        # The defect the pin exists for: a job added without adding it to needs:.
        text = workflow(job("a") + job("b") + job("c") + AGG_OK)
        self.assertEqual(ci_result_problems(text), ["needs: is missing c"])

    def test_needs_naming_no_job_is_red(self):
        text = workflow(job("a") + job(AGGREGATE, "    if: always()\n    needs: [a, b]\n"))
        self.assertEqual(ci_result_problems(text), ["needs: names no such job b"])

    def test_without_always_is_red(self):
        text = workflow(job("a") + job("b") + job(AGGREGATE, "    needs: [a, b]\n"))
        self.assertEqual(ci_result_problems(text), ["if: is not always()"])

    def test_absent_aggregate_is_red(self):
        self.assertEqual(ci_result_problems(workflow(job("a"))), ["no 'ci-result' job"])


if __name__ == "__main__":
    unittest.main()
