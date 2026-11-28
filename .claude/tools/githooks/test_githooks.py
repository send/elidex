"""Control + mutant tests for the elidex git hooks (docs/plans/2026-11-agent-neutral-git-guards-p1a.md
§4.6 and the P1a rows of §6 other than the ratchet's `--rev` rows, which live in
test_ecs_mission_ratchet.py).

Every case builds its own scratch repository, bare remote and linked worktree inside an
isolated_git.Sandbox (T4) and runs real `git push` / `git commit`. The in-tree scripts are
committed as the scratch's origin/main (T5). Ref-rule and commit-rule rows run the script under
test as the hook directly; the shim rows install the shim. rustfmt is the sandbox's stub (T3); the
ratchet on the scratch's origin/main is STUB_RATCHET (records its argv, exits STUB_RATCHET_EXIT).

A row is: cases (control = expected to pass, bad = expected to be rejected with the rule's tag in
stderr) and mutants. A mutant is a one-line text replacement in a copy of the script; the harness
asserts the replaced text occurs exactly once, runs the named case on the copy and asserts the
case's verdict flips.

git prepends its exec-path to PATH for hooks (measured: `git` resolves to
<exec-path>/git inside a hook), so the cases that need a fake `git` run the script directly.
"""
import importlib.util
import os
import re
import shutil
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOP = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


iso = load(os.path.join(HERE, "isolated_git.py"), "isolated_git_under_test")
NAMES = ("pre-push", "pre-commit", "shim.sh", "install.sh")
SCRIPTS = {n: read(os.path.join(HERE, n)) for n in NAMES}
ISO_TEXT = read(os.path.join(HERE, "isolated_git.py"))
MISE_RUN = re.search(r"^\[tasks\.install-githooks\]\n(?:[^\[\n].*\n)*?run = '([^'\n]*)'$",
                     read(os.path.join(TOP, "mise.toml")), re.M).group(1)
GH = ".claude/tools/githooks/"
RATCHET = ".claude/tools/ecs_mission_ratchet.py"
ALLOW = ".claude/tools/ecs-mission-allowlist.tsv"
LINE = "matches Chro" "me here"  # in two pieces: the ratchet scans this file
PATHSPEC_VARS = ("GIT_LITERAL_PATHSPECS", "GIT_GLOB_PATHSPECS", "GIT_NOGLOB_PATHSPECS", "GIT_ICASE_PATHSPECS")
STUB_RATCHET = (
    "import os, sys\n"
    "log = os.environ.get('STUB_RATCHET_LOG')\n"
    "if log:\n"
    "    with open(log, 'a') as f:\n"
    "        f.write(' '.join(sys.argv[1:]) + '\\n')\n"
    "sys.exit(int(os.environ.get('STUB_RATCHET_EXIT', '0')))\n"
)
REJECT_ALL = 'echo "elidex pre-push [test]: this copy rejects everything" >&2\nexit 1\n'
GOOD, BAD, UNPARSABLE = "fn main() {}\n", "fn main(){}\n", "fn main() {\n"
EDITION_2018_ONLY = 'fn f() {\n    m!(z"x");\n}\n'


def mutate(text, old, new):
    n = text.count(old)
    if n != 1:
        raise AssertionError("mutant anchor occurs %d times (must be exactly once): %r" % (n, old))
    return text.replace(old, new)


class Scratch(object):
    """repo (main worktree, branch main) + remote.git (bare) + wt (linked worktree, branch wtb).
    origin/main = base0 (README only) + one commit holding `files` (default: the in-tree scripts,
    the stub ratchet, .rustfmt.toml edition 2021, src/a.rs formatted)."""

    def __init__(self, sb, name, files=None):
        self.sb = sb
        self.root = sb.path(name)
        os.makedirs(self.root)
        self.remote = sb.init(os.path.join(self.root, "remote.git"), bare=True)
        self.repo = sb.init(os.path.join(self.root, "repo"))
        self.hooks = os.path.join(self.repo, ".git", "hooks")
        self.log = os.path.join(self.root, "ratchet.log")
        self.git(self.repo, "config", "extensions.worktreeConfig", "true")
        self.base0 = self.commit(self.repo, "base0", {"README": "scratch\n"}, rev=True)
        tree = {GH + n: SCRIPTS[n] for n in NAMES}
        tree.update({RATCHET: STUB_RATCHET, ".rustfmt.toml": 'edition = "2021"\n', "src/a.rs": GOOD})
        tree.update(files or {})
        self.commit(self.repo, "main", {path: text for path, text in tree.items() if text is not None})
        self.git(self.repo, "remote", "add", "origin", self.remote)
        self.git(self.repo, "push", "-q", "origin", "main")
        self.wt = os.path.join(self.root, "wt")
        self.git(self.repo, "worktree", "add", "-q", "-b", "wtb", self.wt)
        sb.check(self.wt)

    def git(self, cwd, *args, **kw):
        return self.sb.git(cwd, *args, **kw).strip()

    def write(self, cwd, files):
        for path, text in files.items():
            full = os.path.join(cwd, path)
            os.makedirs(os.path.dirname(full) or ".", exist_ok=True)
            with open(full, "w") as f:
                f.write(text)

    def commit(self, cwd, msg, files=None, *flags, **kw):
        """Commit (with `files` written and staged); returns the new sha only with rev=True."""
        if files:
            self.write(cwd, files)
            self.git(cwd, "add", "-A")
        self.git(cwd, "commit", "-q", "--allow-empty", "-m", msg, *flags)
        return self.git(cwd, "rev-parse", "HEAD") if kw.get("rev") else None

    def under_test(self, hook, text):
        path = os.path.join(self.root, "under-test", hook)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        iso.Sandbox.write_exe(path, text)
        return path

    def run_hook(self, path, zeros=40, env=None):
        """Run the executable hook at `path` directly with one new-ref line for the worktree's HEAD."""
        line = "refs/heads/wtb %s refs/heads/wtb %s\n" % (self.git(self.wt, "rev-parse", "HEAD"), "0" * zeros)
        return self.run([path, "origin", self.remote], input=line, env=env)

    def force_back(self, ref):
        """Two commits, push `ref`, move the branch back one commit, force-push it: the push result."""
        self.commit(self.wt, "c1")
        self.commit(self.wt, "c2")
        rc, err = self.push(ref)
        if rc != 0:
            raise AssertionError("setup push of %s failed: %s" % (ref, err))
        self.git(self.wt, "reset", "-q", "--hard", "HEAD~1")
        return self.push("+" + ref)

    def direct(self, hook, text):
        """Install the script under test as the hook, run with bash (T5)."""
        path = self.under_test(hook, text)
        iso.Sandbox.write_exe(os.path.join(self.hooks, hook), '#!/bin/sh\nexec bash "%s" "$@"\n' % path)

    def env(self, extra=None):
        e = {"STUB_RATCHET_LOG": self.log}
        e.update(extra or {})
        return e

    def run(self, argv, cwd=None, input=None, env=None):
        rc, _, err = self.sb.run(argv, cwd or self.wt, input=input, env=self.env(env))
        return rc, err

    def push(self, *args, **kw):
        return self.run(["git", "push", "-q", "origin"] + list(args), **kw)

    def commit_rc(self, *args, **kw):
        return self.run(["git", "commit", "-q", "-m", "x"] + list(args), **kw)

    def installer(self, text=None, args=(), cwd=None):
        return self.run(["bash", "-c", text or SCRIPTS["install.sh"], "install.sh"] + list(args), cwd or self.repo)

    def remote_sha(self, ref):
        return self.git(self.remote, "rev-parse", "-q", "--verify", ref, ok=False) or None

    def calls(self):
        if not os.path.exists(self.log):
            return []
        with open(self.log) as f:
            lines = f.read().splitlines()
        os.remove(self.log)
        return lines

    def fake(self, name, body):
        d = os.path.join(self.root, "fake-" + name)
        os.makedirs(d)
        iso.Sandbox.write_exe(os.path.join(d, name), body)
        return {"PATH": d + os.pathsep + self.sb.env["PATH"]}

    def fake_git(self, sub):
        real = shutil.which("git", path=self.sb.env["PATH"])
        return self.fake("git", '#!/bin/sh\n[ "$1" = %s ] && { echo "fake git: %s fails" >&2; exit 128; }\nexec "%s" "$@"\n'
                         % (sub, sub, real))

    def hook_files(self):
        """Snapshot of the hooks dir: name -> (bytes, mode, mtime_ns)."""
        out = {}
        for n in sorted(os.listdir(self.hooks)):
            p = os.path.join(self.hooks, n)
            st = os.stat(p)
            with open(p, "rb") as f:
                out[n] = (f.read(), st.st_mode, st.st_mtime_ns)
        return out


def failed(*checks):
    """The messages of the (message, condition) pairs whose condition is false."""
    return [msg for msg, cond in checks if not cond]


def ok(result, expect):
    """result: (rc, stderr) or (rc, stderr, extra). extra lists the case's own side conditions that
    failed; non-empty means the verdict was not reached (a control and a bad case both fail).
    expect None: passed (rc 0). expect a tag: rejected (rc != 0) with the tag in stderr."""
    rc, err = result[:2]
    if len(result) > 2 and result[2]:
        return False
    return rc == 0 if expect is None else (rc != 0 and expect in err)


def describe(result):
    extra = result[2] if len(result) > 2 else []
    return "rc=%d%s\n%s" % (result[0], "".join("; " + m for m in extra), result[1])


class Base(unittest.TestCase):
    def setUp(self):
        self.sb = iso.Sandbox(__file__)
        self.addCleanup(self.sb.close)
        self.n = 0

    def scratch(self, files=None):
        self.n += 1
        return Scratch(self.sb, "s%d" % self.n, files)

    def row(self, text, cases, mutants, materialise=None):
        """text: the text under test. cases: name -> (fn(subject) -> (rc, stderr[, extra]), expect).
        mutants: (old, new, case name or tuple of names); each is a one-line replacement in `text`.
        subject = materialise(text) when given (else the text itself)."""
        make = materialise or (lambda t: t)
        for name, (fn, expect) in sorted(cases.items()):
            res = fn(make(text))
            self.assertTrue(ok(res, expect), "%s: expected %s, got %s" % (name, expect or "pass", describe(res)))
        for old, new, names in mutants:
            mutant = mutate(text, old, new)
            for name in (names,) if isinstance(names, str) else names:
                fn, expect = cases[name]
                res = fn(make(mutant))
                self.assertFalse(ok(res, expect), "mutant %r survived case %s (%s)" % (new, name, describe(res)))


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
            ('python3 -I - --rev "$s" <<<"$rat" >&2; rc=$?', 'python3 -I - --rev "$s" <<<"$rat" >&2 || true; rc=$?', "exit 1"),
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
            return rc, err, failed(("no python3 warning", "python3 cannot start" in err), ("the ratchet ran", not sc.calls()))

        def no_ratchet_on_main(t):
            return self.setup_two(t, {RATCHET: None})[0].push("wtb")

        def read_fails(t):
            sc = self.setup_two(t)[0]
            return sc.run_hook(sc.under_test("pre-push", t), env=sc.fake_git("show"))

        self.row(SCRIPTS["pre-push"], {"python3 cannot start": (no_python, None),
                              "no ratchet on origin/main": (no_ratchet_on_main, "cannot read"),
                              "read fails": (read_fails, "cannot read")}, [
            ('(the CI tools job still runs it)" >&2; exit 0', '(the CI tools job still runs it)" >&2; exit 1',
             "python3 cannot start"),
            ('    read) add ratchet', "    read) exit 0 ;; x) add ratchet", ("no ratchet on origin/main", "read fails")),
            ('if rat=$(git show "$ratchet_src"); then python3 -I - --rev "$s" <<<"$rat" >&2; rc=$?;',
             'if true; then git show "$ratchet_src" | python3 -I - --rev "$s"; rc=$?;', ("no ratchet on origin/main", "read fails")),
        ])

    def test_ii9_real_ratchet_real_call_shape(self):  # #1 / #11 / #14: the hook's own call, the real ratchet
        real = read(os.path.join(TOP, RATCHET))

        def case(finding):
            def run(t):
                sc = self.scratch({RATCHET: real, ALLOW: "# header\n"})
                sc.commit(sc.wt, "c", {"a.md": LINE + "\n" if finding else "ok\n"})
                sc.write(sc.wt, {"random.py": "raise SystemExit(0)\n", "shutil.py": "raise SystemExit(0)\n"})  # untracked, in the hook's cwd
                rc, err = sc.run_hook(sc.under_test("pre-push", t))
                return rc, err, failed(("the ratchet's report is not on stderr", not finding or "new untagged browser mention" in err))
            return run

        self.row(SCRIPTS["pre-push"], {"clean": (case(False), None), "finding": (case(True), "finding")}, [
            ('python3 -I - --rev "$s"', 'python3 - --rev "$s"', "finding"), ('<<<"$rat" >&2', '<<<"$rat"', "finding")])

    def test_q3_ratchet_read_from_the_pinned_commit(self):  # PM 1202 Q3
        def case(pin):
            def run(t):
                sc = self.scratch()
                sc.direct("pre-push", t)
                x = sc.commit(sc.wt, "x", {RATCHET: "import sys\nsys.exit(1)\n"}, rev=True)
                return sc.push("wtb", env={"ELIDEX_GITHOOKS_COMMIT": x} if pin else None)
            return run

        self.row(SCRIPTS["pre-push"], {"unset: origin/main's ratchet": (case(False), None), "pinned: that commit's ratchet": (case(True), "finding")}, [
            ("ratchet_src=${ELIDEX_GITHOOKS_COMMIT:-refs/remotes/origin/main}:", "ratchet_src=refs/remotes/origin/main:", "pinned: that commit's ratchet")])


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
            ('if [ -z "$e" ]; then', 'if [ -z "$e" ] || [ ! -f "$p" ]; then', "old branch force"),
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
            ("[ $? = 2 ]", "true", ("empty ref file", "garbage ref file"))])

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

    def test_q3_commit_exported(self):  # PM 1202 Q3: the hook sees the commit the shim read
        def exported(t):
            sc = self.shimmed(t, {GH + "pre-push": 'printf "%s\\n" "$ELIDEX_GITHOOKS_COMMIT" >"$STUB_RATCHET_LOG"\n'})
            rc, err = sc.push("wtb")
            return rc, err, failed(("the hook saw a different commit", sc.calls() == [sc.git(sc.repo, "rev-parse", "refs/remotes/origin/main")]))

        self.row(SCRIPTS["shim.sh"], {"exported": (exported, None)}, [("ELIDEX_GITHOOKS_COMMIT=$c; export ELIDEX_GITHOOKS_COMMIT\n", "", "exported")])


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

        self.row(SCRIPTS["pre-commit"], {"new symlink": (new_link, "l.rs (staged mode 120000"), "file to symlink": (file_to_link, "src/a.rs (staged mode 120000"),
                                "symlink to unformatted file": (link_to_bad_file, "l.rs")}, [
            ("100644 | 100755) printf", "*) printf", ("new symlink", "file to symlink")),
            ("--diff-filter=ACMRT", "--diff-filter=ACMR", "symlink to unformatted file")])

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
                return rc, err, failed(("no 'is skipped' notice", value != "tree" or "is skipped" in err))
            return case

        self.row(SCRIPTS["pre-commit"], {"staged tree": (opt("tree"), None), "ELIDEX_FMT_OK=1": (opt("1"), "b.rs"),
                                "tree before re-stage": (opt("stale"), "b.rs")}, [
            ('[ "$ELIDEX_FMT_OK" = "$tree" ]', "true", ("ELIDEX_FMT_OK=1", "tree before re-stage")),
            ("tree=$(git write-tree)", "tree=$(git rev-parse 'HEAD^{tree}')", "staged tree"),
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
