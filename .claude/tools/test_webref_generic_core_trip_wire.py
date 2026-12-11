"""Smoke for webref-generic-core-trip-wire.sh: the wire runs, one known red, one known green.

docs/plans/2026-12-tooling-review.md row C3, Q7 and §5 PR-4: the wire stays in CI (a check a
human-written change needs too; tier (3) by the tooling-layer rule), while its old
self-verification (controls, mutation records, a mutant generator, fixtures) was AI-grade
assurance and was cut to this.  The fixtures are the old controls'
green case (clean content under the scope) and their `CONTROL_TOOLS` red case (a
`.claude/tools/<lane>/<file>` host path in a file under the scope).

A plain unittest member that runs the wire as a subprocess in `--selftest` mode over a git
repository built in a tempdir.  Facts it keeps from the command-shaped contract in
scripts/python-suites.sh:
  - names the command's file in ONE string constant (WIRE, a name beside this file);
  - runs it through bash, the way scripts/trip-wires.sh does (`bash "$w"`);
  - decodes the output as UTF-8 explicitly (`encoding="utf-8"`);
  - stays offline (git runs locally, with the user's and the system's git config ignored).
"""

import os
import subprocess
import tempfile
import unittest

WIRE = "webref-generic-core-trip-wire.sh"
HERE = os.path.dirname(os.path.abspath(__file__))
SCOPE = ".claude/tools/_webref"
CLEAN = "a label map and nothing that looks like a host path\n"
RED = "see .claude/tools/some-lane/artifact.tsv\n"


def _env():
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env["GIT_CONFIG_GLOBAL"] = os.devnull
    env["GIT_CONFIG_NOSYSTEM"] = "1"
    return env


def _run(content):
    env = _env()
    with tempfile.TemporaryDirectory() as root:
        path = os.path.join(root, SCOPE, "cli.py")
        os.makedirs(os.path.dirname(path))
        with open(path, "w", encoding="utf-8") as f:
            f.write(content)
        for argv in (
            ["init", "-q"],
            ["add", "-A"],
            ["-c", "user.name=x", "-c", "user.email=x@invalid", "commit", "-q", "-m", "fixture"],
        ):
            subprocess.run(["git", "-C", root] + argv, check=True, env=env, stdout=subprocess.DEVNULL)
        return subprocess.run(
            ["bash", os.path.join(HERE, WIRE), "--selftest", root, SCOPE],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            encoding="utf-8",
            env=env,
        )


class WebrefGenericCoreTripWireSmoke(unittest.TestCase):
    def test_clean_scope_exits_0_and_passes(self):
        proc = _run(CLEAN)
        self.assertEqual(proc.returncode, 0, proc.stdout)
        self.assertIn("PASSED", proc.stdout)

    def test_host_path_exits_1_and_names_the_hit(self):
        proc = _run(RED)
        self.assertEqual(proc.returncode, 1, proc.stdout)
        self.assertIn(".claude/tools/some-lane/artifact.tsv", proc.stdout)


if __name__ == "__main__":
    unittest.main()
