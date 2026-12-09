"""Control tests for the elidex githook shim, the installer and the test isolation (docs/plans/2026-11-agent-neutral-git-guards-p1a.md
§4.6 and the P1a rows of §6 for I2, I3, D12, I4, §4.7 and T4; the kept shape is docs/plans/2026-12-tooling-review.md §2.1:
per rule one case that stops what must be stopped and one that passes what must pass, on the environment's one bash).
Fixtures and the case model: githooks_testlib.py.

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


class Base(lib.Base, unittest.TestCase):
    pass


GH = lib.GH
HERE = lib.HERE
ISO_TEXT = lib.ISO_TEXT
REJECT_ALL = lib.REJECT_ALL
SCRIPTS = lib.SCRIPTS
failed = lib.failed
iso = lib.iso
load = lib.load
read = lib.read


class Shim(Base):
    """I2, I3: the shim installed as the hook (or run directly)."""

    def shimmed(self, t, files=None):
        """The text under test is origin/main's shim.sh; the installer installs it."""
        sc = self.scratch(dict(files or {}, **{GH + "shim.sh": t}))
        rc, err = sc.installer()
        self.assertEqual(rc, 0, err)
        return sc

    def test_i2_which_script(self):
        def worktree_rejects(t):
            sc = self.shimmed(t)
            sc.write(sc.wt, {GH + "pre-push": REJECT_ALL})
            return sc.push("wtb")

        def main_rejects(t):
            sc = self.shimmed(t, {GH + "pre-push": REJECT_ALL})
            sc.write(sc.wt, {GH + "pre-push": "exit 0\n"})
            return sc.push("wtb")

        self.row(SCRIPTS["shim.sh"], {"worktree copy rejects": (worktree_rejects, None),
                                      "origin/main copy rejects": (main_rejects, "[test]")})

    def test_i3_absent(self):
        def absent(t):
            rc, err = self.shimmed(t, {GH + "pre-push": None}).push("wtb")
            return rc, err, failed(("no 'not on origin/main yet' notice", "is not on origin/main yet" in err))

        self.row(SCRIPTS["shim.sh"], {"absent on origin/main": (absent, None)})

    def test_i3_ref_state(self):  # only an absent ref is absence; an unreadable one rejects
        def garbage_ref(t):
            sc = self.scratch()
            with open(os.path.join(sc.repo, ".git", "refs", "remotes", "origin", "main"), "w") as f:
                f.write("xyz\n")
            return sc.run_hook(sc.under_test("pre-push", t))

        self.row(SCRIPTS["shim.sh"], {"garbage ref file": (garbage_ref, "cannot read refs/remotes/origin/main")})


class Installer(Base):
    """D12 (install), I4 (--check)."""

    def test_d12_installer(self):
        def fresh(t):
            sc = self.scratch()
            first = sc.installer(t)
            files = sc.hook_files()
            again = sc.installer(t)
            same = all(sc.hook_files()[h][:2] == files[h][:2] for h in ("pre-push", "pre-commit"))
            extra = failed(("the first install failed", first[0] == 0),
                           ("pre-push is not the shim", files["pre-push"][0] == SCRIPTS["shim.sh"].encode()),
                           ("pre-commit differs from pre-push", files["pre-commit"][0] == files["pre-push"][0]),
                           ("pre-push is not mode 755", files["pre-push"][1] & 0o777 == 0o755),
                           ("the reinstall rewrote a hook", same))
            return again[0], first[1] + again[1], extra

        def foreign(t):
            sc = self.scratch()
            mine = "#!/bin/sh\n# someone else's hook\nexit 0\n"
            iso.Sandbox.write_exe(os.path.join(sc.hooks, "pre-push"), mine)
            rc, err = sc.installer(t)
            return rc, err, failed(("the foreign hook was overwritten", read(os.path.join(sc.hooks, "pre-push")) == mine))

        self.row(SCRIPTS["install.sh"], {"fresh + reinstall": (fresh, None), "foreign pre-push": (foreign, "not an elidex shim")})

    def test_i4_check(self):
        def check(setup=None):
            def case(t):
                sc = self.scratch()
                self.assertEqual(sc.installer()[0], 0)
                if setup:
                    setup(sc)
                before = sc.hook_files()
                rc, err = sc.installer(t, ["--check"])
                return rc, err, failed(("--check wrote into the hooks dir", sc.hook_files() == before))
            return case

        self.row(SCRIPTS["install.sh"], {
            "fresh": (check(), None),
            "shim missing": (check(lambda sc: os.remove(os.path.join(sc.hooks, "pre-commit"))), "not installed")})


class Isolation(Base):
    """T4: the sandbox refuses the real repository and any repository outside its temp dir."""

    def test_t4_isolation(self):
        def scratch_ok(mod):
            with mod.Sandbox(__file__) as sb:
                repo = sb.init(sb.path("r"))
                sb.git(repo, "status")
                return 0, ""

        def real_repo(mod):
            with mod.Sandbox(__file__) as sb:
                try:
                    sb.git(HERE, "status")
                except mod.IsolationError as e:
                    return 1, str(e)
                return 0, "the real repository was accepted"

        def real_repo_inside_root(mod):
            try:
                mod.assert_isolated(HERE, "/", mod.real_common_dir(__file__), mod.clean_env())
            except mod.IsolationError as e:
                return 1, str(e)
            return 0, "the real repository was accepted"

        def outside(mod):
            with mod.Sandbox(__file__) as other, mod.Sandbox(__file__) as sb:
                repo = other.init(other.path("r"))
                try:
                    sb.git(repo, "status")
                except mod.IsolationError as e:
                    return 1, str(e)
                return 0, "a repository outside the sandbox was accepted"

        def names_real(argv, env=None):  # the real repository named by the call, not by the cwd
            def case(mod):
                with mod.Sandbox(__file__) as sb:
                    repo = sb.init(sb.path("r"))
                    try:
                        sb.run(argv(sb), repo, env=env(sb) if env else None)
                    except mod.IsolationError as e:
                        return 1, str(e)
                    return 0, "the real repository was accepted"
            return case

        def xdg(mod):
            with mod.Sandbox(__file__) as sb:
                return 0 if sb.env.get("XDG_CONFIG_HOME") == os.path.join(sb.home, ".config") else 1, "XDG_CONFIG_HOME: %r" % sb.env.get("XDG_CONFIG_HOME")

        cases = {"scratch repository": (scratch_ok, None), "real repository": (real_repo, "refusing"),
                "-C": (names_real(lambda sb: ["git", "-C", HERE, "status"]), "refusing"),
                "--git-dir=": (names_real(lambda sb: ["git", "--git-dir=" + sb.real_common, "status"]), "refusing"),
                "--git-dir x": (names_real(lambda sb: ["git", "--git-dir", sb.real_common, "status"]), "refusing"),
                "GIT_DIR": (names_real(lambda sb: ["git", "status"], lambda sb: {"GIT_DIR": sb.real_common}), "refusing"),
                "push target": (names_real(lambda sb: ["git", "push", "--dry-run", "-q", HERE, "HEAD"]), "refusing"),
                "XDG_CONFIG_HOME": (xdg, None),
                "real repository, root /": (real_repo_inside_root, "refusing the real repository"),
                "outside the sandbox": (outside, "outside the sandbox")}

        self.row(ISO_TEXT, cases, [
            ("    if common == real_common:", "    if False:", "real repository, root /"),
            ("    if os.path.commonpath([common, root]) != root:", "    if False:", "outside the sandbox"),
            ('        if a == "-C" and args:', "        if False:", "-C"),
            ('        elif a == "--git-dir" and args:', "        elif False:", "--git-dir x"),
            ('        elif a.startswith("--git-dir="):', "        elif False:", "--git-dir="),
            ('    out = [env["GIT_DIR"]] if env.get("GIT_DIR") else []', "    out = []", "GIT_DIR"),
            ("        if target and os.path.isdir(os.path.join(cwd, target)):", "        if False:", "push target"),
            ('"XDG_CONFIG_HOME": os.path.join(self.home, ".config"), ', "", "XDG_CONFIG_HOME"),
        ], materialise=self.load_iso)

    def load_iso(self, text):
        self.n += 1
        path = os.path.join(self.sb.root, "iso_copy_%d.py" % self.n)
        with open(path, "w") as f:
            f.write(text)
        return load(path, "isolated_git_copy_%d" % self.n)


if __name__ == "__main__":
    unittest.main()
