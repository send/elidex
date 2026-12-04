"""Control + mutant tests for II9's admission and path launch in the elidex pre-push hook: pins H1-H11 of
docs/plans/2026-12-python-pin-pr2a-prepush-ratchet-launch.md §6, class PrePushAdmission. Split out of test_githooks.py
(the ref rules, the ratchet's exit mapping and the pre-commit hook stay there); the shared fixtures and the case model
are in githooks_testlib.py.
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


class Base(lib.Base, unittest.TestCase):
    pass


HOOK_EXTERNALS_NAMED = tuple(n for n in lib.HOOK_EXTERNALS if n not in ("sh", "bash"))  # sh, bash: the T5 wrapper's
iso = lib.iso
RATCHET = lib.RATCHET
SCRIPTS = lib.SCRIPTS
failed = lib.failed
ok = lib.ok
read = lib.read
describe = lib.describe
mutate = lib.mutate
H = lib.H
PIN_FILE, READER = lib.PIN_FILE, lib.READER


W_TAIL = "the ECS-mission ratchet did not run (the CI tools job still runs it)."
O2_CAUSE = "warning: python3 here is not the pin's version (the reader's lines above; the pin files they name are the hook's temporary copy of "
WORKTREE_REMEDY = "To run it at push: `mise install` in "
BARE_REMEDY = "This repository is bare: there is no worktree to install the pin for. Push from a worktree whose python3 is the pin's version."
EXIT1 = "python-pin: exit 1"
REFUSED = H.refused_versions(lib.PIN)
ADMISSION = '"$py" -I -S "$tmp/scripts/python_pin.py"'
LAUNCH = '"$py" -I "$tmp/.claude/tools/ecs_mission_ratchet.py" --rev "$s" >&2; rc=$?'
# Lines of the hook that the mutants below replace (each occurs once in it).
# The reset of line 2 (gate-18fb7dc1 class A): every inherited shell setting back to bash's non-interactive default.
ENTRY_MODE = SCRIPTS["pre-push"].splitlines()[1]
assert ENTRY_MODE.startswith("\\trap - ERR DEBUG RETURN; \\hash -r; \\unset TMOUT; \\set +a +e +f "), ENTRY_MODE
# Its parts that the class A mutants drop, one at a time.
ENTRY_TRAPS, ENTRY_HASH, ENTRY_TMOUT = "\\trap - ERR DEBUG RETURN; ", "\\hash -r; ", "\\unset TMOUT; "
EXIT_TRAP = """trap '[ -z "$tmp" ] || command -p rm -rf "$tmp" || echo "elidex pre-push [ratchet]: warning: cannot remove $tmp" >&2' EXIT"""
ADMIT_ERR_CHECK = 'exec 3>"$tmp/admit.err" || copy_failed "cannot write $tmp/admit.err"'
# The reads of admit.err (gate-18fb7dc1 class B: builtins only): the classification's, and the whole file's for O2/O3.
LAST_READ = 'while IFS= read -r line || [ -n "$line" ]; do prev=$last; last=$line; done <"$tmp/admit.err" || copy_failed "cannot read $tmp/admit.err"'
SHOW_READ = 'show_admit_err || copy_failed "cannot read $tmp/admit.err"'
CAUSE = "(exit 3: $prev)"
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
        ("an inline redirection on an enclosing group", [(ADMISSION + ' 2>&3 >/dev/null; arc=$?',
                                                         '{ ' + ADMISSION + '; } 2>&3 >/dev/null; arc=$?')], {"h11": {"c"}}),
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

    @staticmethod
    def drained(p, timeout=60):
        """H9's hook (`start_new_session`): its stderr drained and its exit waited for under one bound, the pipe closed;
        past the bound its process group is killed and reaped. (rc, stderr, [problem])."""
        try:
            _, err = p.communicate(timeout=timeout)
            return p.returncode, err, []
        except subprocess.TimeoutExpired:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            _, err = p.communicate()
            return p.returncode, err, ["the hook's group did not end within %ds; killed" % timeout]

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
            rc, err, late = self.drained(p)
            return rc, err, late + failed(("the ratchet never started", os.path.exists(mark)), ("the hook ended before the signal", running),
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
                rc, err, late = self.drained(p)
                return rc, err, late + failed(("the ratchet never started", os.path.exists(mark)), ("the hook ended before the signal", running),
                                              ("not exit 1: %d" % rc, rc == 1),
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
            (SHOW_READ, ":", "refused"),  # the refusal not shown
            (SHOW_READ, """printf '%s\\n' "$last" >&2""", "refused")])  # only its exit line shown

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
            (CAUSE, "(exit 3: $last)", "raises")])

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

    def fake_dir(self, sc, name, body):
        """A directory holding one executable `name` (`body`), for the head of a child's PATH."""
        d = os.path.join(sc.root, "fake-%s-%s" % (name, secrets.token_hex(4)))
        os.makedirs(d)
        iso.Sandbox.write_exe(os.path.join(d, name), body)
        return d

    def test_o7_reads_of_admit_err(self):  # a read of admit.err that fails is O7 (the hook cannot read its own copy)
        # The fake reader removes admit.err, then admits: the classification's read fails.
        gone_first = "#!/bin/sh\nfor a; do r=$a; done\nrm -f \"${r%/scripts/python_pin.py}/admit.err\"\necho 'python-pin: admitted 0.0.0' >&2\nexit 0\n"
        refusal = "#!/bin/sh\necho 'python-pin: running: x 0.0.0 (refused)' >&2\necho 'python-pin: exit 1' >&2\nexit 1\n"

        def case(bash, py_body, git_rm):
            def run(t):
                sc = self.pushed(t)
                sc.commit(sc.wt, "c")
                head = [self.bash_first(sc, bash), self.fake_dir(sc, "python3", py_body)]
                if git_rm:  # the warning's `git rev-parse --show-toplevel` removes admit.err: the refusal's read fails
                    real = shutil.which("git", path=sc.sb.env["PATH"])
                    head.append(self.fake_dir(sc, "git", '#!/bin/sh\nif [ "$1 $2" = "rev-parse --show-toplevel" ]; then rm -f "$TMPDIR"/elidex-pre-push.*/admit.err; fi\n'
                                                         'exec "%s" "$@"\n' % real))
                rc, err = sc.run_hook(sc.under_test("pre-push", t), env={"PATH": os.pathsep.join(head + [sc.path])})
                return rc, err, failed(("the ratchet ran", not sc.calls()), ("TMPDIR not empty", not sc.tmp_left()))
            return run

        for bash in BASHES:
            with self.subTest(bash=bash):
                self.row(SCRIPTS["pre-push"], {
                    "gone before the classification": (case(bash, gone_first, False), "cannot read"),
                    "gone before the refusal is shown (O2)": (case(bash, refusal, True), "cannot read")}, [
                    (LAST_READ, LAST_READ.replace(' || copy_failed "cannot read $tmp/admit.err"', ""), "gone before the classification"),
                    (SHOW_READ, "show_admit_err", "gone before the refusal is shown (O2)")])

    def test_class_a_inherited_shell_state(self):  # gate-18fb7dc1 class A: a BASH_ENV's settings do not change an outcome
        o3_upper = ("#!/bin/sh\necho 'PYTHON-PIN: EXIT unavailable' >&2\nexit 1\n", "cannot start here, or did not reach the pin's reader (exit 1)")
        o6 = ("#!/bin/sh\necho 'python-pin: exit 4' >&2\nexit 4\n", None)

        def case(bash, bash_env, fake=None):
            def run(t):
                sc = self.pushed(t)
                sc.commit(sc.wt, "c")
                head = [self.bash_first(sc, bash)] + ([self.fake_dir(sc, "python3", fake[0])] if fake else [])
                rc, err = sc.push("wtb", env={"PATH": os.pathsep.join(head + [sc.path]), "BASH_ENV": self.bash_env_file(sc, bash_env)})
                calls, want = sc.calls(), fake and fake[1]
                return rc, err, failed(("judged %r, not %d times" % (calls, 0 if fake else 1), len(calls) == (0 if fake else 1)),
                                       ("no W with %r" % want, not want or (want in err and W_TAIL in err)),
                                       ("TMPDIR not empty", not sc.tmp_left()))
            return run

        def slow(bash):
            """The hook run directly, its stdin a new-ref line for wtb then, 3 s later, one for main; TMOUT=1 from BASH_ENV."""
            def run(t):
                sc = self.pushed(t)
                sc.commit(sc.wt, "c")
                sha = sc.git(sc.wt, "rev-parse", "HEAD")
                feed = '{ printf "%s\\n" "$1"; /bin/sleep 3; printf "%s\\n" "$2"; } | bash "$3" origin "$4"'
                rc, err = sc.run(["/bin/sh", "-c", feed, "sh", "refs/heads/wtb %s refs/heads/wtb %s" % (sha, "0" * 40),
                                  "refs/heads/main %s refs/heads/main %s" % (sha, "0" * 40), sc.under_test("pre-push", t), sc.remote],
                                 env={"PATH": os.pathsep.join([self.bash_first(sc, bash), sc.path]), "BASH_ENV": self.bash_env_file(sc, "TMOUT=1\n")})
                calls = sc.calls()
                return rc, err, failed(("judged %r" % calls, not calls), ("TMPDIR not empty", not sc.tmp_left()))
            return run

        for bash in BASHES:
            # bash 5's `shopt -u extdebug` also clears functrace, so the hook's functions no longer run a RETURN trap:
            # there the trap part of the reset is not what keeps that case, and it is a counterexample on bash 3.2 only.
            bash3 = subprocess.run([bash, "-c", "echo ${BASH_VERSINFO[0]}"], capture_output=True, text=True).stdout.strip() == "3"
            with self.subTest(bash=bash):
                self.row(SCRIPTS["pre-push"], {
                    "nocasematch, an upper-case diagnostic (O3)": (case(bash, "shopt -s nocasematch\n", o3_upper), None),
                    "nocasematch, exit 4 (O6)": (case(bash, "shopt -s nocasematch\n", o6), "answered outside its contract"),
                    "nocasematch, on the pin (O1)": (case(bash, "shopt -s nocasematch\n"), None),
                    "failglob (O1)": (case(bash, "shopt -s failglob\n"), None),
                    "noglob and allexport (O1)": (case(bash, "set -f -a\n"), None),
                    "an alias (O1)": (case(bash, "shopt -s expand_aliases\nalias mktemp=false\n"), None),
                    "an ERR trap that exits 0, exit 4 (O6)": (case(bash, "trap 'exit 0' ERR\n", o6), "answered outside its contract"),
                    "a DEBUG trap that exits 0 before `outside` (O6)": (
                        case(bash, "trap 'case $BASH_COMMAND in outside*) exit 0 ;; esac' DEBUG\n", o6), "answered outside its contract"),
                    "functrace and a RETURN trap that exits 0 (O1)": (case(bash, "set -T\ntrap 'exit 0' RETURN\n"), None),
                    "git hashed to false (O1)": (case(bash, "hash -p %s git\n" % shutil.which("false")), None),
                    "TMOUT=1, the second ref line late (main)": (slow(bash), "pushing to main is not allowed")}, [
                    (ENTRY_MODE, "set -u", ("nocasematch, an upper-case diagnostic (O3)", "an alias (O1)")),
                    (ENTRY_TRAPS, "", ("an ERR trap that exits 0, exit 4 (O6)", "a DEBUG trap that exits 0 before `outside` (O6)")
                     + (("functrace and a RETURN trap that exits 0 (O1)",) if bash3 else ())),
                    (ENTRY_HASH, "", "git hashed to false (O1)"),
                    (ENTRY_TMOUT, "", "TMOUT=1, the second ref line late (main)")])

    def test_class_b_no_tail_head_cat(self):  # gate-18fb7dc1 class B: every read of admit.err is a builtin
        refusal = "#!/bin/sh\necho 'python-pin: running: x 0.0.0 (refused)' >&2\necho 'python-pin: exit 1' >&2\nexit 1\n"
        no_start = "#!/bin/sh\necho 'x: cannot start' >&2\nexit 1\n"

        def case(bash, files=None, fake=None, judged=0, shown=()):
            def run(t):
                sc = self.pushed(t, files)
                sc.commit(sc.wt, "c")
                b = sc.restricted_bin(omit=("cat", "tail", "head"), bash=bash)
                head = [b] + ([self.fake_dir(sc, "python3", fake)] if fake else [])
                rc, err = sc.push("wtb", env={"PATH": os.pathsep.join(head + [sc.pyfake])})
                calls = sc.calls()
                at = [err.find(x) for x in shown]
                return rc, err, failed(("judged %r, not %d times" % (calls, judged), len(calls) == judged),
                                       ("not shown in order: %r" % (shown,), all(i >= 0 for i in at) and at == sorted(at)),
                                       ("TMPDIR not empty", not sc.tmp_left()))
            return run

        for bash in BASHES:
            with self.subTest(bash=bash):
                cases = {
                    "O1": (case(bash, judged=1), None),
                    "O2": (case(bash, fake=refusal, shown=("python-pin: running: x 0.0.0 (refused)", EXIT1, "warning: python3 here is not the pin's version", W_TAIL)), None),
                    "O3": (case(bash, fake=no_start, shown=("x: cannot start", "cannot start here, or did not reach the pin's reader (exit 1)", W_TAIL)), None),
                    "O4": (case(bash, files={PIN_FILE: "python 3.15\n"}), "malformed or unreadable"),
                    "O5": (case(bash, files={READER: RAISING_READER}), "failed (exit 3: RuntimeError: x22e: the reader raised)")}
                self.row(SCRIPTS["pre-push"], cases, [
                    (LAST_READ, 'last=$(tail -n 1 "$tmp/admit.err") || copy_failed "cannot read $tmp/admit.err"', ("O1", "O2", "O3", "O4", "O5")),
                    (CAUSE, '(exit 3: $(tail -n 2 "$tmp/admit.err" | head -n 1))', "O5"),
                    (SHOW_READ, 'cat "$tmp/admit.err" >&2', ("O2", "O3"))])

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


if __name__ == "__main__":
    unittest.main()
