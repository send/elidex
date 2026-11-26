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
        self.base0 = self.commit(self.repo, "base0", {"README": "scratch\n"})
        tree = {GH + n: SCRIPTS[n] for n in NAMES}
        tree.update({RATCHET: STUB_RATCHET, ".rustfmt.toml": 'edition = "2021"\n', "src/a.rs": GOOD})
        tree.update(files or {})
        for path, text in list(tree.items()):
            if text is None:
                del tree[path]
        self.commit(self.repo, "main", tree)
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

    def commit(self, cwd, msg, files=None, *flags):
        if files:
            self.write(cwd, files)
            self.git(cwd, "add", "-A")
        self.git(cwd, "commit", "-q", "--allow-empty", "-m", msg, *flags)
        return self.git(cwd, "rev-parse", "HEAD")

    def under_test(self, hook, text):
        path = os.path.join(self.root, "under-test", hook)
        self.write(self.root, {os.path.join("under-test", hook): text})
        return path

    def direct(self, hook, text):
        """Install the script under test as the hook, run with bash (T5)."""
        path = self.under_test(hook, text)
        iso.Sandbox.write_exe(os.path.join(self.hooks, hook), '#!/bin/sh\nexec bash "%s" "$@"\n' % path)

    def shim_bytes(self, text):
        for h in ("pre-push", "pre-commit"):
            iso.Sandbox.write_exe(os.path.join(self.hooks, h), text)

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


def ok(result, expect):
    """expect None: passed (rc 0). expect a tag: rejected (rc != 0) with the tag in stderr."""
    rc, err = result
    return rc == 0 if expect is None else (rc != 0 and expect in err)


class Base(unittest.TestCase):
    def setUp(self):
        self.sb = iso.Sandbox(__file__)
        self.addCleanup(self.sb.close)
        self.n = 0

    def scratch(self, files=None):
        self.n += 1
        return Scratch(self.sb, "s%d" % self.n, files)

    def row(self, target, cases, mutants):
        """cases: name -> (fn(text) -> (rc, stderr), expect). mutants: (old, new, case name)."""
        for name, (fn, expect) in sorted(cases.items()):
            res = fn(SCRIPTS[target])
            self.assertTrue(ok(res, expect), "%s: expected %s, got rc=%d\n%s" % (name, expect or "pass", res[0], res[1]))
        for old, new, name in mutants:
            fn, expect = cases[name]
            res = fn(mutate(SCRIPTS[target], old, new))
            self.assertFalse(ok(res, expect), "mutant %r survived case %s (rc=%d)\n%s" % (new, name, res[0], res[1]))


class PrePushRefRules(Base):
    """II1-II8: the script under test as the hook, real pushes into a local bare remote."""

    def pushed(self, text, setup=None):
        sc = self.scratch()
        sc.direct("pre-push", text)
        if setup:
            setup(sc)
        return sc

    def test_ii3_new_ref(self):
        def new_branch(t):
            return self.pushed(t).push("wtb")

        def zero64(t):
            sc = self.pushed(t)
            head = sc.git(sc.wt, "rev-parse", "HEAD")
            line = "refs/heads/wtb %s refs/heads/wtb %s\n" % (head, "0" * 64)
            return sc.run(["bash", sc.under_test("pre-push", t), "origin", sc.remote], input=line)

        self.row("pre-push", {"new branch": (new_branch, None), "64-zero line": (zero64, None)}, [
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
            sc.commit(sc.wt, "c1")
            sc.commit(sc.wt, "c2")
            self.assertEqual(sc.push("wtb")[0], 0)
            sc.git(sc.wt, "reset", "-q", "--hard", "HEAD~1")
            rc, err = sc.push("+wtb")
            return (rc if sc.remote_sha("refs/heads/wtb") != sc.git(sc.wt, "rev-parse", "HEAD") else 0), err

        def unknown_remote(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            other = os.path.join(sc.root, "other")
            sc.sb.run(["git", "clone", "-q", "-b", "wtb", sc.remote, other], sc.root, repo=False)
            sc.commit(other, "elsewhere")
            sc.git(other, "push", "-q", "origin", "wtb")
            sc.commit(sc.wt, "here")
            return sc.push("+wtb")

        self.row("pre-push", {"ff": (ff, None), "forced": (forced, "[fast-forward]"),
                              "unknown remote": (unknown_remote, "not in this repository")}, [
            ('|| ff_rc=$?', "|| true", "forced"),
            ('|| ff_rc=$?', "|| true", "unknown remote"),
            ("      *) add fast-forward", "      *) ;; x) add fast-forward", "unknown remote"),
        ])

    def test_ii4_delete(self):
        def delete(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            rc, err = sc.push("--delete", "wtb")
            return (rc if sc.remote_sha("refs/heads/wtb") else 0), err

        self.row("pre-push", {"delete current": (delete, "[delete]")}, [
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

        self.row("pre-push", {"current": (current, None), "HEAD:other": (head_other, "[branch]"),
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

        self.row("pre-push", {"HEAD": (tagged("HEAD"), None), "HEAD:other": (tagged("HEAD:other"), "[branch]")}, [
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
            sc.commit(sc.wt, "d1")
            sc.commit(sc.wt, "d2")
            self.assertEqual(sc.push("HEAD:refs/heads/x")[0], 0)
            sc.git(sc.wt, "reset", "-q", "--hard", "HEAD~1")
            return sc.push("+HEAD:refs/heads/x")

        self.row("pre-push", {"detached push": (detached, None), "detached force": (detached_force, "[fast-forward]")}, [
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

        self.row("pre-push", {"domain": (domain, None), "from main": (from_main, "[main]"),
                              "from detached": (from_detached, "[main]")}, [
            ('if [ "$rref" = "$main_ref" ]; then', "if false; then", "from main"),
            ('if [ "$rref" = "$main_ref" ]; then', "if false; then", "from detached"),
            ('if [ "$rref" = "$main_ref" ]; then', 'if case "$rref" in *main) true ;; *) false ;; esac; then', "domain"),
        ])

    def test_ii6_several_refs(self):
        def good_and_bad(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            before = sc.remote_sha("refs/heads/wtb")
            sc.commit(sc.wt, "c")
            rc, err = sc.push("wtb", "HEAD:other")
            unchanged = sc.remote_sha("refs/heads/wtb") == before and sc.remote_sha("refs/heads/other") is None
            return (rc if unchanged else 0), err

        self.row("pre-push", {"one good one bad": (good_and_bad, "[branch]")}, [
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

        self.row("pre-push", {"new tags": (new_tags, None), "tag moved back": (tag_back, "[fast-forward]")}, [
            ('elif is_zero "$rsha"; then', 'elif is_zero "$rsha" || case "$rref" in refs/tags/*) true ;; *) false ;; esac; then',
             "tag moved back"),
        ])

    def test_ii8_empty_push(self):
        def up_to_date(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            self.assertEqual(len(sc.calls()), 1)
            rc, err = sc.push("wtb")
            return (rc if not sc.calls() else 99), err

        self.row("pre-push", {"up to date": (up_to_date, None)}, [
            ('[ -n "$shas" ] || exit 0', '[ -n "$shas" ] || shas=$(git rev-parse HEAD)', "up to date"),
        ])


class PrePushRatchet(Base):
    """II9 with the stub ratchet on the scratch's origin/main."""

    def setup_two(self, t, files=None):
        sc = self.scratch(files)
        sc.direct("pre-push", t)
        c1 = sc.commit(sc.wt, "c1")
        sc.commit(sc.wt, "c2")
        return sc, c1

    def test_ii9_ratchet(self):
        def recorded(t):
            sc, c1 = self.setup_two(t)
            sc.git(sc.wt, "tag", "tt", "HEAD~1")
            rc, err = sc.push("HEAD~1:refs/heads/wtb", "tt")
            calls = sc.calls()
            return (rc if calls == ["--rev " + c1] else 99), err + "calls=%r" % calls

        def finding(t):
            return self.setup_two(t)[0].push("wtb", env={"STUB_RATCHET_EXIT": "1"})

        self.row("pre-push", {"exit 0, --rev of the line": (recorded, None), "exit 1": (finding, "finding")}, [
            ('python3 - --rev "$s" <<<"$rat"; rc=$?', 'python3 - --rev "$s" <<<"$rat" || true; rc=$?', "exit 1"),
            ('--rev "$s"', '--rev "$(git rev-parse HEAD)"', "exit 0, --rev of the line"),
        ])

    def test_ii9_exit_mapping(self):
        def stub_exit(code):
            return lambda t: self.setup_two(t)[0].push("wtb", env={"STUB_RATCHET_EXIT": code})

        self.row("pre-push", {"exit 0": (stub_exit("0"), None), "exit 2": (stub_exit("2"), "usage"),
                              "exit 3": (stub_exit("3"), "error: the ratchet could not judge")}, [
            ("    0) ;;", "    0 | 2 | 3) ;;", "exit 2"),
            ("    0) ;;", "    0 | 2 | 3) ;;", "exit 3"),
        ])

    def test_ii9_interpreter_and_read(self):
        def no_python(t):
            sc = self.setup_two(t)[0]
            rc, err = sc.push("wtb", env=sc.fake("python3", "#!/bin/sh\nexit 1\n"))
            return (rc if "python3 cannot start" in err and not sc.calls() else 99), err

        def no_ratchet_on_main(t):
            return self.setup_two(t, {RATCHET: None})[0].push("wtb")

        def read_fails(t):
            sc = self.setup_two(t)[0]
            line = "refs/heads/wtb %s refs/heads/wtb %s\n" % (sc.git(sc.wt, "rev-parse", "HEAD"), "0" * 40)
            return sc.run(["bash", sc.under_test("pre-push", t), "origin", sc.remote], input=line, env=sc.fake_git("show"))

        self.row("pre-push", {"python3 cannot start": (no_python, None),
                              "no ratchet on origin/main": (no_ratchet_on_main, "cannot read"),
                              "read fails": (read_fails, "cannot read")}, [
            ('(the CI tools job still runs it)" >&2; exit 0', '(the CI tools job still runs it)" >&2; exit 1',
             "python3 cannot start"),
            ('    read) add ratchet', "    read) exit 0 ;; x) add ratchet", "no ratchet on origin/main"),
            ('    read) add ratchet', "    read) exit 0 ;; x) add ratchet", "read fails"),
            ('if rat=$(git show "$ratchet_src"); then python3 - --rev "$s" <<<"$rat"; rc=$?;',
             'if true; then git show "$ratchet_src" | python3 - --rev "$s"; rc=$?;', "no ratchet on origin/main"),
            ('if rat=$(git show "$ratchet_src"); then python3 - --rev "$s" <<<"$rat"; rc=$?;',
             'if true; then git show "$ratchet_src" | python3 - --rev "$s"; rc=$?;', "read fails"),
        ])


class Shim(Base):
    """I2, I3, shim stdin, shim read errors: the shim installed as the hook (or run directly)."""

    def shimmed(self, t, files=None):
        sc = self.scratch(files)
        if t == SCRIPTS["shim.sh"]:
            rc, err = sc.installer()
            self.assertEqual(rc, 0, err)
        else:
            sc.shim_bytes(t)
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

        self.row("shim.sh", {"worktree copy rejects": (worktree_rejects, None),
                             "origin/main copy rejects": (main_rejects, "[test]")}, [
            ('exec bash -c "$body" "$n" "$@"', 'exec bash "$(git rev-parse --show-toplevel)/$p" "$@"', "origin/main copy rejects"),
            ('exec bash -c "$body" "$n" "$@"', 'exec bash "$(git rev-parse --show-toplevel)/$p" "$@"', "worktree copy rejects"),
        ])

    def test_i2_old_branch(self):
        def old_branch_force(t):
            sc = self.shimmed(t)
            sc.git(sc.wt, "checkout", "-q", "-b", "old", sc.base0)
            sc.commit(sc.wt, "o1")
            sc.commit(sc.wt, "o2")
            self.assertEqual(sc.push("old")[0], 0)
            sc.git(sc.wt, "reset", "-q", "--hard", "HEAD~1")
            return sc.push("+old")

        self.row("shim.sh", {"old branch force": (old_branch_force, "[fast-forward]")}, [
            ('if [ -z "$e" ]; then', 'if [ -z "$e" ] || [ ! -f "$p" ]; then', "old branch force"),
        ])

    def test_i3_absent(self):
        def absent(t):
            rc, err = self.shimmed(t, {GH + "pre-push": None}).push("wtb")
            return (rc if "is not on origin/main yet" in err else 99), err

        self.row("shim.sh", {"absent on origin/main": (absent, None)}, [("  exit 0", "  exit 1", "absent on origin/main")])

    def test_shim_stdin(self):
        def bad_push(t):
            sc = self.shimmed(t)
            sc.commit(sc.wt, "c")
            self.assertEqual(sc.push("wtb")[0], 0)
            return sc.push("HEAD:other")

        self.row("shim.sh", {"bad push": (bad_push, "[branch]")}, [
            ('exec bash -c "$body" "$n" "$@"', 'exec bash -c "$body" "$n" "$@" </dev/null', "bad push"),
        ])

    def test_shim_read_error(self):
        def failing(sub):
            def case(t):
                sc = self.scratch()
                path = os.path.join(sc.root, "shimrun", "pre-push")
                os.makedirs(os.path.dirname(path))
                iso.Sandbox.write_exe(path, t)
                line = "refs/heads/wtb %s refs/heads/wtb %s\n" % (sc.git(sc.wt, "rev-parse", "HEAD"), "0" * 40)
                ctl = sc.run([path, "origin", sc.remote], input=line)
                self.assertEqual(ctl[0], 0, ctl[1])
                return sc.run([path, "origin", sc.remote], input=line, env=sc.fake_git(sub))
            return case

        self.row("shim.sh", {sub: (failing(sub), "elidex githooks: cannot read") for sub in ("for-each-ref", "ls-tree", "cat-file")}, [
            ('"$ref") || { echo "elidex githooks: cannot read $ref" >&2; exit 1; }', '"$ref") || exit 0', "for-each-ref"),
            ('e=$(git ls-tree "$c" -- "$p") ||', 'e=$(git ls-tree "$c" -- "$p") || e= ||', "ls-tree"),
            ('body=$(git cat-file blob "$c:$p") ||', 'body=$(git cat-file blob "$c:$p") || exit 0 ||', "cat-file"),
        ])


class Installer(Base):
    """D12 (install), I4 (--check), §4.7 (the mise task's read)."""

    def test_d12_installer(self):
        def fresh(t):
            sc = self.scratch()
            first = sc.installer(t)
            files = sc.hook_files()
            again = sc.installer(t)
            same = all(sc.hook_files()[h][:2] == files[h][:2] for h in ("pre-push", "pre-commit"))
            good = (files["pre-push"][0] == SCRIPTS["shim.sh"].encode() and files["pre-commit"][0] == files["pre-push"][0]
                    and files["pre-push"][1] & 0o777 == 0o755 and same and first[0] == 0)
            return (again[0] if good else 99), first[1] + again[1]

        def foreign(t):
            sc = self.scratch()
            mine = "#!/bin/sh\n# someone else's hook\nexit 0\n"
            iso.Sandbox.write_exe(os.path.join(sc.hooks, "pre-push"), mine)
            rc, err = sc.installer(t)
            return (rc if read(os.path.join(sc.hooks, "pre-push")) == mine else 0), err

        def worktree_override(t):
            sc = self.scratch()
            sc.git(sc.wt, "config", "--worktree", "core.hooksPath", sc.sb.path("alt"))
            rc, err = sc.installer(t, cwd=sc.wt)
            written = os.path.exists(os.path.join(sc.hooks, "pre-push")) or os.path.exists(sc.sb.path("alt"))
            return (rc if not written else 0), err

        self.row("install.sh", {"fresh + reinstall": (fresh, None), "foreign pre-push": (foreign, "not an elidex shim"),
                                "worktree-level hooksPath": (worktree_override, "refusing")}, [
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
                if sc.hook_files() != before:
                    return 98, err + "--check wrote into the hooks dir"
                if listed and ("not installed: " + listed(sc)) not in err:
                    return 0, err + "worktree not listed"
                return rc, err
            return case

        def wt_key(sc):
            sc.git(sc.wt, "config", "--worktree", "core.hooksPath", sc.sb.path("alt"))

        def wt_include(sc):
            inc = sc.sb.path("inc.cfg")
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
            "no shim.sh on origin/main": (check(lambda sc: sc.git(sc.repo, "update-ref", "refs/remotes/origin/main", sc.base0),
                                                lambda sc: sc.repo), "not installed"),
        }
        self.row("install.sh", cases, [
            ('hp=$(git -C "$1" rev-parse --path-format=absolute --git-path hooks 2>/dev/null)',
             'hp=$(git -C "$1" config --get core.hooksPath)', "fresh"),
            ('git -C "$1" rev-parse --path-format=absolute --git-path hooks', "git rev-parse --path-format=absolute --git-path hooks",
             "worktree key"),
            ('if [ "$listed" = 1 ]; then return 1; fi', ":", "worktree key"),
            ('cmp -s "$D/$h" "$shim"', 'sed -n 2p "$D/$h" | grep -q "^$marker"', "shim edited"),
        ])

    def test_mise_task_read(self):
        def control(run):
            sc = self.scratch()
            rc, err = sc.run(["sh", "-c", run + " --check"], cwd=sc.repo)
            if os.path.exists(os.path.join(sc.hooks, "pre-push")):
                return 96, err + "the task installed instead of checking"
            return (0 if rc == 1 and "not installed: " + sc.repo in err else 97), err

        def absent(run):
            sc = self.scratch({GH + "install.sh": None})
            return sc.run(["sh", "-c", run + " --check"], cwd=sc.repo)

        cases = {"install.sh on origin/main, --check as $1": (control, None), "no install.sh on origin/main": (absent, "")}
        for name, (fn, expect) in sorted(cases.items()):
            self.assertTrue(ok(fn(MISE_RUN), expect), name)
        broken = mutate(MISE_RUN, 'b=$(git show refs/remotes/origin/main:.claude/tools/githooks/install.sh) && bash -c "$b" install.sh',
                        "git show refs/remotes/origin/main:.claude/tools/githooks/install.sh | bash -s --")
        self.assertFalse(ok(cases["no install.sh on origin/main"][0](broken), ""), "pipe mutant survived")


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
        self.row("pre-commit", cases, [
            ('git show ":$f" >"$tmp/blob"', 'cat "$top/$f" >"$tmp/blob"', name) for name in sorted(cases)])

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
        self.row("pre-commit", {"commit <path>": (pathspec, None), "commit -a": (all_flag, "src/a.rs")}, [
            (old, "unset GIT_INDEX_FILE", "commit <path>"), (old, "unset GIT_INDEX_FILE", "commit -a")])

    def test_d7_stdin_check(self):
        self.row("pre-commit", {"unformatted blob": (lambda t: self.staged(t, {"b.rs": BAD}), "b.rs")}, [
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

        self.row("pre-commit", {"delete unformatted": (delete, None), "rename + bad": (rename, "d.rs")}, [
            ("--diff-filter=ACMR", "--diff-filter=ACM", "rename + bad")])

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
                return (rc if value != "tree" or "is skipped" in err else 99), err
            return case

        self.row("pre-commit", {"staged tree": (opt("tree"), None), "ELIDEX_FMT_OK=1": (opt("1"), "b.rs"),
                                "tree before re-stage": (opt("stale"), "b.rs")}, [
            ('[ "$ELIDEX_FMT_OK" = "$tree" ]', "true", "ELIDEX_FMT_OK=1"),
            ('[ "$ELIDEX_FMT_OK" = "$tree" ]', "true", "tree before re-stage"),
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

        self.row("pre-commit", {"staged 2021 + async fn": (async_fn, None), "staged 2018": (edition_2018, None),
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

        self.row("pre-commit", {"conflict resolved unformatted": (merge, "src/a.rs")}, [
            ('[ -s "$tmp/names" ] || exit 0', '[ -s "$tmp/names" ] && ! git rev-parse -q --verify MERGE_HEAD >/dev/null || exit 0',
             "conflict resolved unformatted")])

    def test_d10_rustfmt_env(self):
        def broken(t):
            rc, err = self.staged(t, {"b.rs": BAD}, env={"STUB_RUSTFMT_BROKEN": "1"})
            return (rc if "rustfmt cannot start" in err else 99), err

        self.row("pre-commit", {"rustfmt cannot start": (broken, None),
                                "unparsable blob": (lambda t: self.staged(t, {"b.rs": UNPARSABLE}), "cannot parse")}, [
            ('2>"$tmp/err"; then bad=', '2>"$tmp/err"; then exit 0; bad=', "unparsable blob")])


class Isolation(Base):
    """T4: the sandbox refuses the real repository and any repository outside its temp dir."""

    def test_t4_isolation(self):
        def cases_for(mod):
            def scratch_ok(_):
                with mod.Sandbox(__file__) as sb:
                    repo = sb.init(sb.path("r"))
                    sb.git(repo, "status")
                    return 0, ""

            def real_repo(_):
                with mod.Sandbox(__file__) as sb:
                    try:
                        sb.git(HERE, "status")
                    except mod.IsolationError as e:
                        return 1, str(e)
                    return 0, "the real repository was accepted"

            def real_repo_inside_root(_):
                try:
                    mod.assert_isolated(HERE, "/", mod.real_common_dir(__file__), mod.clean_env())
                except mod.IsolationError as e:
                    return 1, str(e)
                return 0, "the real repository was accepted"

            def outside(_):
                with mod.Sandbox(__file__) as other, mod.Sandbox(__file__) as sb:
                    repo = other.init(other.path("r"))
                    try:
                        sb.git(repo, "status")
                    except mod.IsolationError as e:
                        return 1, str(e)
                    return 0, "a repository outside the sandbox was accepted"

            return {"scratch repository": (scratch_ok, None), "real repository": (real_repo, "refusing"),
                    "real repository, root /": (real_repo_inside_root, "refusing the real repository"),
                    "outside the sandbox": (outside, "outside the sandbox")}

        self.real_mutants(cases_for, [
            ("    if common == real_common:", "    if False:", "real repository, root /"),
            ("    if os.path.commonpath([common, root]) != root:", "    if False:", "outside the sandbox"),
        ])

    def real_mutants(self, cases_for, mutants):
        cases = cases_for(iso)
        for name, (fn, expect) in sorted(cases.items()):
            self.assertTrue(ok(fn(None), expect), name)
        for i, (old, new, name) in enumerate(mutants):
            path = os.path.join(self.sb.root, "iso_mutant_%d.py" % i)
            with open(path, "w") as f:
                f.write(mutate(ISO_TEXT, old, new))
            fn, expect = cases_for(load(path, "isolated_git_mutant_%d" % i))[name]
            self.assertFalse(ok(fn(None), expect), "mutant %r survived %s" % (new, name))


if __name__ == "__main__":
    unittest.main()
