"""Control + mutant tests for the elidex pre-push and pre-commit hooks (docs/plans/2026-11-agent-neutral-git-guards-p1a.md
§4.6 and the P1a rows of §6 for II1-II9 and VI1-VI5; II9's admission and path launch: pins H1-H11 of
docs/plans/2026-12-python-pin-pr2a-prepush-ratchet-launch.md §6, class PrePushAdmission). The shim, installer and isolation rows are in
test_githooks_install.py, the ratchet's `--rev` rows in test_ecs_mission_ratchet_rev.py; the shared fixtures and the
case model are in githooks_testlib.py. Hooks run with git's exec-path first on PATH (measured, memo §3.2), so a case that needs a
fake `git` runs the script directly.
"""
import importlib.util
import os
import re
import secrets
import shutil
import signal
import subprocess
import time
import unittest

_spec = importlib.util.spec_from_file_location("githooks_testlib", os.path.join(os.path.dirname(os.path.abspath(__file__)), "githooks_testlib.py"))
lib = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(lib)
BAD = lib.BAD
GOOD = lib.GOOD
UNPARSABLE = lib.UNPARSABLE
ALLOW = lib.ALLOW


class Base(lib.Base, unittest.TestCase):
    pass


EDITION_2018_ONLY = lib.EDITION_2018_ONLY
HOOK_EXTERNALS_NAMED = tuple(n for n in lib.HOOK_EXTERNALS if n not in ("sh", "bash"))  # sh, bash: the T5 wrapper's
iso = lib.iso
LINE = lib.LINE
RATCHET = lib.RATCHET
SCRIPTS = lib.SCRIPTS
TOP = lib.TOP
failed = lib.failed
ok = lib.ok
read = lib.read
describe = lib.describe
mutate = lib.mutate
H = lib.H
PIN_FILE, READER = lib.PIN_FILE, lib.READER


class PrePushRefRules(Base):
    """II1-II8: the script under test as the hook, real pushes into a local bare remote."""

    def pushed(self, text):
        sc = self.scratch()
        sc.direct("pre-push", text)
        return sc

    def test_ii3_new_ref(self):
        def new_branch(t):
            return self.pushed(t).push("wtb")

        def zero64(t):
            sc = self.pushed(t)
            return sc.run_hook(sc.under_test("pre-push", t), zeros=64)

        self.row(SCRIPTS["pre-push"], {"new branch": (new_branch, None), "64-zero line": (zero64, None)}, [
            ("is_zero() { case \"$1\" in '' | *[!0]*) return 1 ;; *) return 0 ;; esac; }",
             "is_zero() { [ \"$1\" = %s ]; }" % ("0" * 40), "64-zero line"),
        ])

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

        def unknown_remote(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            other = os.path.join(sc.root, "other")
            sc.sb.run(["git", "clone", "-q", "-b", "wtb", sc.remote, other], sc.root, repo=False)
            sc.commit(other, "elsewhere")
            sc.git(other, "push", "-q", "origin", "wtb")
            sc.commit(sc.wt, "here")
            return sc.push("+wtb")

        self.row(SCRIPTS["pre-push"], {"ff": (ff, None), "forced": (forced, "[fast-forward]"),
                              "unknown remote": (unknown_remote, "not in this repository")}, [
            ('|| ff_rc=$?', "|| true", ("forced", "unknown remote")),
            ("      *) add fast-forward", "      *) ;; x) add fast-forward", "unknown remote"),
        ])

    def test_ii4_delete(self):
        def delete(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            rc, err = sc.push("--delete", "wtb")
            return rc, err, failed(("the remote branch is gone", sc.remote_sha("refs/heads/wtb")))

        self.row(SCRIPTS["pre-push"], {"delete current": (delete, "[delete]")}, [
            ('[ -n "$lref$lsha$rref$rsha" ] || return 0',
             '[ -n "$lref$lsha$rref$rsha" ] && [ "$lref" != "(delete)" ] || return 0', "delete current"),
        ])

    def test_ii2_branch(self):
        def current(t):
            return self.pushed(t).push("refs/heads/wtb")

        def head_other(t):
            return self.pushed(t).push("HEAD:other")

        def other_local(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "branch", "side")
            return sc.push("side")

        self.row(SCRIPTS["pre-push"], {"current": (current, None), "HEAD:other": (head_other, "[branch]"),
                              "other local branch": (other_local, "[branch]")}, [
            ('is_branch "$rref" && [', 'is_branch "$rref" && [ "$lref" = HEAD ] && [', "other local branch"),
        ])

    def test_ii2_same_name_tag(self):
        def tagged(push_arg):
            def case(t):
                sc = self.pushed(t)
                sc.git(sc.wt, "tag", "wtb")
                return sc.push(push_arg)
            return case

        self.row(SCRIPTS["pre-push"], {"HEAD": (tagged("HEAD"), None), "HEAD:other": (tagged("HEAD:other"), "[branch]")}, [
            ("head_ref=$(git symbolic-ref -q HEAD)", "head_ref=refs/heads/$(git symbolic-ref --short -q HEAD)", "HEAD"),
        ])

    def test_ii2_detached(self):
        def detached(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "--detach")
            sc.commit(sc.wt, "d")
            return sc.push("HEAD:refs/heads/x")

        def detached_force(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "--detach")
            return sc.force_back("HEAD:refs/heads/x")

        self.row(SCRIPTS["pre-push"], {"detached push": (detached, None), "detached force": (detached_force, "[fast-forward]")}, [
            ('if [ -n "$head_ref" ] && is_branch', "if true && is_branch", "detached push"),
            ('elif is_zero "$rsha"; then', 'elif is_zero "$rsha" || [ -z "$head_ref" ]; then', "detached force"),
        ])

    def test_ii1_main(self):
        def domain(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "-b", "domain")
            return sc.push("domain")

        def from_main(t):
            sc = self.pushed(t)
            sc.commit(sc.repo, "on main")
            return sc.push("main", cwd=sc.repo)

        def from_detached(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "--detach", "origin/main")
            sc.commit(sc.wt, "d")
            return sc.push("HEAD:refs/heads/main")

        self.row(SCRIPTS["pre-push"], {"domain": (domain, None), "from main": (from_main, "[main]"),
                              "from detached": (from_detached, "[main]")}, [
            ('if [ "$rref" = "$main_ref" ]; then', "if false; then", ("from main", "from detached")),
            ('if [ "$rref" = "$main_ref" ]; then', 'if case "$rref" in *main) true ;; *) false ;; esac; then', "domain"),
        ])

    def test_ii6_several_refs(self):
        def good_and_bad(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            before = sc.remote_sha("refs/heads/wtb")
            sc.commit(sc.wt, "c")
            rc, err = sc.push("wtb", "HEAD:other")
            return rc, err, failed(("a ref changed on the remote", sc.remote_sha("refs/heads/wtb") == before),
                                   ("the bad ref was created", sc.remote_sha("refs/heads/other") is None))

        self.row(SCRIPTS["pre-push"], {"one good one bad": (good_and_bad, "[branch]")}, [
            ("while IFS=' ' read -r", "cat | while IFS=' ' read -r", "one good one bad"),
        ])

    def test_ii7_tags(self):
        def new_tags(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "tag", "t1")
            sc.git(sc.wt, "tag", "-a", "t2", "-m", "annotated")
            return sc.push("t1", "t2")

        def tag_back(t):
            sc = self.pushed(t)
            sc.commit(sc.wt, "c")
            sc.git(sc.wt, "tag", "t")
            self.assertEqual(sc.push("t")[0], 0)
            sc.git(sc.wt, "tag", "-f", "t", "HEAD~1")
            return sc.push("+refs/tags/t")

        self.row(SCRIPTS["pre-push"], {"new tags": (new_tags, None), "tag moved back": (tag_back, "[fast-forward]")}, [
            ('elif is_zero "$rsha"; then', 'elif is_zero "$rsha" || case "$rref" in refs/tags/*) true ;; *) false ;; esac; then',
             "tag moved back"),
        ])

    def test_ii8_empty_push(self):
        def up_to_date(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            self.assertEqual(len(sc.calls()), 1)
            rc, err = sc.push("wtb")
            return rc, err, failed(("the ratchet ran on an empty push", not sc.calls()))

        self.row(SCRIPTS["pre-push"], {"up to date": (up_to_date, None)}, [
            ('[ -n "$shas" ] || exit 0', '[ -n "$shas" ] || shas=$(git rev-parse HEAD)', "up to date"),
        ])


    def test_head_unreadable(self):
        def broken_head(t):
            sc = self.pushed(t)
            return sc.run_hook(sc.under_test("pre-push", t), env=sc.fake_git("symbolic-ref"))

        self.row(SCRIPTS["pre-push"], {"HEAD unreadable": (broken_head, "[head]")}, [("*) add head", "*) ;; x) add head", "HEAD unreadable")])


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

        self.row(SCRIPTS["pre-push"], {"exit 0, --rev of the line": (recorded, None), "exit 1": (finding, "finding")}, [
            ('--rev "$s" >&2; rc=$?', '--rev "$s" >&2 || true; rc=$?', "exit 1"),
            ('--rev "$s"', '--rev "$(git rev-parse HEAD)"', "exit 0, --rev of the line"),
        ])

    def test_ii9_exit_mapping(self):
        def stub_exit(code):
            return lambda t: self.setup_two(t)[0].push("wtb", env={"STUB_RATCHET_EXIT": code})

        self.row(SCRIPTS["pre-push"], {"exit 0": (stub_exit("0"), None), "exit 2": (stub_exit("2"), "usage"),
                              "exit 3": (stub_exit("3"), "error: the ratchet could not judge")}, [
            ("    0) ;;", "    0 | 2 | 3) ;;", "exit 2"),
            ("    0) ;;", "    0 | 2 | 3) ;;", "exit 3"),
        ])

    def test_ii9_interpreter_and_read(self):
        def no_python(t):
            sc = self.setup_two(t)[0]
            rc, err = sc.push("wtb", env=sc.fake("python3", "#!/bin/sh\nexit 1\n"))
            return rc, err, failed(("no python3 warning", "cannot start here" in err), ("the ratchet ran", not sc.calls()))

        def no_ratchet_on_main(t):
            return self.setup_two(t, {RATCHET: None})[0].push("wtb")

        def read_fails(t):
            sc = self.setup_two(t)[0]
            return sc.run_hook(sc.under_test("pre-push", t), env=sc.fake_git("cat-file"))

        self.row(SCRIPTS["pre-push"], {"python3 cannot start": (no_python, None),
                              "no ratchet on origin/main": (no_ratchet_on_main, "cannot read"),
                              "read fails": (read_fails, "cannot read")}, [
            ('$remedy" >&2', '$remedy" >&2; exit 1', "python3 cannot start"),
            ('copy_failed() { add ratchet "error: $1; refusing to push unjudged"; flush; }', "copy_failed() { exit 0; }",
             ("no ratchet on origin/main", "read fails")),
            ('>"$tmp/$p" || copy_failed "cannot read $commit:$p"', '>"$tmp/$p" || true', ("no ratchet on origin/main", "read fails")),
        ])

    def test_ii9_real_ratchet_real_call_shape(self):  # #1 / #11 / #14: the hook's own call, the real ratchet
        real = read(os.path.join(TOP, RATCHET))

        def case(finding):
            def run(t):
                sc = self.scratch({RATCHET: real, ALLOW: "# header\n"})
                sc.commit(sc.wt, "c", {"a.md": LINE + "\n" if finding else "ok\n"})
                sc.write(sc.wt, {"random.py": "raise SystemExit(0)\n", "shutil.py": "raise SystemExit(0)\n"})  # untracked, in the hook's cwd
                # ... and on PYTHONPATH: the path launch puts the script's directory, not the cwd, first on sys.path without -I
                rc, err = sc.run_hook(sc.under_test("pre-push", t), env={"PYTHONPATH": sc.wt})
                return rc, err, failed(("the ratchet's report is not on stderr", not finding or "new untagged browser mention" in err))
            return run

        self.row(SCRIPTS["pre-push"], {"clean": (case(False), None), "finding": (case(True), "finding")}, [
            ('"$py" -I "$tmp/.claude', '"$py" "$tmp/.claude', "finding"), ('--rev "$s" >&2;', '--rev "$s";', "finding")])

    def test_q3_ratchet_read_from_the_pinned_commit(self):  # PM 1202 Q3
        def case(pin):
            def run(t):
                sc = self.scratch()
                sc.direct("pre-push", t)
                x = sc.commit(sc.wt, "x", {RATCHET: "import sys\nsys.exit(1)\n"}, rev=True)
                return sc.push("wtb", env={"ELIDEX_GITHOOKS_COMMIT": x} if pin else None)
            return run

        self.row(SCRIPTS["pre-push"], {"unset: origin/main's ratchet": (case(False), None), "pinned: that commit's ratchet": (case(True), "finding")}, [
            ("commit=${ELIDEX_GITHOOKS_COMMIT:-}", "commit=", "pinned: that commit's ratchet")])


W_TAIL = "the ECS-mission ratchet did not run (the CI tools job still runs it)."
O2_CAUSE = "warning: python3 here is not the pin's version (the reader's lines above; the pin files they name are the hook's temporary copy of "
WORKTREE_REMEDY = "To run it at push: `mise install` in "
BARE_REMEDY = "This repository is bare: there is no worktree to install the pin for. Push from a worktree whose python3 is the pin's version."
EXIT1 = "python-pin: exit 1"
REFUSED = H.refused_versions(lib.PIN)
ADMISSION = '"$py" -I -S "$tmp/scripts/python_pin.py"'
LAUNCH = '"$py" -I "$tmp/.claude/tools/ecs_mission_ratchet.py" --rev "$s" >&2; rc=$?'
# Lines of the hook that the mutants below replace (each occurs once in it).
ENTRY_MODE = "set +e +C -u"
EXIT_TRAP = """trap '[ -z "$tmp" ] || command -p rm -rf "$tmp" || echo "elidex pre-push [ratchet]: warning: cannot remove $tmp" >&2' EXIT"""
ADMIT_ERR_CHECK = ': 2>"$tmp/admit.err" || copy_failed "cannot write $tmp/admit.err"'
LAST_READ = 'last=$(tail -n 1 "$tmp/admit.err") || copy_failed "cannot read $tmp/admit.err"'
CAUSE_READ = 'cause=$(set -o pipefail; tail -n 2 "$tmp/admit.err" | head -n 1) || copy_failed "cannot read $tmp/admit.err"'
EXIT_LINE_ARM = '"python-pin: exit "*) outside ;;'
BLOB_READ = 'git cat-file blob "$commit:$p" >"$tmp/$p"'
# The hook runs on the first `bash` on PATH; the xtrace check is run on each of these that exists (bash 3.2 and 5.x on macOS).
BASHES = sorted({os.path.realpath(b) for b in (shutil.which("bash"), "/bin/bash") if b and os.path.exists(b)})
# H5's stub readers at the pinned commit (the helper's fake runs `_guarded_main` of the module it is given).
RAISING_READER = lib.READER_TEXT + "\n\ndef main():\n    raise RuntimeError('x22e: the reader raised')\n"
SILENT_ZERO_READER = "def _guarded_main():\n    return 0\n"
WRONG_LINE_READER = "import sys\n\n\ndef _guarded_main():\n    sys.stderr.write('python-pin: exit 2\\n')\n    return 1\n"
# H7's worktree reader: admits anything, whichever way it is run.
ADMITTING_READER = ("import sys\n\n\ndef _guarded_main():\n    sys.stderr.write('python-pin: admitted 0.0.0\\n')\n    return 0\n\n\n"
                    "if __name__ == '__main__':\n    sys.exit(_guarded_main())\n")


class PrePushAdmission(Base):
    """II9 as amended by the PR-2a plan (§4.2-§4.4): H1-H11, the mutants HM1-HM12 and the H11 mutant spellings of §6.
    Every case's child has the githooks fake `python3` first on PATH (the pin helper's fake behind it, on the pin unless a
    case sets another version) and the scratch's TMPDIR, which must be empty after the hook (H9)."""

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

    def bash_env(self, sc, env):
        nonce = secrets.token_hex(8)
        path = os.path.join(sc.root, "bash_env")
        with open(path, "w") as f:
            f.write("unset BASH_XTRACEFD\nPS4='+%s '\nset -x\n" % nonce)
        env["BASH_ENV"] = path
        return nonce

    def bash_env_file(self, sc, text):
        path = os.path.join(sc.root, "bash_env-" + secrets.token_hex(4))
        with open(path, "w") as f:
            f.write(text)
        return path

    def bash_first(self, sc, bash):
        d = os.path.join(sc.root, "bash-" + secrets.token_hex(4))
        os.makedirs(d)
        os.symlink(bash, os.path.join(d, "bash"))
        return d

    # H1 / H11 / H9 -------------------------------------------------------------------------------------------------
    def admitted_push(self, t, bash=None, second=False):
        """H1's push (second=False) or H11's (second=True), traced: (rc, stderr, failed checks, problem keys)."""
        sc = self.pushed(t)
        c1 = sc.commit(sc.wt, "c1", rev=True)
        c2 = sc.commit(sc.wt, "c2", rev=True)
        sc.git(sc.wt, "tag", "t1", c1)
        sc.git(sc.wt, "tag", "t2", c2)
        head = [self.bash_first(sc, bash)] if bash else []
        sec = None
        if second:
            sec = os.path.join(sc.root, "second")
            os.makedirs(sec)
            sc.python3_fake(second=sec)
            head.append(sec)
        env = {"PATH": os.pathsep.join(head + [sc.path])}
        py = shutil.which("python3", path=env["PATH"])
        nonce = self.bash_env(sc, env)
        rc, err = sc.push("wtb", "t1", "t2", env=env)
        log, calls = sc.py_log(), sc.calls()
        problems = lib.xtrace_problems(err, nonce, py, log)
        keys = {k for k, _ in problems}
        second_ran = bool(sec) and os.path.exists(os.path.join(sec, "second.log"))
        if second_ran:
            keys.add("second")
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
            ("the hook left %r under TMPDIR" % sc.tmp_left(), not sc.tmp_left()),
            ("the second python3 ran", not second_ran),
            *[(m, False) for _, m in problems])
        return rc, err, out, keys

    def test_h1_admitted_and_xtrace(self):  # H1 (X22a), its xtrace check on each bash, H9
        for bash in BASHES:
            with self.subTest(bash=bash):
                res = self.admitted_push(SCRIPTS["pre-push"], bash)
                self.assertTrue(ok(res, None), describe(res))
        for name, old, new in (
                ("HM9 a third flag in the admission", ADMISSION, '"$py" -I -S -B "$tmp/scripts/python_pin.py"'),
                ("HM3 the hook spells the version", '"0:python-pin: admitted "*) ;;', '"0:python-pin: admitted %s") ;;' % lib.PIN_DOTTED),
                ("HM8 the EXIT trap removed", EXIT_TRAP, ":"),
                ("launch with the sha of HEAD", '--rev "$s" >&2', '--rev "$(git rev-parse HEAD)" >&2')):
            with self.subTest(mutant=name):
                res = self.admitted_push(mutate(SCRIPTS["pre-push"], old, new))
                self.assertFalse(ok(res, None), "%s survived H1: %s" % (name, describe(res)))

    def test_h11_one_path_search(self):  # H11 (X22l): the dynamic half and the xtrace check, on each bash
        for bash in BASHES:
            with self.subTest(bash=bash):
                res = self.admitted_push(SCRIPTS["pre-push"], bash, second=True)
                self.assertTrue(ok(res, None), describe(res))

    # (name, [(old, new)], {push: keys that must trip}); push "h11" = H11's push, "h1" = H1's.
    SPELLINGS = [
        ("HM10 the launch by name", [(LAUNCH, LAUNCH.replace('"$py"', "python3"))], {"h11": {"second", "b"}}),
        ("HM11 admission and launch by name", [(ADMISSION, ADMISSION.replace('"$py"', "python3")), (LAUNCH, LAUNCH.replace('"$py"', "python3"))],
         {"h11": {"b"}}),
        ("env python3", [(LAUNCH, LAUNCH.replace('"$py"', "env python3"))], {"h11": {"b"}}),
        ("exec python3", [(LAUNCH, LAUNCH.replace('"$py"', "exec python3"))], {"h11": {"b"}}),
        ("command python3", [(LAUNCH, LAUNCH.replace('"$py"', "command python3"))], {"h11": {"b"}}),
        ("type -P", [(LAUNCH, LAUNCH.replace('"$py"', '"$(type -P python3)"'))], {"h11": {"b"}}),
        ("p=python3", [(LAUNCH, 'p=python3; ' + LAUNCH.replace('"$py"', '"$p"'))], {"h11": {"b"}}),
        ('p="python3"', [(LAUNCH, 'p="python3"; ' + LAUNCH.replace('"$py"', '"$p"'))], {"h11": {"b"}}),
        ("${X:-python3}", [(LAUNCH, LAUNCH.replace('"$py"', '"${X:-python3}"'))], {"h11": {"b"}}),
        ('"python3"', [(LAUNCH, LAUNCH.replace('"$py"', '"python3"'))], {"h11": {"b"}}),
        ("\\python3", [(LAUNCH, LAUNCH.replace('"$py"', "\\python3"))], {"h11": {"b"}}),
        ("sh -c", [(LAUNCH, LAUNCH.replace('"$py" -I "$tmp/.claude/tools/ecs_mission_ratchet.py" --rev "$s"',
                                           """sh -c 'python3 -I "$1" --rev "$2"' sh "$tmp/.claude/tools/ecs_mission_ratchet.py" "$s\""""))],
         {"h11": {"second"}, "h1": {"c"}}),
        ("HM12 set +x before the launch", [(LAUNCH, "set +x; " + LAUNCH)], {"h11": {"c", "d"}}),
        ("an inline redirection on an enclosing group", [(ADMISSION + ' 2>"$tmp/admit.err" >/dev/null; arc=$?',
                                                         '{ ' + ADMISSION + '; } 2>"$tmp/admit.err" >/dev/null; arc=$?')], {"h11": {"c"}}),
    ]

    def test_h11_mutant_spellings(self):
        for bash in BASHES:
            for name, edits, want in self.SPELLINGS:
                text = SCRIPTS["pre-push"]
                for old, new in edits:
                    text = mutate(text, old, new)
                for push, keys in sorted(want.items()):
                    with self.subTest(bash=bash, mutant=name, push=push):
                        res = self.admitted_push(text, bash, second=push == "h11")
                        self.assertFalse(ok(res, None), "%s survived: %s" % (name, describe(res)))
                        self.assertTrue(keys <= res[3], "%s: %r did not trip, only %r: %s" % (name, keys, res[3], describe(res)))

    def test_h9_term_during_the_ratchet(self):  # X22k: TERM to the hook's process group while the ratchet runs
        def case(t):
            sc = self.pushed(t, {RATCHET: "import os, time\nopen(os.environ['STUB_MARK'], 'w').close()\ntime.sleep(60)\n"})
            sc.commit(sc.wt, "c")
            hook = sc.under_test("pre-push", t)
            mark = os.path.join(sc.root, "ratchet-started")
            sc.sb.check(sc.wt)
            line = "refs/heads/wtb %s refs/heads/wtb %s\n" % (sc.git(sc.wt, "rev-parse", "HEAD"), "0" * 40)
            p = subprocess.Popen([hook, "origin", sc.remote], cwd=sc.wt, env=dict(sc.sb.env, **sc.env({"STUB_MARK": mark})),
                                 stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, start_new_session=True,
                                 universal_newlines=True)
            p.stdin.write(line)
            p.stdin.close()
            for _ in range(600):
                if os.path.exists(mark):
                    break
                time.sleep(0.05)
            running = p.poll() is None
            os.killpg(p.pid, signal.SIGTERM)
            err = p.stderr.read()
            p.wait(timeout=60)
            return p.returncode, err, failed(("the ratchet never started", os.path.exists(mark)), ("the hook ended before the signal", running),
                                             ("the hook left %r under TMPDIR" % sc.tmp_left(), not sc.tmp_left()))

        # No mutant drops the HUP/INT/TERM trap here: bash runs the EXIT trap on a fatal TERM by itself (measured on 3.2 and 5.3);
        # test_h9_int_to_the_hook_alone is the case that tells the trap apart.
        self.row(SCRIPTS["pre-push"], {"TERM": (case, "")}, [(EXIT_TRAP, ":", "TERM")])

    def test_h9_int_to_the_hook_alone(self):  # SIGINT to the hook's PID only while the ratchet runs; the ratchet then ends 0
        def case(bash):
            def run(t):
                sc = self.pushed(t, {RATCHET: "import os, time\nopen(os.environ['STUB_MARK'], 'w').close()\n"
                                              "while not os.path.exists(os.environ['STUB_GO']):\n    time.sleep(0.05)\n"})
                sc.commit(sc.wt, "c")
                hook = sc.under_test("pre-push", t)
                mark, go = os.path.join(sc.root, "ratchet-started"), os.path.join(sc.root, "ratchet-go")
                sc.sb.check(sc.wt)
                line = "refs/heads/wtb %s refs/heads/wtb %s\n" % (sc.git(sc.wt, "rev-parse", "HEAD"), "0" * 40)
                p = subprocess.Popen([bash, hook, "origin", sc.remote], cwd=sc.wt,
                                     env=dict(sc.sb.env, **sc.env({"STUB_MARK": mark, "STUB_GO": go})),
                                     stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, start_new_session=True,
                                     universal_newlines=True)
                p.stdin.write(line)
                p.stdin.close()
                for _ in range(600):
                    if os.path.exists(mark):
                        break
                    time.sleep(0.05)
                running = p.poll() is None
                os.kill(p.pid, signal.SIGINT)  # the hook alone, not its group: the ratchet finishes normally
                time.sleep(0.2)
                open(go, "w").close()
                err = p.stderr.read()
                p.wait(timeout=60)
                return p.returncode, err, failed(("the ratchet never started", os.path.exists(mark)), ("the hook ended before the signal", running),
                                                 ("not exit 1: %d" % p.returncode, p.returncode == 1),
                                                 ("the hook left %r under TMPDIR" % sc.tmp_left(), not sc.tmp_left()))
            return run

        for bash in BASHES:
            with self.subTest(bash=bash):
                self.row(SCRIPTS["pre-push"], {"INT": (case(bash), "")}, [("trap 'exit 1' HUP INT TERM", ":", "INT")])

    # H2 / H7 / H8: the refusal, under I7's isolation -----------------------------------------------------------------
    def refused(self, versions, bash=None, bash_env=None):
        """H2's case; `bash`: that bash first on PATH; `bash_env`: a BASH_ENV file's text (a shell mode the hook inherits)."""
        def case(t):
            sc = self.pushed(t)
            env, isolation = sc.isolated([self.bash_first(sc, bash)] if bash else [])
            if bash_env is not None:
                env["BASH_ENV"] = self.bash_env_file(sc, bash_env)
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
                              ("%s: the ratchet ran" % spec, not sc.calls()), ("%s: TMPDIR not empty" % spec, not sc.tmp_left()))
            return rc, err, out + isolation()
        return case

    def test_h2_version_mismatch(self):  # H2 (X22b)
        self.row(SCRIPTS["pre-push"], {"refused": (self.refused(REFUSED), None)}, [])
        self.row(SCRIPTS["pre-push"], {"refused": (self.refused(REFUSED[:1]), None)}, [
            ('"1:python-pin: exit 1") not_admitted', '"1:python-pin: exit 1") copy_failed x ;; x) not_admitted', "refused"),  # HM2
            (ADMISSION, '"$py" -c "import sys; sys.exit(sys.version_info < (3, 0))"', "refused"),  # HM3: the hook judges the version
            ("  cat \"$tmp/admit.err\" >&2\n", "", "refused"),  # the refusal not shown
            ('  cat "$tmp/admit.err" >&2\n', '  tail -n 1 "$tmp/admit.err" >&2\n', "refused")])  # only its exit line shown

    def test_h2_under_inherited_errexit(self):  # O2 under a BASH_ENV `set -e`: the hook's own mode, not the inherited one
        for bash in BASHES:
            with self.subTest(bash=bash):
                self.row(SCRIPTS["pre-push"], {"refused, set -e": (self.refused(REFUSED[:1], bash, "set -e\n"), None)}, [
                    (ENTRY_MODE, "set -u", "refused, set -e")])

    def test_h7_provenance(self):  # H7 (X22i): a worktree reader that admits; the pinned commit's refuses
        def case(t):
            sc = self.pushed(t)
            env, isolation = sc.isolated()
            H.write_fake_python3(sc.helper, REFUSED[0][0])
            sc.commit(sc.wt, "worktree reader", {READER: ADMITTING_READER})
            rc, err = sc.push("wtb", env=env)
            return rc, err, failed(("not O2", O2_CAUSE in err), ("the ratchet ran", not sc.calls()),
                                   ("TMPDIR not empty", not sc.tmp_left())) + isolation()

        self.row(SCRIPTS["pre-push"], {"worktree admits": (case, None)}, [
            (ADMISSION, '"$py" -I -S scripts/python_pin.py', "worktree admits")])  # HM1

    def bare(self, refused):
        def case(t):
            sc = self.scratch()
            sc.commit(sc.wt, "c")
            bare = os.path.join(sc.root, "bare.git")
            sc.sb.run(["git", "clone", "-q", "--bare", sc.repo, bare], sc.root, repo=False)
            sc.sb.check(bare)
            sc.git(bare, "symbolic-ref", "HEAD", "refs/heads/wtb")
            sc.git(bare, "update-ref", "refs/remotes/origin/main", sc.git(sc.repo, "rev-parse", "refs/remotes/origin/main"))
            iso.Sandbox.write_exe(os.path.join(bare, "hooks", "pre-push"), '#!/bin/sh\nexec bash "%s" "$@"\n' % sc.under_test("pre-push", t))
            env, isolation = sc.isolated() if refused else ({}, lambda: [])
            if refused:
                H.write_fake_python3(sc.helper, REFUSED[0][0])
            rc, err = sc.run(["git", "push", "-q", sc.remote, "wtb"], cwd=bare, env=env)
            sha, calls = sc.git(bare, "rev-parse", "wtb"), sc.calls()
            if refused:
                out = failed(("no W with the no-worktree remedy", O2_CAUSE in err and BARE_REMEDY in err),
                             ("the worktree remedy", WORKTREE_REMEDY not in err), ("the ratchet ran", not calls))
            else:
                out = failed(("not judged: %r" % calls, calls == ["--rev " + sha]))
            return rc, err, out + failed(("TMPDIR not empty", not sc.tmp_left())) + isolation()
        return case

    def test_h8_bare_source(self):  # H8 (X22h): `git push` run inside a bare clone
        show = 'if top=$(git rev-parse --show-toplevel 2>/dev/null) && [ -n "$top" ]; then'
        self.row(SCRIPTS["pre-push"], {"bare, on the pin": (self.bare(False), None), "bare, refused": (self.bare(True), None)}, [
            (show, 'if top=$(git rev-parse --show-toplevel 2>/dev/null) || copy_failed x; then', "bare, refused"),  # HM5, rejects
            (show, 'if top=$(git rev-parse --show-toplevel 2>/dev/null) || true; then', "bare, refused")])  # HM5, empty path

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
            elif form == "function":
                rc, err = sc.run_hook(sc.under_test("pre-push", t), bash=True, env={"BASH_FUNC_python3%%": "() { echo f; }"})
                want = "command -v python3 answered 'python3', not an absolute path"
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

    def test_h3_cannot_start(self):  # H3 (X22c)
        cases = {f: (self.cannot_start(f), None) for f in ("no python3", "control", "relative", "function", "exits 1")}
        self.row(SCRIPTS["pre-push"], cases, [
            ("  /*) ;;", "  */python3) ;;", "relative"),
            ("  *) not_admitted \"command -v python3 answered", "  python3) ;; *) not_admitted \"command -v python3 answered", "function"),
            ("  '') not_admitted", "  '') copy_failed x ;; x) not_admitted", "no python3"),
            ('  *) not_admitted "python3 ($py)', '  *) copy_failed x; not_admitted "python3 ($py)', "exits 1")])
        for name in HOOK_EXTERNALS_NAMED:
            self.assertIn(name, SCRIPTS["pre-push"])

    def test_h4_pin_file_error(self):  # H4 (X22d): each of RED_PIN_TEXTS at the pinned commit
        def case(texts):
            def run(t):
                sc = self.pushed(t)
                sc.commit(sc.wt, "c")
                hook = sc.under_test("pre-push", t)
                out, rc, err = [], 1, ""
                for text, _ in texts:
                    c = self.pinned(sc, {PIN_FILE: text})
                    rc, err = sc.run_hook(hook, env={"ELIDEX_GITHOOKS_COMMIT": c})
                    out += failed(("%r: not rejected (rc %d)" % (text, rc), rc != 0),
                                  ("%r: the pin file of the commit not named" % text, "the pin file of %s is malformed or unreadable" % c in err),
                                  ("%r: the ratchet ran" % text, not sc.calls()), ("%r: TMPDIR not empty" % text, not sc.tmp_left()))
                return rc, err, out
            return run

        self.row(SCRIPTS["pre-push"], {"red pins": (case(H.RED_PIN_TEXTS), "malformed or unreadable")}, [])
        self.row(SCRIPTS["pre-push"], {"red pin": (case(H.RED_PIN_TEXTS[:1]), "malformed or unreadable")}, [
            ('"2:python-pin: exit 2") add ratchet', '"2:python-pin: exit 2") not_admitted x ;; x) add ratchet', "red pin")])  # HM4

    def test_h5_reader_error_and_contradiction(self):  # H5 (X22e, X22f): stub readers at the pinned commit
        def case(reader, want):
            def run(t):
                sc = self.pushed(t)
                sc.commit(sc.wt, "c")
                c = self.pinned(sc, {READER: reader})
                rc, err = sc.run_hook(sc.under_test("pre-push", t), env={"ELIDEX_GITHOOKS_COMMIT": c})
                line = [ln for ln in err.splitlines() if ln.startswith("elidex pre-push [ratchet]: error: the pin's reader")]
                return rc, err, failed(("no rejection line with %r" % want, any(want in ln for ln in line)), ("the ratchet ran", not sc.calls()),
                                       ("TMPDIR not empty", not sc.tmp_left()))
            return run

        self.row(SCRIPTS["pre-push"], {
            "raises": (case(RAISING_READER, "failed (exit 3: RuntimeError: x22e: the reader raised)"), "error"),
            "exit 0, no admitted line": (case(SILENT_ZERO_READER, "answered outside its contract"), "error"),
            "exit 1, the line of exit 2": (case(WRONG_LINE_READER, "answered outside its contract"), "error")}, [
            ('"3:python-pin: exit 3")', '"3:python-pin: exit 3") not_admitted x ;; x)', "raises"),  # HM4
            ("  0:*) outside ;;", "  0:*) ;;", "exit 0, no admitted line"),  # HM4
            (EXIT_LINE_ARM, '"python-pin: exit "*) not_admitted x ;;', "exit 1, the line of exit 2"),
            (CAUSE_READ, 'cause=$(tail -n 1 "$tmp/admit.err")', "raises")])

    def test_h6_the_copy(self):  # H6 (X22g, X22j)
        def blob(path):
            def run(t):
                sc = self.pushed(t)
                sc.commit(sc.wt, "c")
                rc, err = sc.run_hook(sc.under_test("pre-push", t), env=sc.fake_git("cat-file", path))
                main = sc.git(sc.repo, "rev-parse", "refs/remotes/origin/main")
                return rc, err, failed(("%s not named" % path, "cannot read %s:%s" % (main, path) in err), ("the ratchet ran", not sc.calls()),
                                       ("TMPDIR not empty", not sc.tmp_left()))
            return run

        def no_ref(t):
            sc = self.pushed(t)
            sc.commit(sc.wt, "c")
            sc.git(sc.repo, "update-ref", "-d", "refs/remotes/origin/main")
            rc, err = sc.push("wtb")
            return rc, err, failed(("the ratchet ran", not sc.calls()), ("TMPDIR not empty", not sc.tmp_left()))

        def ref_moves(t):  # X22j: a fetch moves origin/main, between the resolution and the reads, to a commit whose three blobs each
            # change the outcome if read: a malformed pin (O4), a reader that raises (O5), a ratchet that rejects
            sc = self.pushed(t)
            moved = self.pinned(sc, {PIN_FILE: H.RED_PIN_TEXTS[0][0], READER: RAISING_READER, RATCHET: "import sys\nsys.exit(1)\n"})
            sc.git(sc.repo, "reset", "-q", "--hard", "HEAD~1")
            sc.commit(sc.wt, "c")
            real = shutil.which("git", path=sc.sb.env["PATH"])
            marker = os.path.join(sc.root, "moved")
            env = sc.fake("git", '#!/bin/sh\nif [ "$1" = cat-file ] && [ ! -e "%s" ]; then : >"%s"; "%s" update-ref refs/remotes/origin/main %s; fi\nexec "%s" "$@"\n'
                          % (marker, marker, real, moved, real))
            rc, err = sc.run_hook(sc.under_test("pre-push", t), env=env)
            calls = sc.calls()
            return rc, err, failed(("the ref never moved", os.path.exists(marker)), ("not judged once: %r" % calls, len(calls) == 1),
                                   ("TMPDIR not empty", not sc.tmp_left()))

        cases = {"unreadable " + p: (blob(p), "cannot read") for p in (PIN_FILE, READER, RATCHET)}
        cases.update({"origin/main unresolvable": (no_ref, "cannot read refs/remotes/origin/main"), "the ref moves": (ref_moves, None)})
        self.row(SCRIPTS["pre-push"], cases, [
            ("commit=$(git rev-parse --verify --quiet refs/remotes/origin/main)", "commit=refs/remotes/origin/main", "the ref moves"),  # HM7
            *[(BLOB_READ, BLOB_READ.replace('"$commit:$p"', '"$(case $p in %s) echo refs/remotes/origin/main ;; *) echo "$commit" ;; esac):$p"' % p),
               "the ref moves") for p in (PIN_FILE, READER, RATCHET)],  # one blob read from the moving ref
            ('>"$tmp/$p" || copy_failed "cannot read $commit:$p"', '>"$tmp/$p" || true', tuple("unreadable " + p for p in (PIN_FILE, READER, RATCHET)))])


    # The hook's own shell mode and the commands it runs besides python3 (a BASH_ENV, a PATH short of an external) ----------
    def test_o1_under_inherited_noclobber(self):  # a BASH_ENV `set -C`: admitted (O1), so the ratchet's finding rejects
        def case(bash, judged=1):
            def run(t):
                sc = self.pushed(t)
                sc.commit(sc.wt, "c")
                rc, err = sc.push("wtb", env={"PATH": self.bash_first(sc, bash) + os.pathsep + sc.path, "STUB_RATCHET_EXIT": "1",
                                              "BASH_ENV": self.bash_env_file(sc, "set -C\n")})
                calls = sc.calls()
                return rc, err, failed(("judged %r, not %d times" % (calls, judged), len(calls) == judged), ("TMPDIR not empty", not sc.tmp_left()))
            return run

        for bash in BASHES:
            with self.subTest(bash=bash):
                self.row(SCRIPTS["pre-push"], {"set -C, finding": (case(bash), "finding")}, [])
                # Without the entry mode, the check on the admission's `2>` is what keeps the push from passing unjudged (O7).
                self.row(mutate(SCRIPTS["pre-push"], ENTRY_MODE, "set -u"), {"set -C": (case(bash, 0), "cannot write")}, [
                    (ADMIT_ERR_CHECK, ":", "set -C")])

    def missing_external(self, name, bash, files, expect_judged):
        """A push with the H3 restricted bin less `name` (and `bash` as its bash) plus the githooks fake, origin/main holding `files`."""
        def run(t):
            sc = self.pushed(t, files)
            sc.commit(sc.wt, "c")
            b = sc.restricted_bin(omit=(name,), bash=bash)
            rc, err = sc.push("wtb", env={"PATH": b + os.pathsep + sc.pyfake})
            calls = sc.calls()
            return rc, err, failed(("judged %r" % calls, len(calls) == (1 if expect_judged else 0)),
                                   ("the hook left %r under TMPDIR" % sc.tmp_left(), not sc.tmp_left()))
        return run

    def test_o7_reads_of_admit_err(self):  # a read of admit.err that fails is O7 (the hook cannot read its own copy)
        for bash in BASHES:
            with self.subTest(bash=bash):
                self.row(SCRIPTS["pre-push"], {
                    "no tail, a malformed pin": (self.missing_external("tail", bash, {PIN_FILE: "python 3.15\n"}, False), "cannot read"),
                    "no head, the reader raises": (self.missing_external("head", bash, {READER: RAISING_READER}, False), "cannot read")}, [
                    (LAST_READ, 'last=$(tail -n 1 "$tmp/admit.err")', "no tail, a malformed pin"),
                    (CAUSE_READ, 'cause=$(tail -n 2 "$tmp/admit.err" | head -n 1)', "no head, the reader raises")])

    def test_o1_cleanup_without_rm_on_path(self):  # the EXIT trap's rm is the system's, not PATH's
        for bash in BASHES:
            with self.subTest(bash=bash):
                self.row(SCRIPTS["pre-push"], {"no rm": (self.missing_external("rm", bash, None, True), None)}, [
                    (EXIT_TRAP, EXIT_TRAP.replace("command -p rm", "rm"), "no rm")])

    def test_o3_o6_exit_line_anchored(self):  # the exit-line pattern is read at the start of the last line only
        def case(body, want=None):
            def run(bash):
                def go(t):
                    sc = self.pushed(t)
                    sc.commit(sc.wt, "c")
                    env = sc.fake("python3", "#!/bin/sh\n" + body)
                    env["PATH"] = self.bash_first(sc, bash) + os.pathsep + env["PATH"]
                    rc, err = sc.push("wtb", env=env)
                    return rc, err, failed(("the ratchet ran", not sc.calls()), ("TMPDIR not empty", not sc.tmp_left()),
                                           ("no W with %r" % want, want is None or (want in err and W_TAIL in err)))
                return go
            return run

        o3 = case("echo 'wrapper:python-pin: exit unavailable' >&2\nexit 1\n", "cannot start here, or did not reach the pin's reader (exit 1)")
        o6 = case("echo 'python-pin: exit 4' >&2\nexit 4\n")
        for bash in BASHES:
            with self.subTest(bash=bash):
                self.row(SCRIPTS["pre-push"], {
                    "a diagnostic holding the exit line's text (O3)": (o3(bash), None),
                    "an exit line outside 1-3 (O6)": (o6(bash), "answered outside its contract")}, [
                    (EXIT_LINE_ARM, '"python-pin: exit "*) not_admitted x ;;', "an exit line outside 1-3 (O6)")])


class PreCommit(Base):
    """VI1-VI5, D7, D10: the script under test as the hook, real commits in the main worktree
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
        self.row(SCRIPTS["pre-commit"], cases, [
            ('git show ":0:$f" >"$tmp/blob"', 'cat "$top/$f" >"$tmp/blob"', tuple(cases))])

    def test_vi1_temp_index(self):
        def pathspec(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"b.rs": BAD})
            sc.git(sc.repo, "add", "b.rs")
            sc.write(sc.repo, {"src/a.rs": "fn other() {}\n"})
            return sc.commit_rc("src/a.rs", cwd=sc.repo)

        def all_flag(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"src/a.rs": BAD})
            return sc.commit_rc("-a", cwd=sc.repo)

        old = '''case "${GIT_INDEX_FILE-}" in '' | /*) ;; *) GIT_INDEX_FILE="$PWD/$GIT_INDEX_FILE"; export GIT_INDEX_FILE ;; esac'''
        self.row(SCRIPTS["pre-commit"], {"commit <path>": (pathspec, None), "commit -a": (all_flag, "src/a.rs")}, [
            (old, "unset GIT_INDEX_FILE", ("commit <path>", "commit -a"))])

    def test_d7_stdin_check(self):
        self.row(SCRIPTS["pre-commit"], {"unformatted blob": (lambda t: self.staged(t, {"b.rs": BAD}), "b.rs")}, [
            ('elif ! cmp -s "$tmp/blob" "$tmp/out"; then',
             'elif ! rustfmt --check --config-path "$tmp/cfg" <"$tmp/blob" >/dev/null 2>&1; then', "unformatted blob")])

    def test_vi2_acmr(self):
        lines = "".join("fn f%d() {}\n" % i for i in range(12))

        def delete(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"old.rs": BAD})
            sc.git(sc.repo, "add", "old.rs")
            sc.commit(sc.repo, "unformatted", None, "--no-verify")
            sc.git(sc.repo, "rm", "-q", "old.rs")
            return sc.commit_rc(cwd=sc.repo)

        def rename(t):
            sc = self.repo(t)
            sc.commit(sc.repo, "c", {"c.rs": lines})
            sc.git(sc.repo, "mv", "c.rs", "d.rs")
            sc.write(sc.repo, {"d.rs": lines.replace("fn f11() {}", "fn f11(){}")})
            sc.git(sc.repo, "add", "d.rs")
            self.assertIn("R", sc.git(sc.repo, "diff", "--cached", "--name-status"))
            return sc.commit_rc(cwd=sc.repo)

        self.row(SCRIPTS["pre-commit"], {"delete unformatted": (delete, None), "rename + bad": (rename, "d.rs")}, [
            ("--diff-filter=ACMRT", "--diff-filter=ACM", "rename + bad")])

    def test_c9_stage_looking_name(self):  # `:1:x.rs` would be stage 1 of x.rs
        cases = {"1:x.rs formatted": (lambda t: self.staged(t, {"1:x.rs": GOOD}), None), "1:x.rs unformatted": (lambda t: self.staged(t, {"1:x.rs": BAD}), "1:x.rs")}
        self.row(SCRIPTS["pre-commit"], cases, [('git show ":0:$f"', 'git show ":$f"', "1:x.rs formatted")])

    def test_vi2_entry_modes(self):  # PM 1202 Q2: a staged .rs entry that is not a regular file is rejected, named with its mode
        def link(sc, path, target="x.rs\n"):
            if os.path.lexists(os.path.join(sc.repo, path)):
                os.remove(os.path.join(sc.repo, path))
            os.symlink(target, os.path.join(sc.repo, path))
            sc.git(sc.repo, "add", path)

        def new_link(t):
            sc = self.repo(t)
            link(sc, "l.rs")
            return sc.commit_rc(cwd=sc.repo)

        def file_to_link(t):
            sc = self.repo(t)
            link(sc, "src/a.rs")
            return sc.commit_rc(cwd=sc.repo)

        def link_to_bad_file(t):
            sc = self.repo(t)
            link(sc, "l.rs")
            sc.commit(sc.repo, "link", None, "--no-verify")
            os.remove(os.path.join(sc.repo, "l.rs"))
            return self.staged_on(sc, {"l.rs": BAD})

        def link_opt_out(t):  # VI3's opt-out skips formatting only, not the mode rule
            sc = self.repo(t)
            link(sc, "l.rs")
            return sc.commit_rc(cwd=sc.repo, env={"ELIDEX_FMT_OK": sc.git(sc.repo, "write-tree")})

        self.row(SCRIPTS["pre-commit"], {"new symlink": (new_link, "l.rs (staged mode 120000"), "file to symlink": (file_to_link, "src/a.rs (staged mode 120000"),
                                "symlink to unformatted file": (link_to_bad_file, "l.rs"),
                                "symlink under opt-out": (link_opt_out, "l.rs (staged mode 120000")}, [
            ("100644 | 100755) printf", "*) printf", ("new symlink", "file to symlink", "symlink under opt-out")),
            ("--diff-filter=ACMRT", "--diff-filter=ACMR", "symlink to unformatted file"),
            (': >"$tmp/names" # the opt-out', 'exit 0 #', "symlink under opt-out")])

    def staged_on(self, sc, files):
        sc.write(sc.repo, files)
        sc.git(sc.repo, "add", "-A")
        return sc.commit_rc(cwd=sc.repo)

    def test_vi3_opt_out(self):
        def opt(value):
            def case(t):
                sc = self.repo(t)
                sc.write(sc.repo, {"b.rs": BAD})
                sc.git(sc.repo, "add", "b.rs")
                tree = sc.git(sc.repo, "write-tree")
                if value == "stale":
                    sc.write(sc.repo, {"b.rs": BAD + "fn g(){}\n"})
                    sc.git(sc.repo, "add", "b.rs")
                rc, err = sc.commit_rc(cwd=sc.repo, env={"ELIDEX_FMT_OK": tree if value != "1" else "1"})
                return rc, err, failed(("no 'is skipped' notice", value != "tree" or "is skipped" in err),
                                       ("a matching opt-out also prints the mismatch note", value != "tree" or "is not the staged tree" not in err))
            return case

        self.row(SCRIPTS["pre-commit"], {"staged tree": (opt("tree"), None), "ELIDEX_FMT_OK=1": (opt("1"), "b.rs"),
                                "tree before re-stage": (opt("stale"), "b.rs")}, [
            ('[ "$ELIDEX_FMT_OK" = "$tree" ]', "true", ("ELIDEX_FMT_OK=1", "tree before re-stage")),
            ("tree=$(git write-tree)", "tree=$(git rev-parse 'HEAD^{tree}')", "staged tree"),
            ('  else\n    echo "elidex pre-commit: note: ELIDEX_FMT_OK=$ELIDEX_FMT_OK is not', '  fi; if true; then\n    echo "elidex pre-commit: note: ELIDEX_FMT_OK=$ELIDEX_FMT_OK is not', "staged tree"),
        ])

    def test_vi4_config(self):
        def async_fn(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"b.rs": "async fn f() {}\n"})
            sc.git(sc.repo, "add", "b.rs")
            os.remove(os.path.join(sc.repo, ".rustfmt.toml"))
            return sc.commit_rc(cwd=sc.repo)

        def edition_2018(t):
            return self.staged(t, {".rustfmt.toml": 'edition = "2018"\n', "b.rs": EDITION_2018_ONLY})

        def no_config(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"b.rs": GOOD})
            sc.git(sc.repo, "add", "b.rs")
            sc.git(sc.repo, "rm", "-q", "--cached", ".rustfmt.toml")
            return sc.commit_rc(cwd=sc.repo)

        self.row(SCRIPTS["pre-commit"], {"staged 2021 + async fn": (async_fn, None), "staged 2018": (edition_2018, None),
                                "config removed from the index": (no_config, "no staged .rustfmt.toml")}, [
            ('--config-path "$tmp/cfg"', '--config-path "$top"', "staged 2021 + async fn"),
            ('--config-path "$tmp/cfg"', '--edition 2021 --config-path "$tmp/cfg"', "staged 2018"),
        ])

    def test_vi5_conflicted_merge(self):
        def merge(t):
            sc = self.repo(t)
            sc.git(sc.repo, "checkout", "-q", "-b", "side")
            sc.commit(sc.repo, "side", {"src/a.rs": "fn main() {\n    side();\n}\n"})
            sc.git(sc.repo, "checkout", "-q", "main")
            sc.commit(sc.repo, "mainline", {"src/a.rs": "fn main() {\n    mainline();\n}\n"})
            self.assertNotEqual(sc.run(["git", "merge", "-q", "side"], cwd=sc.repo)[0], 0)
            sc.write(sc.repo, {"src/a.rs": BAD})
            sc.git(sc.repo, "add", "src/a.rs")
            return sc.run(["git", "commit", "-q", "--no-edit"], cwd=sc.repo)

        self.row(SCRIPTS["pre-commit"], {"conflict resolved unformatted": (merge, "src/a.rs")}, [
            ('[ -s "$tmp/names" ] || [ -n "$bad" ] || exit 0', '[ -s "$tmp/names" ] && ! git rev-parse -q --verify MERGE_HEAD >/dev/null || exit 0',
             "conflict resolved unformatted")])

    def test_d10_rustfmt_env(self):
        def broken(t):
            rc, err = self.staged(t, {"b.rs": BAD}, env={"STUB_RUSTFMT_BROKEN": "1"})
            return rc, err, failed(("no 'rustfmt cannot start' notice", "rustfmt cannot start" in err))

        self.row(SCRIPTS["pre-commit"], {"rustfmt cannot start": (broken, None),
                                "unparsable blob": (lambda t: self.staged(t, {"b.rs": UNPARSABLE}), "cannot parse it: error: this file contains an unclosed delimiter")}, [
            ('2>"$tmp/err"; then', '2>"$tmp/err"; then exit 0;', "unparsable blob"),
            ("""grep -m1 '^error' "$tmp/err" || grep -v '^[[:space:]]*$' "$tmp/err" | tail -n 1""", 'tail -n 1 "$tmp/err"', "unparsable blob")])


if __name__ == "__main__":
    unittest.main()
