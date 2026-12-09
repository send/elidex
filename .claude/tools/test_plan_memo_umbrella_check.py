"""Smoke for plan-memo-umbrella-check.py: the checker runs, one known red, one known green.

docs/plans/2026-12-tooling-review.md row A2 and §5 PR-3: the checker is an AI-side tool whose
failures cannot reach the engine (tier (3)), so its old self-test (controls and mutants) was
cut to this.  The fixtures are the base memo of the deleted self-test's case builder and its
POSITIVE case "(cell) a `Deps` cell naming a row is still an edge" (`d9z="**7z**"`, the umbrella row).
AI-guard: from <incidents: #506, #510>; review on 2027-03-09.

A plain unittest member that runs the checker as a subprocess.  Facts it keeps from the old
command-shaped contract in scripts/python-suites.sh:
  - names the command's file by path, as ONE string constant (CHECKER);
  - runs it through sys.executable, no -I / -E / -S, in a copy of os.environ that sets only
    the non-regime key PYTHONDONTWRITEBYTECODE;
  - decodes the output as UTF-8 explicitly (`encoding="utf-8"`);
  - stays offline (the checker reads local files only; the memos are built in a tempdir).
"""

import os
import subprocess
import sys
import tempfile
import unittest

CHECKER = "plan-memo-umbrella-check.py"
HERE = os.path.dirname(os.path.abspath(__file__))

# A minimal memo carrying every table schema the checker parses.  `@D9Z@` is the one cell a
# case varies (the Deps cell of the umbrella row).
MEMO = """# fixture

## §0.5 Spec citation table

| ID | Citation | Anchor | Used by |
|---|---|---|---|
| [C1] | ECMA-262 §1 X | `#a` | — |

## §4 Stubs

| Site | Syntax | Emits | Observable | Tier | Slice |
|---|---|---|---|---|---|
| `x.rs` | `a` | nothing | none | T1 | 7z |

## §5. Slice plan

| # | Slice | Primary module(s) | Slot | Tier | Deps |
|---|---|---|---|---|---|
| **9z** | **UMBRELLA, not a terminal unit.** charter. | `a.rs` | — | T1 | @D9Z@ |
| **7z** | Terminal. Acceptance: the probe must return 3. | `b.rs` | — | T1 | — |

## §8. Slot ledger changes at landing

| Slot | Why deferred | Trigger | Re-eval |
|---|---|---|---|
| `#11-zz-alpha` | **UMBRELLA, not a terminal unit.** why. | now | 2026-12-31 |
| `#11-zz-beta` | Terminal. why. | now | 2026-12-31 |
"""


def _run(deps):
    env = dict(os.environ)
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    with tempfile.TemporaryDirectory() as d:
        memo = os.path.join(d, "memo.md")
        with open(memo, "w", encoding="utf-8") as f:
            f.write(MEMO.replace("@D9Z@", deps) + "\n")
        return subprocess.run(
            [sys.executable, os.path.join(HERE, CHECKER), memo],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            encoding="utf-8",
            env=env,
        )


class PlanMemoUmbrellaCheckSmoke(unittest.TestCase):
    def test_green_memo_exits_0(self):
        proc = _run("—")
        self.assertEqual(proc.returncode, 0, proc.stdout)

    def test_red_memo_exits_1_and_names_the_violation(self):
        proc = _run("**9z**")
        self.assertEqual(proc.returncode, 1, proc.stdout)
        self.assertIn("umbrella row '9z' carries a Deps edge", proc.stdout)


if __name__ == "__main__":
    unittest.main()
