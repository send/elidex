"""Control S16 for `scripts/ci_scope.py`: the mise version note (plan of record:
docs/plans/2026-12-doc-changed-ci-scope-change-set.md, 4.6 and 5.1). `mise --version` is compared with the
top-level `min_version` of `mise.toml`; a differing release is one note line after the decision line, and
the exit status and the decision are what they are without it. A fake `mise` and `git` on a PATH of its own,
scratch repositories from `scripts/test_ci_scope.py`. A separate file because `test_ci_scope.py` is near
1000 lines. No control waits on a clock.
"""

import contextlib
import io
import os
import shutil
import unittest

import ci_scope
from test_ci_scope import FILTER_PATH, FILTER, REPO, Runner, Tmp

MEASURED = "2026.12.5"
MISE_TOML = 'min_version = "%s"\n\n[tasks.x]\nrun = "y"\nmin_version = "9.9.9"\n' % MEASURED


class TestS16MiseVersionNote(Tmp):
    """S16: `mise --version` against `min_version` of `mise.toml`: a differing release is one note line, and
    the status and the decision line are what they are without it (tier 2: a fake `mise` on PATH)."""

    def ready(self, name="n"):
        r = self.repo(name)
        r.commit("F", {FILTER_PATH: FILTER, "crates/p.rs": "0\n", "doc.md": "0\n", "mise.toml": MISE_TOML})
        r.set_local(r.out("rev-parse", "HEAD"))
        r.git("checkout", "-q", "-b", "feat")
        r.commit("c", {"doc.md": "1\n"})
        return r

    def bindir(self, name, version_output):
        """A PATH directory with `git` and, when `version_output` is not None, a fake `mise`."""
        d = os.path.join(self.tmp, "bin-" + name)
        os.makedirs(d)
        os.symlink(shutil.which("git", path=os.environ.get("PATH")), os.path.join(d, "git"))
        if version_output is not None:
            path = os.path.join(d, "mise")
            with open(path, "w") as f:
                f.write('#!/bin/sh\ncase "$1" in --version) echo "%s"; exit 0;; esac\nexit 9\n' % version_output)
            os.chmod(path, 0o755)
        return d

    def run_main(self, r, bindir, extra=()):
        env = dict(r.env, PATH=bindir)
        runner, err = Runner(), io.StringIO()
        with contextlib.redirect_stderr(err):
            status = ci_scope.main(["--root", r.root] + list(extra), env, runner)
        return status, [ln for ln in err.getvalue().split("\n") if ln], runner

    def test_the_measured_release_prints_no_note(self):
        r = self.ready()
        status, lines, _ = self.run_main(r, self.bindir("same", MEASURED + " macos-arm64 (2026-12-01)"))
        self.assertEqual(status, 0)
        self.assertEqual([ln for ln in lines if "note:" in ln], [])
        self.assertTrue(lines[0].startswith("ci-scope: rust=false config=false"), lines)

    def test_a_different_release_prints_one_note_and_changes_nothing(self):
        r = self.ready()
        for extra in ((), ("--print",)):
            tag = "".join(extra)
            same = self.run_main(r, self.bindir("same" + tag, MEASURED + " macos-arm64 (2026-12-01)"), extra)
            other = self.run_main(r, self.bindir("other" + tag, "2027.1.0 macos-arm64 (2027-01-01)"), extra)
            notes = [ln for ln in other[1] if "note:" in ln]
            self.assertEqual(len(notes), 1, other[1])
            self.assertIn("mise 2027.1.0 is not the release E1 was measured on (%s)" % MEASURED, notes[0])
            self.assertEqual(other[0], same[0])  # the status
            self.assertEqual([ln for ln in other[1] if ln != notes[0]], same[1])  # the decision line and the rest

    def test_no_mise_is_unknown(self):
        r = self.ready()
        status, lines, _ = self.run_main(r, self.bindir("none", None))
        notes = [ln for ln in lines if "note:" in ln]
        self.assertEqual(status, 0)
        self.assertEqual(len(notes), 1, lines)
        self.assertIn("mise unknown is not the release", notes[0])

    def test_an_empty_or_failing_mise_is_unknown(self):
        r = self.ready()
        for name, out in (("empty", ""), ("fail", None)):
            d = self.bindir(name, "x" if out is None else out)
            if out is None:
                with open(os.path.join(d, "mise"), "w") as f:
                    f.write("#!/bin/sh\necho %s\nexit 1\n" % MEASURED)
            lines = self.run_main(r, d)[1]
            self.assertEqual(len([ln for ln in lines if "mise unknown" in ln]), 1, (name, lines))

    def test_measured_release_reader(self):
        r = self.repo("m")
        for text, want in (
            (MISE_TOML, MEASURED),
            ('# c\nmin_version = "1.2.3"  # why\n[x]\n', "1.2.3"),
            ('[tasks.x]\nmin_version = "9"\n', None),
            ("min_version = 5\n", None),
            ("", None),
        ):
            r.write("mise.toml", text)
            self.assertEqual(ci_scope.measured_mise_version(r.root), want, text)
        os.unlink(os.path.join(r.root, "mise.toml"))
        self.assertIsNone(ci_scope.measured_mise_version(r.root))

    def test_an_unreadable_measured_release_is_unknown_in_the_note(self):
        r = self.ready()
        r.write("mise.toml", "")
        lines = self.run_main(r, self.bindir("nm", MEASURED))[1]
        notes = [ln for ln in lines if "note:" in ln]
        self.assertEqual(len(notes), 1, lines)
        self.assertIn("(unknown)", notes[0])

    def test_the_live_mise_toml_names_a_release(self):
        self.assertRegex(ci_scope.measured_mise_version(REPO) or "", r"^\d+\.\d+\.\d+")


if __name__ == "__main__":
    unittest.main()
