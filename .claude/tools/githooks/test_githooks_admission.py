"""Control tests for II9's admission in the elidex pre-push hook: pins O1-O4 of
docs/plans/2026-12-python-pin-pr2a-prepush-ratchet-launch.md §6, class PrePushAdmission (the kept shape is
docs/plans/2026-12-tooling-review.md §2.1: per rule one case that stops what must be stopped and one that passes what must
pass, on the environment's one bash). Split out of test_githooks.py (the ref rules, the ratchet's exit mapping and the
pre-commit hook stay there); the shared fixtures and the case model are in githooks_testlib.py.

Tier (PM 1662/1664): (2)/(3) — githooks are an early net; main-protection and CI are the final stop.
Stated limits (not tested): a verdict that changes with inherited shell state (BASH_ENV, SHELLOPTS, BASHOPTS, exported
functions, TMOUT); differences between bash 3.2, bash 5.x and dash; an environment whose PATH lacks cat / tail / head / rm;
an environment that fakes history or paths (replace refs, info/grafts, pathspec variables); tmp leftovers after a signal
(TERM / INT); a one-line mutant of a hook's text that survives.
AI-guard: from <incidents: #810 P1a, #883 PR-2a>; review on 2027-03-09.
"""
import importlib.util
import os
import re
import shutil
import unittest

import unittest

_spec = importlib.util.spec_from_file_location("githooks_testlib", os.path.join(os.path.dirname(os.path.abspath(__file__)), "githooks_testlib.py"))
lib = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(lib)


class Base(lib.Base, unittest.TestCase):
    pass


RATCHET = lib.RATCHET
SCRIPTS = lib.SCRIPTS
failed = lib.failed
read = lib.read
H = lib.H
PIN_FILE = lib.PIN_FILE

W_TAIL = "the ECS-mission ratchet did not run (the CI tools job still runs it)."
END_MARK = "elidex pre-push: end of "  # the hook's end mark of <tmp>/admit.err (§4.3), up to its <tmp>
O2_CAUSE = "warning: python3 here is not the pin's version (the reader's lines above; the pin files they name are the hook's temporary copy of "
WORKTREE_REMEDY = "To run it at push: `mise install` in "
EXIT1 = "python-pin: exit 1"
REFUSED = H.refused_versions(lib.PIN)


class PrePushAdmission(Base):
    """II9 as amended by the PR-2a plan (§4.2-§4.4): O1-O4, one case each, on the bash the hook runs under on PATH.
    Every case's child has the githooks fake `python3` first on PATH (the pin helper's fake behind it, on the pin unless a
    case sets another version) and the scratch's TMPDIR, which must be empty after the hook."""

    def pushed(self, t, files=None):
        sc = self.scratch(files)
        sc.direct("pre-push", t)
        return sc

    def pinned(self, sc, files):
        """A commit on the scratch's main (not pushed) holding `files` (exact bytes): its sha, for ELIDEX_GITHOOKS_COMMIT."""
        for path, text in files.items():
            with open(os.path.join(sc.repo, path), "wb") as f:
                f.write(text.encode("utf-8"))
        sc.git(sc.repo, "add", "-A")
        return sc.commit(sc.repo, "pinned", rev=True)

    def admitted_push(self, t):
        """O1's push: (rc, stderr, failed checks)."""
        sc = self.pushed(t)
        for k in lib.iso.SHELL_STATE:  # the push's environment carries no startup file; clean_env drops them
            assert k not in sc.sb.env, k
        c1 = sc.commit(sc.wt, "c1", rev=True)
        c2 = sc.commit(sc.wt, "c2", rev=True)
        sc.git(sc.wt, "tag", "t1", c1)
        sc.git(sc.wt, "tag", "t2", c2)
        py = shutil.which("python3", path=sc.path)
        rc, err = sc.push("wtb", "t1", "t2")
        log, calls = sc.py_log(), sc.calls()
        tail = "/scripts/python_pin.py"
        tmp = log[0][-1][:-len(tail)] if log and log[0][-1].endswith(tail) else None
        out = failed(
            ("python3 resolved to %s, not the githooks fake" % py, py == os.path.join(sc.pyfake, "python3")),
            ("the admission argv %r is not READER_LAUNCH + <tmp>%s" % (log[:1], tail),
             tmp is not None and os.path.dirname(tmp) == sc.tmpd and log[0] == [py] + list(H.READER_LAUNCH) + [tmp + tail]),
            ("the launches %r are not one path launch per distinct sha" % log[1:],
             tmp is not None and sorted(log[1:]) == sorted([py, "-I", tmp + "/" + RATCHET, "--rev", c] for c in (c1, c2))),
            ("the stub ratchet's log %r does not hold each sha once" % calls, sorted(calls) == sorted("--rev " + c for c in (c1, c2))),
            ("the hook's text spells a version", re.search(r"\d+\.\d+\.\d+", t) is None),
            ("the hook left %r under TMPDIR" % sc.tmp_left(), not sc.tmp_left()))
        return rc, err, out

    def test_o1_admitted(self):  # O1 (H1): the pin's version is admitted and the ratchet runs per distinct sha
        self.row(SCRIPTS["pre-push"], {"admitted": (self.admitted_push, None)})

    def refused(self, versions):
        """H2's case."""
        def case(t):
            sc = self.pushed(t)
            env, isolation = sc.isolated()
            main = sc.git(sc.repo, "rev-parse", "refs/remotes/origin/main")
            out, rc, err = [], 0, ""
            for spec, shown, level in versions:
                H.write_fake_python3(sc.helper, spec)
                sc.commit(sc.wt, "c " + spec)
                rc, err = sc.push("wtb", env=env)
                w = err.find(O2_CAUSE + main + ")")
                detail = err.find("python-pin: running: %s %s" % (shown, level))  # the reader's own refusal, not just its exit line
                out += failed(("%s: rc %d" % (spec, rc), rc == 0), ("%s: no W with the O2 cause" % spec, w >= 0),
                              ("%s: the reader's exit line is not before W" % spec, 0 <= err.find(EXIT1) < w),
                              ("%s: the reader's refusal detail is not before its exit line" % spec, 0 <= detail < err.find(EXIT1)),
                              ("%s: no worktree remedy" % spec, WORKTREE_REMEDY + sc.wt + "," in err),
                              ("%s: the end mark shown" % spec, END_MARK not in err),
                              ("%s: the ratchet ran" % spec, not sc.calls()), ("%s: TMPDIR not empty" % spec, not sc.tmp_left()))
            return rc, err, out + isolation()
        return case


    def test_o2_version_mismatch(self):  # O2 (H2): a refused version warns and the push goes through
        self.row(SCRIPTS["pre-push"], {"refused": (self.refused(REFUSED[:1]), None)})

    # H3 / H4 / H5 / H6 -------------------------------------------------------------------------------------------------
    def cannot_start(self, form):
        def case(t):
            sc = self.pushed(t)
            sc.commit(sc.wt, "c")
            log = os.path.join(sc.root, "form-python3.log")
            runs = 0
            if form in ("no python3", "control"):
                b = sc.restricted_bin()
                exec_path = sc.sb.run(["git", "--exec-path"], sc.root, repo=False)[1].strip()
                self.assertIsNone(shutil.which("python3", path=b + os.pathsep + exec_path))
                rc, err = sc.push("wtb", env={"PATH": b + (os.pathsep + sc.pyfake if form == "control" else "")})
                if form == "control":
                    calls = sc.calls()
                    return rc, err, failed(("not judged on the pin: %r" % calls, len(calls) == 1), ("TMPDIR not empty", not sc.tmp_left()))
                want = "there is no python3 on PATH"
            elif form == "relative":
                os.makedirs(os.path.join(sc.wt, "b"))  # `b/python3` under the hook's cwd; run, it would exit 0 saying nothing (O6)
                iso.Sandbox.write_exe(os.path.join(sc.wt, "b", "python3"), '#!/bin/sh\necho "$*" >> "%s"\n' % log)
                rc, err = sc.push("wtb", env={"PATH": "b" + os.pathsep + sc.path})
                want = "command -v python3 answered 'b/python3', not an absolute path"
            else:
                env = sc.fake("python3", '#!/bin/sh\necho "$*" >> "%s"\nexit 1\n' % log)
                rc, err = sc.push("wtb", env=env)
                want = "python3 (%s) cannot start here, or did not reach the pin's reader (exit 1)" % os.path.join(sc.root, "fake-python3", "python3")
                runs = 1
            ran = len(read(log).splitlines()) if os.path.exists(log) else 0
            return rc, err, failed(("no W with %r" % want, want in err and W_TAIL in err), ("the ratchet ran", not sc.calls()),
                                   ("the githooks fake ran", not sc.py_log()), ("the form's python3 ran %d times" % ran, ran == runs),
                                   ("TMPDIR not empty", not sc.tmp_left()))
        return case


    def test_o3_cannot_start(self):  # O3 (H3): no python3 on PATH warns and the push goes through
        self.row(SCRIPTS["pre-push"], {"no python3": (self.cannot_start("no python3"), None)})

    def test_o4_pin_file_error(self):  # O4 (H4): a malformed pin file at the pinned commit is rejected
        def run(t):
            sc = self.pushed(t)
            sc.commit(sc.wt, "c")
            hook = sc.under_test("pre-push", t)
            text = H.RED_PIN_TEXTS[0][0]
            c = self.pinned(sc, {PIN_FILE: text})
            rc, err = sc.run_hook(hook, env={"ELIDEX_GITHOOKS_COMMIT": c})
            return rc, err, failed(("not rejected (rc %d)" % rc, rc != 0),
                                   ("the pin file of the commit not named", "the pin file of %s is malformed or unreadable" % c in err),
                                   ("the ratchet ran", not sc.calls()), ("TMPDIR not empty", not sc.tmp_left()))

        self.row(SCRIPTS["pre-push"], {"red pin": (run, "malformed or unreadable")})


if __name__ == "__main__":
    unittest.main()
