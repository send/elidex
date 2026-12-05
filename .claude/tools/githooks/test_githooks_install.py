"""Control + mutant tests for the elidex githook shim, the installer and the test isolation (docs/plans/2026-11-agent-neutral-git-guards-p1a.md
§4.6 and the P1a rows of §6 for I2, I3, D12, I4, §4.7 and T4). Fixtures and the case model: githooks_testlib.py."""
import importlib.util
import os
import shutil
import subprocess
import unittest

_spec = importlib.util.spec_from_file_location("githooks_testlib", os.path.join(os.path.dirname(os.path.abspath(__file__)), "githooks_testlib.py"))
lib = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(lib)
BAD = lib.BAD


class Base(lib.Base, unittest.TestCase):
    pass


GH = lib.GH
HERE = lib.HERE
ISO_TEXT = lib.ISO_TEXT
MISE_RUN = lib.MISE_RUN
PATHSPEC_VARS = lib.PATHSPEC_VARS
REJECT_ALL = lib.REJECT_ALL
SCRIPTS = lib.SCRIPTS
failed = lib.failed
iso = lib.iso
load = lib.load
read = lib.read
# The shim's first command (PR-2a plan §4.2, the shim): the push's shell options off, no fd closed (gate-dbec68d7, PM 1506).
SHIM_SET = "set +x +e +u +f +C\n"
# Its second: every function named after a command the shim runs dropped (§4.2; amended 2026-12-05 by #883, gate-dbec68d7, PM 1506).
SHIM_UNSET = "unset -f basename git sed printf echo\n"
# Its tests: `case`, which a function cannot replace; the mutant is the earlier `[` form (bash 3.2 refuses `unset -f '['`).
SHIM_CASE = 'case $c in\n  \'\') git show-ref --exists "$ref" >/dev/null 2>&1\n      case $? in 2) ;; *) echo "elidex githooks: cannot read $ref" >&2; exit 1 ;; esac ;;\n  *) e=$(git ls-tree "$c" -- "$p") || { echo "elidex githooks: cannot read $c:$p" >&2; exit 1; } ;;\nesac\ncase $e in\n  \'\') echo "elidex githooks: $p is not on origin/main yet; $n is unguarded here" >&2\n      exit 0 ;;\nesac\n'
SHIM_BRACKET = 'if [ -z "$c" ]; then\n  git show-ref --exists "$ref" >/dev/null 2>&1; [ $? = 2 ] || { echo "elidex githooks: cannot read $ref" >&2; exit 1; }\nelse\n  e=$(git ls-tree "$c" -- "$p") || { echo "elidex githooks: cannot read $c:$p" >&2; exit 1; }\nfi\nif [ -z "$e" ]; then\n  echo "elidex githooks: $p is not on origin/main yet; $n is unguarded here" >&2\n  exit 0\nfi\n'


def _exported(name, body):  # a function exported under both names bash uses (5.x; Apple's 3.2), as in test_githooks_admission.py
    return {"BASH_FUNC_%s%%%%" % name: body, "__BASH_FUNC<%s>()" % name: body}


# H12's shim states (§6): the push's environment. bash takes options from SHELLOPTS; dash takes none from it, and no
# shell here imports IFS (the row checks that it stays so).
SHIM_STATES = {
    "none": {},
    "SHELLOPTS=xtrace BASH_XTRACEFD=1": {"SHELLOPTS": "xtrace", "BASH_XTRACEFD": "1"},
    "SHELLOPTS=errexit": {"SHELLOPTS": "errexit"}, "SHELLOPTS=nounset": {"SHELLOPTS": "nounset"},
    "SHELLOPTS=noglob": {"SHELLOPTS": "noglob"}, "SHELLOPTS=noclobber": {"SHELLOPTS": "noclobber"},
    "SHELLOPTS=all five BASH_XTRACEFD=1": {"SHELLOPTS": "xtrace:errexit:nounset:noglob:noclobber", "BASH_XTRACEFD": "1"},
    "IFS=2/": {"IFS": "2/"},
    # Exported functions (bash run as `sh` imports them; dash does not): `basename` makes the hook's name pre-commit,
    # `git` answers nothing and succeeds.
    "function basename": _exported("basename", "() { echo pre-commit; }"),
    "function git": _exported("git", "() { return 0; }"),
    # `[` answers yes: the shim would take a present origin/main for an absent one and leave the push unguarded.
    "function [": _exported("[", "() { return 0; }"),
}


def SHIM_SHELLS(root):
    """[(name, a link named sh)]: /bin/bash, PATH's bash and dash where they exist, each once (by real path)."""
    out, seen = [], set()
    for cand in ("/bin/bash", shutil.which("bash", path=iso.clean_env().get("PATH")), shutil.which("dash"), "/bin/dash"):
        real = cand and os.path.exists(cand) and os.path.realpath(cand)
        if not real or real in seen:
            continue
        seen.add(real)
        v = subprocess.run([real, "-c", 'echo "${BASH_VERSION-}"'], env=iso.clean_env(), capture_output=True, text=True).stdout.strip()
        name = "bash %s" % v.split("(")[0] if v else "dash"
        d = os.path.join(root, "sh-%d" % len(out))
        os.makedirs(d)
        os.symlink(real, os.path.join(d, "sh"))
        out.append((name, os.path.join(d, "sh")))
    return out


class Shim(Base):
    """I2, I3, shim stdin, shim read errors: the shim installed as the hook (or run directly)."""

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
                             "origin/main copy rejects": (main_rejects, "[test]")}, [
            ('exec bash -c "$body" "$n" "$@"', 'exec bash "$(git rev-parse --show-toplevel)/$p" "$@"',
             ("origin/main copy rejects", "worktree copy rejects")),
        ])

    def test_i2_old_branch(self):
        def old_branch_force(t):
            sc = self.shimmed(t)
            sc.git(sc.wt, "checkout", "-q", "-b", "old", sc.base0)
            return sc.force_back("old")

        self.row(SCRIPTS["shim.sh"], {"old branch force": (old_branch_force, "[fast-forward]")}, [
            ("case $e in", 'test -f "$p" || e=; case $e in', "old branch force"),
        ])

    def test_i3_absent(self):
        def absent(t):
            rc, err = self.shimmed(t, {GH + "pre-push": None}).push("wtb")
            return rc, err, failed(("no 'not on origin/main yet' notice", "is not on origin/main yet" in err))

        self.row(SCRIPTS["shim.sh"], {"absent on origin/main": (absent, None)}, [("  exit 0", "  exit 1", "absent on origin/main")])

    def test_shim_stdin(self):
        def bad_push(t):
            sc = self.shimmed(t)
            sc.commit(sc.wt, "c")
            self.assertEqual(sc.push("wtb")[0], 0)
            return sc.push("HEAD:other")

        self.row(SCRIPTS["shim.sh"], {"bad push": (bad_push, "[branch]")}, [
            ('exec bash -c "$body" "$n" "$@"', 'exec bash -c "$body" "$n" "$@" </dev/null', "bad push"),
        ])

    def test_shim_read_error(self):
        def failing(sub):
            def case(t):
                sc = self.scratch()
                path = sc.under_test("pre-push", t)
                ctl = sc.run_hook(path)
                self.assertEqual(ctl[0], 0, ctl[1])
                return sc.run_hook(path, env=sc.fake_git(sub))
            return case

        self.row(SCRIPTS["shim.sh"], {sub: (failing(sub), "elidex githooks: cannot read") for sub in ("for-each-ref", "ls-tree", "cat-file")}, [
            ('"$ref") || { echo "elidex githooks: cannot read $ref" >&2; exit 1; }', '"$ref") || exit 0', "for-each-ref"),
            ('e=$(git ls-tree "$c" -- "$p") ||', 'e=$(git ls-tree "$c" -- "$p") || e= ||', "ls-tree"),
            ('body=$(git cat-file blob "$c:$p") ||', 'body=$(git cat-file blob "$c:$p") || exit 0 ||', "cat-file"),
        ])

    def test_pathspec_env(self):  # PM 1151: the shim drops the pathspec-magic variables before its first git call
        def commit(var):
            def case(t):
                sc = self.shimmed(t)
                sc.write(sc.repo, {"src/b.rs": BAD})
                sc.git(sc.repo, "add", "src/b.rs")
                return sc.commit_rc(cwd=sc.repo, env={var: "1"})
            return case

        def push(var, to):
            def case(t):
                sc = self.shimmed(t)
                sc.commit(sc.wt, "c")
                return sc.push(to, env={var: "1"})
            return case

        cases = {}
        for v in PATHSPEC_VARS:
            cases.update({"commit " + v: (commit(v), "src/b.rs"), "push " + v: (push(v, "wtb"), None), "bad push " + v: (push(v, "HEAD:other"), "[branch]")})
        FLIPS = {"GIT_LITERAL_PATHSPECS": ("commit",), "GIT_GLOB_PATHSPECS": ("commit", "push"),
                 "GIT_NOGLOB_PATHSPECS": ("commit",), "GIT_ICASE_PATHSPECS": ("push",)}  # the cases a variable breaks without the unset
        unset = "unset " + " ".join(PATHSPEC_VARS)
        self.row(SCRIPTS["shim.sh"], cases, [
            (unset, "unset " + " ".join(w for w in PATHSPEC_VARS if w != v), tuple(k + " " + v for k in FLIPS[v]))
            for v in PATHSPEC_VARS])

    def test_i3_ref_state(self):  # PM 1151: only an absent ref is absence; an unreadable one rejects
        def state(change, note=False):
            def case(t):
                sc = self.scratch()
                change(sc)
                rc, err = sc.run_hook(sc.under_test("pre-push", t))
                return rc, err, failed(("no 'not on origin/main yet' note", not note or "is not on origin/main yet" in err))
            return case

        def ref_file(text):
            def change(sc):
                with open(os.path.join(sc.repo, ".git", "refs", "remotes", "origin", "main"), "w") as f:
                    f.write(text)
            return change

        cannot = "cannot read refs/remotes/origin/main"
        self.row(SCRIPTS["shim.sh"], {"no ref": (state(lambda sc: sc.git(sc.repo, "update-ref", "-d", "refs/remotes/origin/main"), True), None),
                             "empty ref file": (state(ref_file("")), cannot), "garbage ref file": (state(ref_file("xyz\n")), cannot)}, [
            ("case $? in 2)", "case $? in *)", ("empty ref file", "garbage ref file"))])

    def test_replace_ref(self):  # PM 1202 Q1: a replace ref cannot make a non-fast-forward look like one
        def replaced(t):
            sc = self.scratch()
            remote = sc.commit(sc.wt, "r", rev=True)
            sc.git(sc.wt, "checkout", "-q", "--detach", sc.base0)
            local = sc.commit(sc.wt, "l", rev=True)
            sc.git(sc.repo, "replace", "--graft", local, remote)  # the push now looks like a descendant of the remote tip
            return sc.run([sc.under_test("pre-push", t), "origin", sc.remote], input="refs/heads/wtb %s refs/heads/wtb %s\n" % (local, remote))

        self.row(SCRIPTS["shim.sh"], {"push replaced by a child of the remote tip": (replaced, "[fast-forward]")}, [
            ("GIT_NO_REPLACE_OBJECTS=1; export GIT_NO_REPLACE_OBJECTS\n", "", "push replaced by a child of the remote tip")])

    def test_graft_file(self):  # PM 1240: `info/grafts` cannot make a non-fast-forward look like one either
        def grafted(t):
            sc = self.scratch()
            remote = sc.commit(sc.wt, "r", rev=True)
            sc.git(sc.wt, "checkout", "-q", "--detach", sc.base0)
            local = sc.commit(sc.wt, "l", rev=True)
            os.makedirs(os.path.join(sc.repo, ".git", "info"), exist_ok=True)
            with open(os.path.join(sc.repo, ".git", "info", "grafts"), "w") as f:
                f.write("%s %s\n" % (local, remote))  # the push now looks like a descendant of the remote tip
            return sc.run([sc.under_test("pre-push", t), "origin", sc.remote], input="refs/heads/wtb %s refs/heads/wtb %s\n" % (local, remote))

        line = "GIT_GRAFT_FILE=/dev/null/grafts; export GIT_GRAFT_FILE\n"
        self.row(SCRIPTS["shim.sh"], {"push grafted onto the remote tip": (grafted, "[fast-forward]")}, [
            (line, "", "push grafted onto the remote tip"),
            (line, line.replace("; export GIT_GRAFT_FILE", ""), "push grafted onto the remote tip")])

    def test_graft_file_hint(self):  # git 2.56.1 prints a grafts deprecation hint on every commit-parsing call when GIT_GRAFT_FILE=/dev/null, even with no grafts
        def quiet(kind):
            def case(t):
                sc = self.shimmed(t)
                sc.write(sc.wt, {"a.txt": "x\n"})
                sc.git(sc.wt, "add", "a.txt")
                rc, err = sc.commit_rc(cwd=sc.wt) if kind == "commit" else sc.push("wtb")
                return rc, err, failed(("the hint is on stderr", "hint: Support for" not in err))
            return case

        def push(t):
            sc = self.shimmed(t)
            sc.commit(sc.wt, "c")
            rc, err = sc.push("wtb")
            return rc, err, failed(("the hint is on stderr", "hint: Support for" not in err))

        cases = {"plain good commit": (quiet("commit"), None), "plain good push": (push, None)}
        self.row(SCRIPTS["shim.sh"], cases, [
            ("GIT_GRAFT_FILE=/dev/null/grafts", "GIT_GRAFT_FILE=/dev/null", ("plain good commit", "plain good push"))])

    def test_q3_commit_exported(self):  # PM 1202 Q3: the hook sees the commit the shim read
        def exported(t):
            sc = self.shimmed(t, {GH + "pre-push": 'printf "%s\\n" "$ELIDEX_GITHOOKS_COMMIT" >"$STUB_RATCHET_LOG"\n'})
            rc, err = sc.push("wtb")
            return rc, err, failed(("the hook saw a different commit", sc.calls() == [sc.git(sc.repo, "rev-parse", "refs/remotes/origin/main")]))

        self.row(SCRIPTS["shim.sh"], {"exported": (exported, None)}, [("ELIDEX_GITHOOKS_COMMIT=$c; export ELIDEX_GITHOOKS_COMMIT\n", "", "exported")])

    def test_h12_shim_start(self):  # PR-2a plan §6 H12, the shim's start form (gate-dbec68d7, PM 1506)
        """Real pushes through the installed shim whose `#!` names a link `sh` to each shell found (bash invoked as `sh`
        runs in posix mode, as when it is /bin/sh): the push's options in the environment change no outcome."""
        def push(sh, state, run):
            def case(t):
                sc = self.shimmed(t)
                for h in ("pre-push", "pre-commit"):
                    p = os.path.join(sc.hooks, h)
                    iso.Sandbox.write_exe(p, "#!%s\n" % sh + read(p).split("\n", 1)[1])
                sc.commit(sc.wt, "c")
                env = dict(state)
                if run == "finding":
                    env["STUB_RATCHET_EXIT"] = "1"
                if run == "no ref":
                    sc.git(sc.repo, "update-ref", "-d", "refs/remotes/origin/main")
                rc, err = sc.push("wtb", env=env)
                ran = sc.calls()
                return rc, err, (failed(("the ratchet did not run", ran)) if run != "no ref" else
                                 failed(("no 'not on origin/main yet' notice", "is not on origin/main yet" in err), ("a ratchet ran", not ran)))
            return case

        expect = {"clean": None, "finding": "the ECS-mission ratchet rejects", "no ref": None}
        cases = {}
        for name, sh in SHIM_SHELLS(self.sb.path("shells")):
            for label, state in SHIM_STATES.items():
                for run, want in expect.items():
                    cases["%s, %s, %s" % (name, label, run)] = (push(sh, state, run), want)
        names = sorted(cases)
        on5 = tuple(n for n in names if n.startswith("bash 5") and "BASH_XTRACEFD=1" in n and not n.endswith("no ref"))
        errexit = tuple(n for n in names if n.startswith("bash") and "errexit" in n and n.endswith("no ref"))
        funcs = tuple(n for n in names if n.startswith("bash") and ", function " in n and ", function [" not in n
                      and not n.endswith("no ref"))
        brackets = tuple(n for n in names if n.startswith("bash") and ", function [, finding" in n)
        # Every shell found runs its controls; the mutants that only bash 5.x kills (BASH_XTRACEFD) run where it is.
        # CI's runner has bash 5.x, so there its absence fails (gate-5778b45e MIN 2).
        self.assertTrue(errexit and funcs and brackets, "no bash found: %r" % names)
        if os.environ.get("CI"):
            self.assertTrue(on5, "CI: no bash 5.x on PATH, the BASH_XTRACEFD mutants would not run: %r" % names)
        mutants = [(SHIM_UNSET, "", funcs), (SHIM_CASE, SHIM_BRACKET, brackets), (SHIM_SET, "", on5 + errexit),
                   (SHIM_SET, SHIM_SET.replace(" +e", ""), errexit)]
        if on5:
            mutants.append((SHIM_SET, SHIM_SET.replace(" +x", ""), on5))
        self.row(SCRIPTS["shim.sh"], cases, mutants)


class Installer(Base):
    """D12 (install), I4 (--check), §4.7 (the mise task's read)."""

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

        def worktree_override(t):
            sc = self.scratch()
            sc.git(sc.wt, "config", "--worktree", "core.hooksPath", sc.sb.path("alt"))
            rc, err = sc.installer(t, cwd=sc.wt)
            written = os.path.exists(os.path.join(sc.hooks, "pre-push")) or os.path.exists(sc.sb.path("alt"))
            return rc, err, failed(("a hooks dir was written to", not written))

        def no_shim(t):
            sc = self.scratch({GH + "shim.sh": None})
            rc, err = sc.installer(t)
            return rc, err, failed(("a hook file was written", not any(os.path.exists(os.path.join(sc.hooks, h)) for h in ("pre-push", "pre-commit"))))

        self.row(SCRIPTS["install.sh"], {"fresh + reinstall": (fresh, None), "foreign pre-push": (foreign, "not an elidex shim"),
                                "worktree-level hooksPath": (worktree_override, "refusing"), "no shim.sh on origin/main": (no_shim, "refusing")}, [
            ('[ "$shim_ok" = 1 ] || { say "refusing', 'true || { say "refusing', "no shim.sh on origin/main"),
            ('"$marker"*) ;;', "*) ;;", "foreign pre-push"),
            ('[ -n "$D" ] && [ "$inv" = "$D" ] ||', "true ||", "worktree-level hooksPath"),
        ])

    def test_i4_check(self):
        def installed(setup=None):
            sc = self.scratch()
            self.assertEqual(sc.installer()[0], 0)
            if setup:
                setup(sc)
            return sc

        def check(setup=None, listed=None):
            def case(t):
                sc = installed(setup)
                before = sc.hook_files()
                rc, err = sc.installer(t, ["--check"])
                return rc, err, failed(("--check wrote into the hooks dir", sc.hook_files() == before),
                                       ("worktree not listed", not listed or ("not installed: " + listed(sc)) in err))
            return case

        def wt_key(sc):
            os.makedirs(sc.sb.path("alt"), exist_ok=True)  # an existing dir: only the equality with D can list the worktree
            sc.git(sc.wt, "config", "--worktree", "core.hooksPath", sc.sb.path("alt"))

        def wt_include(sc):
            inc = sc.sb.path("inc.cfg")
            os.makedirs(sc.sb.path("alt"), exist_ok=True)
            with open(inc, "w") as f:
                f.write("[core]\n\thooksPath = %s\n" % sc.sb.path("alt"))
            sc.git(sc.wt, "config", "--worktree", "include.path", inc)

        def edited(sc):
            p = os.path.join(sc.hooks, "pre-push")
            iso.Sandbox.write_exe(p, read(p).replace("exec bash", "exec  bash"))

        def wt(sc):
            return sc.wt

        cases = {
            "fresh": (check(), None),
            "key set to D": (check(lambda sc: sc.git(sc.repo, "config", "core.hooksPath", sc.hooks)), None),
            "worktree key": (check(wt_key, wt), "not installed"),
            "worktree include": (check(wt_include, wt), "not installed"),
            "shim missing": (check(lambda sc: os.remove(os.path.join(sc.hooks, "pre-commit"))), "not installed"),
            "shim edited": (check(edited, wt), "not installed"),
            "shim not executable": (check(lambda sc: os.chmod(os.path.join(sc.hooks, "pre-push"), 0o644)), "not installed"),
            "no shim.sh on origin/main": (check(lambda sc: sc.git(sc.repo, "update-ref", "refs/remotes/origin/main", sc.base0),
                                                lambda sc: sc.repo), "not installed"),
        }
        self.row(SCRIPTS["install.sh"], cases, [
            ('hp=$(git -C "$1" rev-parse --path-format=absolute --git-path hooks 2>/dev/null)',
             'hp=$(git -C "$1" config --get core.hooksPath)', "fresh"),
            ('git -C "$1" rev-parse --path-format=absolute --git-path hooks', "git rev-parse --path-format=absolute --git-path hooks",
             "worktree key"),
            ('if [ "$listed" = 1 ]; then return 1; fi', ":", "worktree key"),
            ('cmp -s "$D/$h" "$shim"', 'sed -n 2p "$D/$h" | grep -q "^$marker"', "shim edited"),
            (' && [ -x "$D/$h" ]', "", "shim not executable"),
            ('[ "$hp" = "$D" ] || return 1', "true", ("worktree key", "worktree include")),
        ])

    def test_i4_check_names_a_removed_worktree(self):
        def gone(t):
            sc = self.scratch()
            self.assertEqual(sc.installer()[0], 0)
            shutil.rmtree(sc.wt)
            rc, err = sc.installer(t, ["--check"])
            return rc, err, failed(("the cause is not named", "not installed: %s (directory gone; run `git worktree prune`)" % sc.wt in err))

        self.row(SCRIPTS["install.sh"], {"worktree directory gone": (gone, "not installed")}, [
            ('grep -qFx -- "$wt" <<<"$gone" &&', "false &&", "worktree directory gone")])

    def test_mise_task_read(self):
        def control(run):
            sc = self.scratch()
            rc, err = sc.run(["sh", "-c", run + " --check"], cwd=sc.repo)
            return 0, err, failed(("the task installed instead of checking", not os.path.exists(os.path.join(sc.hooks, "pre-push"))),
                                  ("--check did not exit 1 listing the worktree", rc == 1 and "not installed: " + sc.repo in err))

        def absent(run):
            sc = self.scratch({GH + "install.sh": None})
            return sc.run(["sh", "-c", run + " --check"], cwd=sc.repo)

        self.row(MISE_RUN, {"install.sh on origin/main, --check as $1": (control, None),
                            "no install.sh on origin/main": (absent, "")}, [
            ('b=$(git show refs/remotes/origin/main:.claude/tools/githooks/install.sh) && bash -c "$b" install.sh',
             "git show refs/remotes/origin/main:.claude/tools/githooks/install.sh | bash -s --", "no install.sh on origin/main")])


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
