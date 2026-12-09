"""Control tests for the elidex pre-push and pre-commit hooks (docs/plans/2026-11-agent-neutral-git-guards-p1a.md
§4.6 and the P1a rows of §6 for II1-II9 and VI1-VI5; the kept shape is docs/plans/2026-12-tooling-review.md §2.1: per
rule one case that stops what must be stopped and one that passes what must pass, on the environment's one bash).
II9's admission and path launch are in test_githooks_admission.py. The shim, installer and isolation rows are in
test_githooks_install.py, the ratchet's `--rev` rows in test_ecs_mission_ratchet_rev.py; the shared fixtures and the
case model are in githooks_testlib.py. Hooks run with git's exec-path first on PATH (measured, memo §3.2), so a case that needs a
fake `git` runs the script directly.

Tier (PM 1662/1664): (2)/(3) — githooks are an early net; main-protection and CI are the final stop.
Stated limits (not tested): a verdict that changes with inherited shell state (BASH_ENV, SHELLOPTS, BASHOPTS, exported
functions, TMOUT); differences between bash 3.2, bash 5.x and dash; an environment whose PATH lacks cat / tail / head / rm;
an environment that fakes history or paths (replace refs, info/grafts, pathspec variables); tmp leftovers after a signal
(TERM / INT); a one-line mutant of a hook's text that survives.
AI-guard: from <incidents: #810 P1a, #883 PR-2a>; review on 2027-03-09.
"""
import importlib.util
import os
import unittest

_spec = importlib.util.spec_from_file_location("githooks_testlib", os.path.join(os.path.dirname(os.path.abspath(__file__)), "githooks_testlib.py"))
lib = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(lib)
BAD = lib.BAD
GOOD = lib.GOOD
ALLOW = lib.ALLOW


class Base(lib.Base, unittest.TestCase):
    pass


LINE = lib.LINE
RATCHET = lib.RATCHET
SCRIPTS = lib.SCRIPTS
TOP = lib.TOP
failed = lib.failed
read = lib.read


class PrePushRefRules(Base):
    """II1-II8: the script under test as the hook, real pushes into a local bare remote."""

    def pushed(self, text):
        sc = self.scratch()
        sc.direct("pre-push", text)
        return sc

    def test_ii3_new_ref(self):
        self.row(SCRIPTS["pre-push"], {"new branch": (lambda t: self.pushed(t).push("wtb"), None)})

    def test_ii5_fast_forward(self):
        def ff(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            sc.commit(sc.wt, "c")
            return sc.push("wtb")

        def forced(t):
            sc = self.pushed(t)
            rc, err = sc.force_back("wtb")
            return rc, err, failed(("the remote branch was moved back", sc.remote_sha("refs/heads/wtb") != sc.git(sc.wt, "rev-parse", "HEAD")))

        self.row(SCRIPTS["pre-push"], {"ff": (ff, None), "forced": (forced, "[fast-forward]")})

    def test_ii4_delete(self):
        def delete(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            rc, err = sc.push("--delete", "wtb")
            return rc, err, failed(("the remote branch is gone", sc.remote_sha("refs/heads/wtb")))

        self.row(SCRIPTS["pre-push"], {"delete current": (delete, "[delete]")})

    def test_ii2_branch(self):
        def current(t):
            return self.pushed(t).push("refs/heads/wtb")

        def other_local(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "branch", "side")
            return sc.push("side")

        self.row(SCRIPTS["pre-push"], {"current": (current, None), "other local branch": (other_local, "[branch]")})

    def test_ii2_detached(self):
        def detached(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "--detach")
            sc.commit(sc.wt, "d")
            return sc.push("HEAD:refs/heads/x")

        self.row(SCRIPTS["pre-push"], {"detached push": (detached, None)})

    def test_ii1_main(self):
        def domain(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "-b", "domain")
            return sc.push("domain")

        def from_main(t):
            sc = self.pushed(t)
            sc.commit(sc.repo, "on main")
            return sc.push("main", cwd=sc.repo)

        self.row(SCRIPTS["pre-push"], {"domain": (domain, None), "from main": (from_main, "[main]")})

    def test_ii6_several_refs(self):
        def good_and_bad(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            before = sc.remote_sha("refs/heads/wtb")
            sc.commit(sc.wt, "c")
            rc, err = sc.push("wtb", "HEAD:other")
            return rc, err, failed(("a ref changed on the remote", sc.remote_sha("refs/heads/wtb") == before),
                                   ("the bad ref was created", sc.remote_sha("refs/heads/other") is None))

        self.row(SCRIPTS["pre-push"], {"one good one bad": (good_and_bad, "[branch]")})

    def test_ii8_empty_push(self):
        def up_to_date(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            self.assertEqual(len(sc.calls()), 1)
            rc, err = sc.push("wtb")
            return rc, err, failed(("the ratchet ran on an empty push", not sc.calls()))

        self.row(SCRIPTS["pre-push"], {"up to date": (up_to_date, None)})


class PrePushRatchet(Base):
    """II9 with the stub ratchet on the scratch's origin/main."""

    def setup_two(self, t, files=None):
        sc = self.scratch(files)
        sc.direct("pre-push", t)
        c1 = sc.commit(sc.wt, "c1", rev=True)
        sc.commit(sc.wt, "c2")
        return sc, c1

    def test_ii9_ratchet(self):
        def recorded(t):
            sc, c1 = self.setup_two(t)
            sc.git(sc.wt, "tag", "tt", "HEAD~1")
            rc, err = sc.push("HEAD~1:refs/heads/wtb", "tt")
            calls = sc.calls()
            return rc, err, failed(("ratchet calls %r, not just --rev of the line" % calls, calls == ["--rev " + c1]))

        def finding(t):
            return self.setup_two(t)[0].push("wtb", env={"STUB_RATCHET_EXIT": "1"})

        self.row(SCRIPTS["pre-push"], {"exit 0, --rev of the line": (recorded, None), "exit 1": (finding, "finding")})

    def test_ii9_real_ratchet_real_call_shape(self):  # the hook's own call, the real ratchet, once
        real = read(os.path.join(TOP, RATCHET))

        def clean(t):
            sc = self.scratch({RATCHET: real, ALLOW: "# header\n"})
            sc.commit(sc.wt, "c", {"a.md": "ok\n"})
            return sc.run_hook(sc.under_test("pre-push", t))

        self.row(SCRIPTS["pre-push"], {"clean": (clean, None)})


class PreCommit(Base):
    """VI1, VI3, VI5, D10: the script under test as the hook, real commits in the main worktree
    (a plain commit there hands the hook the relative GIT_INDEX_FILE)."""

    def repo(self, t):
        sc = self.scratch()
        sc.direct("pre-commit", t)
        return sc

    def staged(self, t, files, after=None, env=None):
        sc = self.repo(t)
        sc.write(sc.repo, files)
        sc.git(sc.repo, "add", "-A")
        if after:
            sc.write(sc.repo, after)
        return sc.commit_rc(cwd=sc.repo, env=env)

    def test_vi1_index(self):
        cases = {"blob formatted, file not": (lambda t: self.staged(t, {"b.rs": GOOD}, {"b.rs": BAD}), None),
                 "blob not formatted, file is": (lambda t: self.staged(t, {"b.rs": BAD}, {"b.rs": GOOD}), "b.rs")}
        self.row(SCRIPTS["pre-commit"], cases)

    def test_vi3_opt_out(self):
        def opt(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"b.rs": BAD})
            sc.git(sc.repo, "add", "b.rs")
            rc, err = sc.commit_rc(cwd=sc.repo, env={"ELIDEX_FMT_OK": sc.git(sc.repo, "write-tree")})
            return rc, err, failed(("no 'is skipped' notice", "is skipped" in err))

        self.row(SCRIPTS["pre-commit"], {"staged tree": (opt, None)})

    def test_vi5_conflicted_merge(self):
        def merge(resolved):
            def case(t):
                sc = self.repo(t)
                sc.git(sc.repo, "checkout", "-q", "-b", "side")
                sc.commit(sc.repo, "side", {"src/a.rs": "fn main() {\n    side();\n}\n"})
                sc.git(sc.repo, "checkout", "-q", "main")
                sc.commit(sc.repo, "mainline", {"src/a.rs": "fn main() {\n    mainline();\n}\n"})
                self.assertNotEqual(sc.run(["git", "merge", "-q", "side"], cwd=sc.repo)[0], 0)
                sc.write(sc.repo, {"src/a.rs": resolved})
                sc.git(sc.repo, "add", "src/a.rs")
                return sc.run(["git", "commit", "-q", "--no-edit"], cwd=sc.repo)
            return case

        self.row(SCRIPTS["pre-commit"], {"conflict resolved unformatted": (merge(BAD), "src/a.rs"),
                                         "conflict resolved formatted": (merge(GOOD), None)})

    def test_d10_rustfmt_env(self):
        def broken(t):
            rc, err = self.staged(t, {"b.rs": BAD}, env={"STUB_RUSTFMT_BROKEN": "1"})
            return rc, err, failed(("no 'rustfmt cannot start' notice", "rustfmt cannot start" in err))

        self.row(SCRIPTS["pre-commit"], {"rustfmt cannot start": (broken, None)})


if __name__ == "__main__":
    unittest.main()
