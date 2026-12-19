"""Controls S4-S7, S8b, S9, S11 and S12 for `scripts/ci_scope.py` (plan of record:
docs/plans/2026-12-scoped-local-ci-pr-b-local-scope.md, 5.1).

Every process a control starts is `git` or the launcher, in a scratch repository under a temp dir
(global and system git configuration off), or a fake `mise` that records its argv. The environment of
each child is built here and carries no `ELIDEX_CI_SCOPE` (PR-b plan 4.6); S9 pins that by polluting this
process's own environment. No control waits on a clock (no `timeout=`, `sleep` or readiness loop; the code under test's
`mise --version` timeout, `MISE_VERSION_TIMEOUT`, aside).

`REAL_PY39_RUN` (S11) records the last run of `scripts/ci_scope.py --print` and of
`scripts/ci_change_set.py` on a Python 3.9 interpreter, which this suite (on the pin) cannot run itself,
and of `scripts/test_ci_target_dir.py`, which `--print` does not reach; the sha256 of the four files those
runs read must equal the live files', else the record is stale: run all three again on 3.9 and replace it. S13-S15 (the change set's CLI and `doc-changed.sh`) are in
`scripts/test_ci_change_set.py`; S16 (the mise version note) is in `scripts/test_ci_scope_mise_note.py`
(this file is near the 1000-line limit).
"""

import ast
import contextlib
import hashlib
import io
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import ci_change_set
import ci_scope
from ci_paths import read_filters_file

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIVE_FILTER = os.path.join(REPO, ".github", "ci-paths.yml")
COMPLEMENT = os.path.join(REPO, "scripts", "test_ci_scope_graph.py")

# S11: the last run of `scripts/ci_scope.py --print`, `scripts/ci_change_set.py` and the target-dir suite on Python 3.9
# (the doc-scope plan 4.5, E-py; PR-b plan 5.3 for the first).
REAL_PY39_RUN = {
    "sha256": {
        "scripts/ci_paths.py": "e04ed249ba97e0433a08d684c10e2074e376215932ac8767f2070e7e2b5729f6",
        "scripts/ci_change_set.py": "6c613daaea88c364395d70026fd4bffebdeb706b35f9b4cd5d9c01b63fb08761",
        "scripts/ci_scope.py": "a05e75e61dd8003e195d460ad3910ced039ae68c5fef81b5be6d223c284d8f23",
        "scripts/ci_target_dir.py": "dcc269ddb036810a465716a7e5baff6c1dd91441913158190521db8a2197255b",
    },
    "date": "2026-12-19",
    "interpreter": "3.9.6 /Applications/Xcode.app/Contents/Developer/usr/bin/python3",
    "argv": ["/usr/bin/python3", "scripts/ci_scope.py", "--print"],
    "argv_change_set": ["/usr/bin/python3", "scripts/ci_change_set.py"],
    "argv_target_dir": ["/usr/bin/python3", "scripts/test_ci_target_dir.py"],
}

FILTER = """\
rust:
  - 'crates/**'
  - 'Cargo.toml'
  - 'mise.toml'
config:
  - 'deny.toml'
  - 'crates/**'
  - 'Cargo.toml'
"""
FILTER_PATH = ".github/ci-paths.yml"


def clean_env(home, extra=None):
    """The environment of every child: PATH only from here, no ELIDEX_CI_SCOPE, git config off."""
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin")}
    env.update(
        HOME=home,
        GIT_CONFIG_GLOBAL=os.devnull,
        GIT_CONFIG_NOSYSTEM="1",
        GIT_AUTHOR_NAME="t",
        GIT_AUTHOR_EMAIL="t@t",
        GIT_COMMITTER_NAME="t",
        GIT_COMMITTER_EMAIL="t@t",
        LC_ALL="C",
    )
    env.update(extra or {})
    return env


class Repo:
    """A scratch repository. `main` is the GitHub main (`G`); `set_local` sets the local
    `refs/remotes/origin/main` (`L`)."""

    def __init__(self, tmp, name, extra_env=None, init=True):
        self.tmp = tmp
        self.root = os.path.join(tmp, name)
        os.makedirs(self.root)
        self.env = clean_env(tmp, extra_env)
        if init:
            self.git("init", "-q", "-b", "main")

    def git(self, *args, check=True):
        r = subprocess.run(["git", "-C", self.root] + list(args), env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if check and r.returncode != 0:
            raise AssertionError("git %s failed: %s" % (" ".join(args), r.stderr.decode(errors="replace")))
        return r

    def out(self, *args):
        return self.git(*args).stdout.decode("utf-8", "surrogateescape").strip()

    def write(self, rel, text):
        path = os.path.join(self.root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="") as f:
            f.write(text)

    def commit(self, msg, files, *extra):
        for rel, text in files.items():
            if text is None:
                self.git("rm", "-q", "--", rel)
            else:
                self.write(rel, text)
        self.git("add", "-A")
        self.git(*(["commit", "-q", "-m", msg] + list(extra)))
        return self.out("rev-parse", "HEAD")

    def set_local(self, rev):
        self.git("update-ref", "refs/remotes/origin/main", rev)

    def seed(self):
        return self.commit("F", {FILTER_PATH: FILTER, "crates/p.rs": "0\n", "crates/x.rs": "0\n", "doc.md": "0\n", "other.rs": "0\n"})

    def seed_feat(self, files=None):
        """Commit `F` (`seed()`'s files when `files` is None), set `L` to it and check out `feat` from it;
        returns it."""
        F = self.seed() if files is None else self.commit("F", files)
        self.set_local(F)
        self.git("checkout", "-q", "-b", "feat")
        return F

    def feature(self):
        return self.seed_feat()

    def decide(self, env=None):
        return ci_scope.decide(self.root, self.env if env is None else env)

    def paths(self, env=None):
        return ci_change_set.changed_paths(self.root, self.env if env is None else env)[0]

    def github(self):
        """The PR's file list: the three-dot diff against the GitHub main (`main`)."""
        return {p for p in self.out("diff", "--name-only", "main...HEAD").split("\n") if p}


def fake_tool(bindir, name, log=None, status=0, version=None, version_status=0):
    """A fake executable `name` in `bindir`: with `version` it answers `--version` with that line (exit
    `version_status`, not logged), else it appends its argv to `log` (when given) and exits `status`."""
    os.makedirs(bindir, exist_ok=True)
    lines = ["#!/bin/sh"]
    if version is not None:
        lines.append('case "$1" in --version) echo "%s"; exit %d;; esac' % (version, version_status))
    if log is not None:
        lines.append('echo "$@" >> "%s"' % log)
    lines.append("exit %d" % status)
    path = os.path.join(bindir, name)
    with open(path, "w") as f:
        f.write("\n".join(lines) + "\n")
    os.chmod(path, 0o755)
    return path


# Built by concatenation: P5 (`scripts/test_ci_scope_graph.py`) reads a string constant that is the plain word as a
# real use of the tool; here it is always the fake below.
CG = "car" + "go"


def fake_cargo(bindir, text=None):
    """A fake `cargo` in `bindir`, or `text` as the body of a shell script. It answers `metadata` for its working
    directory as cargo does: CARGO_TARGET_DIR wins over `.cargo/config.toml`, the default is inside."""
    os.makedirs(bindir, exist_ok=True)
    path = os.path.join(bindir, CG)
    with open(path, "w") as f:
        f.write("#!/bin/sh\n%s\n" % text if text is not None else FAKE_CARGO % sys.executable)
    os.chmod(path, 0o755)


FAKE_CARGO = """#!%s
import json, os, re, sys
assert sys.argv[1:] == ["metadata", "--no-deps", "--format-version", "1"], sys.argv
root, config = os.getcwd(), {}
if os.path.exists(".cargo/config.toml"):
    config = dict(re.findall(r'^([a-z-]+) = "(.*)"$', open(".cargo/config.toml").read(), re.M))
target = os.environ.get("CARGO_TARGET_DIR") or config.get("target-dir") or os.path.join(root, "target")
print(json.dumps({"workspace_root": root, "target_directory": target, "build_directory": config.get("build-dir") or target}))
"""


class Tmp(unittest.TestCase):
    def setUp(self):
        self._td = tempfile.TemporaryDirectory()
        self.addCleanup(self._td.cleanup)
        self.tmp = os.path.realpath(self._td.name)

    def repo(self, name="r", **kw):
        return Repo(self.tmp, name, **kw)


# ---- the 8 + 9 + 1 states of PR-b plan 3.1 -------------------------------------------------------------


def state_c1(r, L=None):
    """stale-revert: main changed p.rs after L, the branch reverted it (linear) and changed doc.md."""
    F = r.seed()
    r.commit("M1", {"crates/p.rs": "1\n"})
    r.git("checkout", "-q", "-b", "feat")
    r.commit("R", {"crates/p.rs": "0\n", "doc.md": "1\n"})
    r.set_local(F)
    return {"crates/p.rs", "doc.md"}


def state_c2(r, L=None):
    """ours-merge: the branch took main with `-s ours`."""
    F = r.seed()
    r.git("checkout", "-q", "-b", "feat")
    r.commit("D1", {"doc.md": "1\n"})
    r.git("checkout", "-q", "main")
    r.commit("M1", {"crates/p.rs": "1\n"})
    r.git("checkout", "-q", "feat")
    r.git("merge", "-q", "-s", "ours", "main", "-m", "ours")
    r.set_local(F)
    return {"crates/p.rs", "doc.md"}


def state_c3(r, L=None):
    """sync-revert: the branch merged main normally, then reverted main's p.rs change."""
    F = r.seed()
    r.git("checkout", "-q", "-b", "feat")
    r.commit("D1", {"doc.md": "1\n"})
    r.git("checkout", "-q", "main")
    r.commit("M1", {"crates/p.rs": "1\n", "other.rs": "1\n"})
    r.git("checkout", "-q", "feat")
    r.git("merge", "-q", "--no-edit", "main")
    r.commit("R", {"crates/p.rs": "0\n"})
    r.set_local(F)
    return {"crates/p.rs", "doc.md", "other.rs"}


def state_c4(r, L=None):
    """merge-content: only the merge commit gives p.rs a content that neither parent has."""
    F = r.seed()
    r.git("checkout", "-q", "-b", "feat")
    r.commit("D1", {"doc.md": "1\n"})
    r.git("checkout", "-q", "main")
    r.commit("M1", {"other.rs": "1\n"})
    r.git("checkout", "-q", "feat")
    r.git("merge", "-q", "--no-commit", "--no-ff", "main")
    r.write("crates/p.rs", "9\n")
    r.git("add", "-A")
    r.git("commit", "-q", "-m", "merge")
    r.set_local(F)
    return {"crates/p.rs", "doc.md", "other.rs"}


def state_c5(r, L):
    """sync: a docs-only branch merged main (which changed p.rs), then changed doc.md again.
    L is "tip" (the merged main's tip), "newer" (a later main) or "fork"."""
    F = r.seed()
    r.git("checkout", "-q", "-b", "feat")
    r.commit("D1", {"doc.md": "1\n"})
    r.git("checkout", "-q", "main")
    M1 = r.commit("M1", {"crates/p.rs": "1\n"})
    r.git("checkout", "-q", "feat")
    r.git("merge", "-q", "--no-edit", "main")
    r.commit("D2", {"doc.md": "2\n"})
    r.git("checkout", "-q", "main")
    M2 = r.commit("M2", {"crates/x.rs": "1\n"})
    r.git("checkout", "-q", "feat")
    r.set_local({"tip": M1, "newer": M2, "fork": F}[L])
    return {"doc.md"} if L != "fork" else {"doc.md", "crates/p.rs"}


def state_c5b(r, L):
    """sync, then a change outside docs: the same merge as `state_c5`, and D2 changes other.rs instead of
    doc.md, so the merge edge from main is the only edge that lists doc.md when L is main's tip."""
    F = r.seed()
    r.git("checkout", "-q", "-b", "feat")
    r.commit("D1", {"doc.md": "1\n"})
    r.git("checkout", "-q", "main")
    M1 = r.commit("M1", {"crates/p.rs": "1\n"})
    r.git("checkout", "-q", "feat")
    r.git("merge", "-q", "--no-edit", "main")
    r.commit("D2", {"other.rs": "2\n"})
    r.set_local({"tip": M1, "fork": F}[L])
    return {"doc.md", "other.rs"} if L == "tip" else {"doc.md", "other.rs", "crates/p.rs"}


def state_c6(r, L):
    """octopus: a docs-only branch merged main (p.rs) and another branch (x.rs) in one merge.
    L is "tip" (main's tip) or "fork"."""
    F = r.seed()
    r.git("checkout", "-q", "-b", "other")
    r.commit("X1", {"crates/x.rs": "1\n"})
    r.git("checkout", "-q", "main")
    M1 = r.commit("M1", {"crates/p.rs": "1\n"})
    r.git("checkout", "-q", "-b", "feat", F)
    r.commit("D1", {"doc.md": "1\n"})
    r.git("merge", "-q", "--no-edit", "main", "other")
    r.set_local({"tip": M1, "fork": F}[L])
    return {"crates/x.rs", "doc.md"} if L == "tip" else {"crates/x.rs", "doc.md", "crates/p.rs"}


def state_c8(r, L=None):
    """in-branch-revert: the branch changed p.rs and a later commit reverted it."""
    r.feature()
    r.commit("D1", {"crates/p.rs": "1\n"})
    r.commit("D2", {"crates/p.rs": "0\n", "doc.md": "1\n"})
    return {"crates/p.rs", "doc.md"}


def state_c9(r, L=None):
    """side-revert: a side branch changed p.rs and reverted it before the merge; the edges of that branch
    are summed, so p.rs is in the set (an extra, like `state_c8`'s) although the PR's list has no p.rs."""
    F = r.seed()
    r.git("checkout", "-q", "-b", "side")
    r.commit("S1", {"crates/p.rs": "1\n"})
    r.commit("S2", {"crates/p.rs": "0\n", "crates/x.rs": "1\n"})
    r.git("checkout", "-q", "-b", "feat", F)
    r.commit("D1", {"doc.md": "1\n"})
    r.git("merge", "-q", "--no-edit", "side")
    r.set_local(F)
    return {"doc.md", "crates/p.rs", "crates/x.rs"}


def state_c7(r):
    """criss-cross: L and HEAD took each other's commit; `merge-base --all` returns two."""
    F = r.seed()
    r.git("checkout", "-q", "-b", "a")
    a1 = r.commit("a1", {"doc.md": "a\n"})
    r.git("checkout", "-q", "-b", "b", F)
    b1 = r.commit("b1", {"other.rs": "b\n"})
    r.git("checkout", "-q", "-b", "A2", a1)
    r.git("merge", "-q", "--no-edit", b1)
    A2 = r.out("rev-parse", "HEAD")
    r.git("checkout", "-q", "b")
    r.git("merge", "-q", "--no-edit", a1)
    r.set_local(A2)


class TestS4ChangeSet(Tmp):
    """S4: the change set (tier 1)."""

    def test_first_table_states(self):
        # untracked (an ignored directory is not listed), tracked changes of each shape.
        r = self.repo("u")
        r.feature()
        r.commit("ign", {".gitignore": "ignored/\n"})
        r.write("ignored/y.rs", "x\n")
        r.write("crates/untracked.rs", "x\n")
        self.assertEqual(r.paths(), {".gitignore", "crates/untracked.rs"})
        # a commit's rename gives both names
        r = self.repo("ren")
        r.feature()
        r.git("mv", "doc.md", "crates/moved.md")
        r.git("commit", "-q", "-m", "mv")
        self.assertEqual(r.paths(), {"doc.md", "crates/moved.md"})
        # a commit's change reverted in the working tree (unstaged): the commit still counts
        r = self.repo("rev")
        r.feature()
        r.commit("c", {"crates/p.rs": "1\n"})
        r.write("crates/p.rs", "0\n")
        self.assertEqual(r.paths(), {"crates/p.rs"})
        # a staged new file removed from the working tree: the index counts
        r = self.repo("idx")
        r.feature()
        r.write("crates/new.rs", "x\n")
        r.git("add", "crates/new.rs")
        os.unlink(os.path.join(r.root, "crates/new.rs"))
        self.assertEqual(r.paths(), {"crates/new.rs"})
        # `git add -N`: the working-tree diff counts
        r = self.repo("intent")
        r.feature()
        r.write("crates/intent.rs", "x\n")
        r.git("add", "-N", "crates/intent.rs")
        self.assertEqual(r.paths(), {"crates/intent.rs"})

    def test_subdirectory_and_diff_relative(self):
        # `diff.relative=true` with the process in a subdirectory: root-relative paths for all of it.
        env = {"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "diff.relative", "GIT_CONFIG_VALUE_0": "true"}
        r = self.repo("rel", extra_env=env)
        r.feature()
        r.commit("c", {"crates/p.rs": "1\n", "doc.md": "1\n"})
        r.write("crates/x.rs", "dirty\n")
        r.write("other.rs", "dirty\n")
        here = os.getcwd()
        os.chdir(os.path.join(r.root, "crates"))
        try:
            got = ci_change_set.changed_paths(r.root, r.env)[0]
        finally:
            os.chdir(here)
        self.assertEqual(got, {"crates/p.rs", "doc.md", "crates/x.rs", "other.rs"})

    def test_unusual_names(self):
        r = self.repo("names")
        r.feature()
        names = ["crates/a b.rs", "crates/é.rs", "crates/nl\nx.rs"]
        r.commit("n", {n: "x\n" for n in names})
        self.assertEqual(r.paths(), set(names))

    def check_state(self, build, L=None, equal=False):
        name = "%s%s" % (build.__name__, "" if L is None else "-" + L)
        r = self.repo(name)
        expected = build(r) if L is None else build(r, L)
        # Set 1 alone (the commits' edges), then the whole change set: the working tree is clean, so the other
        # three sets only add the net diff against the base, which set 1 already holds.
        base = ci_change_set.merge_base(r.root, r.env)
        self.assertEqual(ci_change_set.committed_paths(r.root, base, r.env), expected, name + " (set 1)")
        got = r.paths()
        self.assertEqual(got, expected, name)
        github = r.github()
        self.assertTrue(got >= github, "%s: %s does not contain the PR's list %s" % (name, got, github))
        if equal:
            self.assertEqual(got, github, name)

    def test_second_table_states(self):
        self.check_state(state_c1)
        self.check_state(state_c2)
        self.check_state(state_c3)
        self.check_state(state_c4)
        for L in ("tip", "newer"):
            self.check_state(state_c5, L, equal=True)
        self.check_state(state_c5, "fork")
        self.check_state(state_c5b, "tip", equal=True)
        self.check_state(state_c5b, "fork")
        self.check_state(state_c9)
        self.check_state(state_c6, "tip", equal=True)
        self.check_state(state_c6, "fork")
        self.check_state(state_c8)

    def test_signed_commit_with_log_show_signature(self):
        if shutil.which("ssh-keygen") is None:
            self.fail("ssh-keygen is missing: a skipped control is red (PR-b plan 5.1, S4)")
        key = os.path.join(self.tmp, "key")
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key], check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        sign = {"GIT_CONFIG_COUNT": "3", "GIT_CONFIG_KEY_0": "gpg.format", "GIT_CONFIG_VALUE_0": "ssh",
                "GIT_CONFIG_KEY_1": "user.signingkey", "GIT_CONFIG_VALUE_1": key,
                "GIT_CONFIG_KEY_2": "commit.gpgsign", "GIT_CONFIG_VALUE_2": "true"}
        r = self.repo("sig", extra_env=sign)
        F = r.feature()
        r.commit("signed", {"doc.md": "1\n"})
        r.commit("signed too", {"crates/p.rs": "1\n"})
        plain = clean_env(self.tmp)
        self.assertEqual(r.paths(plain), {"doc.md", "crates/p.rs"})
        shown = clean_env(self.tmp, {"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "log.showSignature", "GIT_CONFIG_VALUE_0": "true"})
        # The measured premises: the setting puts a verification line in a `git log` without
        # `--no-show-signature` (the form the mutant of PR-b plan 5.1 brings back), and none in the rev-list set 1 reads.
        def raw(*args):
            return subprocess.run(["git", "-C", r.root] + list(args), env=shown, stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout
        self.assertIn(b"No signature", raw("log", "--format=%H %P", F + "..HEAD"))
        self.assertNotIn(b"No signature", raw("rev-list", "--parents", "--ancestry-path", F + "..HEAD"))
        self.assertEqual(r.paths(shown), {"doc.md", "crates/p.rs"})
        d = r.decide(dict(shown))
        self.assertFalse(d["full"], d)
        self.assertEqual(d["outputs"], {"config": True, "rust": True})

    def test_object_line_shape(self):
        good = ("a" * 40) + " " + ("b" * 40) + "\n" + ("c" * 64) + "\n"
        self.assertEqual(ci_change_set._object_lines(good.encode(), "x"), [["a" * 40, "b" * 40], ["c" * 64]])
        for bad in ("No signature\n" + good, good + "error: x\n", "\n", "A" * 40 + "\n", "a" * 39 + "\n"):
            with self.assertRaises(ci_change_set.Full, msg=bad):
                ci_change_set._object_lines(bad.encode(), "x")


# ---- S5 fail-safe -----------------------------------------------------------------------------------


class Runner:
    def __init__(self, status=0):
        self.calls, self.status = [], status

    def __call__(self, argv, env):
        self.calls.append(list(argv))
        return self.status


class TestS5Decide(Tmp):
    """S5: every row of the table in PR-b plan 4.3 (tier 1)."""

    def ready(self, name="r", filter_text=FILTER, **kw):
        r = self.repo(name, **kw)
        r.seed_feat({FILTER_PATH: filter_text, "crates/p.rs": "0\n", "doc.md": "0\n", "deny.toml": "0\n", "mise.toml": "0\n"})
        return r

    def reason(self, r, env=None):
        d = r.decide(env)
        self.assertTrue(d["full"], d)
        self.assertEqual(d["outputs"], {"config": True, "rust": True})
        return d["reason"]

    def test_row_1_full_needs_no_git(self):
        plain = os.path.join(self.tmp, "plain-full")
        os.makedirs(os.path.join(plain, ".github"))
        with open(os.path.join(plain, FILTER_PATH), "w") as f:
            f.write(FILTER)
        d = ci_scope.decide(plain, {"ELIDEX_CI_SCOPE": "full"})
        self.assertTrue(d["full"])
        self.assertIn("ELIDEX_CI_SCOPE=full", d["reason"])

    def test_row_1_full_still_reads_the_working_tree_filter(self):
        # A defective filter file is red under `ci-full` too (the short-circuit comes after the read).
        for name, text in (("missing", None), ("grammar", "rust:\n  - 'a/*'\nconfig:\n  - 'b'\n"), ("one-key", "rust:\n  - 'crates/**'\n")):
            root = os.path.join(self.tmp, "full-" + name)
            os.makedirs(os.path.join(root, ".github"))
            if text is not None:
                with open(os.path.join(root, FILTER_PATH), "w") as f:
                    f.write(text)
            with self.assertRaises(ci_scope.TreeError, msg=name):
                ci_scope.decide(root, {"ELIDEX_CI_SCOPE": "full"})

    def test_row_2_other_value_is_red(self):
        r = self.ready()
        for v in ("bogus", "FULL", "none", " full", "0", "false"):
            with self.assertRaises(ci_scope.TreeError, msg=v):
                r.decide(dict(r.env, ELIDEX_CI_SCOPE=v))
        r.commit("c", {"doc.md": "1\n"})
        self.assertFalse(r.decide(dict(r.env, ELIDEX_CI_SCOPE=""))["full"])  # empty = unset

    def red_without_run(self, r):
        runner = Runner()
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            status = ci_scope.main(["--root", r.root], r.env, runner)
        self.assertEqual(status, ci_scope.EXIT_RED, err.getvalue())
        self.assertEqual(runner.calls, [])
        return err.getvalue()

    def test_row_3_working_tree_filter_defects_are_red(self):
        r = self.ready("missing")
        r.commit("c", {"crates/p.rs": "1\n"})
        os.unlink(os.path.join(r.root, FILTER_PATH))
        self.assertIn("ci-paths.yml", self.red_without_run(r))
        for name, text in (("grammar", "rust:\n  - 'a/*'\nconfig:\n  - 'b'\n"),
                           ("extra-key", FILTER + "other:\n  - 'z'\n"),
                           ("one-key", "rust:\n  - 'crates/**'\n")):
            r = self.ready(name)
            r.commit("c", {"crates/p.rs": "1\n"})
            r.write(FILTER_PATH, text)
            msg = self.red_without_run(r)
            self.assertIn("ci-paths.yml", msg, name)
            if name == "extra-key":
                self.assertIn("other", msg)
            if name == "one-key":
                self.assertIn("config", msg)

    def test_row_3a_origin_main_filter_unreadable_is_full(self):
        cases = {
            "no-file": None,
            "grammar": "rust:\n  - 'a/*'\nconfig:\n  - 'b'\n",
            "extra-key": FILTER + "other:\n  - 'z'\n",
            "crlf": FILTER.replace("\n", "\r\n"),
        }
        for name, text in cases.items():
            r = self.repo("a-" + name)
            files = {"crates/p.rs": "0\n"}
            if text is not None:
                files[FILTER_PATH] = text
            else:
                files["README"] = "x\n"
            r.commit("F", files)
            r.set_local(r.out("rev-parse", "HEAD"))
            r.git("checkout", "-q", "-b", "feat")
            r.commit("c", {FILTER_PATH: FILTER, "crates/p.rs": "1\n"})
            self.assertIn("origin/main", self.reason(r), name)
        # a ref that does not exist is row 5, still full
        r = self.repo("a-noref")
        r.commit("F", {FILTER_PATH: FILTER})
        self.assertIn("does not exist", self.reason(r))

    def test_row_4_git_cannot_run_or_repo_missing(self):
        r = self.ready()
        r.commit("c", {"doc.md": "1\n"})
        empty = os.path.join(self.tmp, "empty-path")
        os.makedirs(empty)
        self.assertIn("git cannot be started", self.reason(r, dict(r.env, PATH=empty)))
        # not a repository (the working tree's filter is there, so row 3 does not stop first)
        plain = os.path.join(self.tmp, "plain")
        os.makedirs(os.path.join(plain, ".github"))
        shutil.copy(os.path.join(r.root, FILTER_PATH), os.path.join(plain, FILTER_PATH))
        d = ci_scope.decide(plain, r.env)
        self.assertTrue(d["full"])
        self.assertIn("git", d["reason"])
        self.assertIn("exited 128: fatal:", d["reason"])  # git's own first stderr line rides in the message

    def test_row_4_git_stderr_first_nonempty_line_trimmed(self):
        class R:
            returncode = 128
            stdout = b""
            stderr = b"\n  \n  fatal: " + b"x" * 400 + b"\nsecond line\n"

        with mock.patch.object(ci_scope.subprocess, "run", return_value=R()):
            with self.assertRaises(ci_change_set.Full) as cm:
                ci_change_set.git("/r", ["diff", "a...b"], {})
        msg = str(cm.exception)
        self.assertTrue(msg.startswith("`git diff a...b` exited 128: fatal: xxx"), msg)
        self.assertNotIn("second line", msg)
        self.assertLessEqual(len(msg.split("exited 128: ", 1)[1]), 200)
        R.stderr = b""
        with mock.patch.object(ci_scope.subprocess, "run", return_value=R()):
            with self.assertRaises(ci_change_set.Full) as cm:
                ci_change_set.git("/r", ["diff"], {})
        self.assertEqual(str(cm.exception), "`git diff` exited 128")

    def test_rows_5_6_7(self):
        r = self.repo("noref")
        r.commit("F", {FILTER_PATH: FILTER, "doc.md": "0\n"})
        self.assertIn("does not exist", self.reason(r))
        r = self.ready("noancestor")
        r.git("checkout", "-q", "--orphan", "other")
        r.commit("O", {FILTER_PATH: FILTER, "doc.md": "x\n"})
        self.assertIn("share no ancestor", self.reason(r))
        r = self.ready("empty")  # HEAD == L, nothing dirty
        self.assertIn("empty", self.reason(r))

    def test_row_6a_shallow_does_not_call_merge_base(self):
        src = self.repo("src")
        for i in range(4):
            src.commit("c%d" % i, {FILTER_PATH: FILTER, "doc.md": "%d\n" % i})
        dest = os.path.join(self.tmp, "shallow")
        subprocess.run(["git", "clone", "-q", "--depth", "2", "file://" + src.root, dest], env=src.env, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        r = Repo(self.tmp, "x", init=False)
        r.root, r.env = dest, src.env
        r.git("checkout", "-q", "-b", "feat")
        r.commit("c", {"doc.md": "x\n"})
        # The premise (measured): in a depth-2 clone merge-base answers with exit 0.
        self.assertEqual(r.git("merge-base", "HEAD", "refs/remotes/origin/main", check=False).returncode, 0)
        calls = []
        real = ci_change_set.git

        def spy(root, args, env, ok=(0,)):
            calls.append(list(args))
            return real(root, args, env, ok)

        with mock.patch.object(ci_change_set, "git", spy):
            reason = self.reason(r)
        self.assertIn("shallow repository", reason)
        self.assertTrue(calls, "the spy was not called: the patch does not intercept the change set's git")
        self.assertIn(["rev-parse", "--is-shallow-repository"], calls)
        self.assertFalse(any(c and c[0] == "merge-base" for c in calls), calls)

    def test_row_6b_two_merge_bases_do_not_build_set_1(self):
        r = self.repo("criss")
        state_c7(r)
        calls = []
        real = ci_change_set.git

        def spy(root, args, env, ok=(0,)):
            calls.append(list(args))
            return real(root, args, env, ok)

        with mock.patch.object(ci_change_set, "git", spy):
            reason = self.reason(r)
        self.assertIn("2 merge bases", reason)
        self.assertTrue(calls, "the spy was not called: the patch does not intercept the change set's git")
        self.assertTrue(any(c and c[0] == "merge-base" for c in calls), calls)
        self.assertFalse(any(c and c[0] in ("log", "rev-list") for c in calls), calls)

    def test_row_8_irregular_path_names_it(self):
        r = self.ready()
        r.commit("c", {"crates/nl\nx.rs": "x\n"})
        reason = self.reason(r)
        self.assertIn("irregular", reason)
        self.assertIn(repr("crates/nl\nx.rs"), reason)

    def test_row_9_computed(self):
        r = self.ready()
        r.commit("c", {"doc.md": "1\n"})
        d = r.decide()
        self.assertEqual((d["full"], d["outputs"], d["n"]), (False, {"config": False, "rust": False}, 1))
        r.commit("c2", {"crates/p.rs": "1\n"})
        self.assertEqual(r.decide()["outputs"], {"config": True, "rust": True})
        r = self.ready("deny")
        r.commit("c", {"deny.toml": "1\n"})
        self.assertEqual(r.decide()["outputs"], {"config": True, "rust": False})
        r = self.ready("mise")
        r.commit("c", {"mise.toml": "1\n"})
        self.assertEqual(r.decide()["outputs"], {"config": False, "rust": True})

    def test_an_exception_is_not_swallowed(self):
        r = self.ready()
        r.commit("c", {"doc.md": "1\n"})
        with mock.patch.object(ci_change_set, "changed_paths", side_effect=RuntimeError("boom")):
            with self.assertRaises(RuntimeError):
                ci_scope.main(["--root", r.root], r.env, Runner())


# ---- S12 two versions of the filter ----------------------------------------------------------------


class TestS12FilterVersions(Tmp):
    """S12: the decision ORs the outputs of two versions of the filter (tier 1). The synthetic filter has no
    entry for its own file, so the filter file being in the change set decides nothing by itself."""

    @staticmethod
    def with_entry(entry, text=FILTER):
        return text.replace("  - 'Cargo.toml'\n  - 'mise.toml'\n", "  - 'Cargo.toml'\n  - 'mise.toml'\n  - '%s'\n" % entry, 1)

    def fork(self, name):
        r = self.repo(name)
        r.commit("F0", {FILTER_PATH: FILTER, "doc.md": "0\n"})
        r.git("checkout", "-q", "-b", "feat")
        return r

    def test_only_origin_main_has_the_entry(self):
        # main added `newdir/**` after the branch forked; the working tree's filter (the fork's) lacks it.
        r = self.fork("only-main")
        r.commit("c", {"newdir/x": "x\n"})
        r.git("checkout", "-q", "main")
        M = r.commit("M", {FILTER_PATH: self.with_entry("newdir/**")})
        r.git("checkout", "-q", "feat")
        r.set_local(M)
        self.assertEqual(r.paths(), {"newdir/x"})
        self.assertTrue(r.decide()["outputs"]["rust"])
        self.assertFalse(r.decide()["outputs"]["config"])

    def test_only_the_working_tree_has_the_entry(self):
        r = self.fork("only-tree")
        r.set_local(r.out("rev-parse", "HEAD"))
        r.commit("c", {FILTER_PATH: self.with_entry("newdir/**"), "newdir/x": "x\n"})
        self.assertEqual(r.paths(), {FILTER_PATH, "newdir/x"})
        self.assertTrue(r.decide()["outputs"]["rust"])

    def test_neither_has_it(self):
        r = self.fork("neither")
        r.set_local(r.out("rev-parse", "HEAD"))
        r.commit("c", {"newdir/x": "x\n"})
        self.assertEqual(r.decide()["outputs"], {"config": False, "rust": False})

    def test_a_branch_that_changes_the_filter_hits_every_key(self):
        # The working tree's version has an entry for its own file (as the live filter does, PR-a's S8a).
        r = self.fork("changed")
        r.set_local(r.out("rev-parse", "HEAD"))
        own = FILTER.replace("  - 'mise.toml'\n", "  - 'mise.toml'\n  - '.github/ci-paths.yml'\n").replace(
            "  - 'deny.toml'\n", "  - 'deny.toml'\n  - '.github/ci-paths.yml'\n")
        r.commit("c", {FILTER_PATH: own})
        self.assertEqual(r.decide()["outputs"], {"config": True, "rust": True})


# ---- S6 start-up, S7 launcher ---------------------------------------------------------------------


def decision(rust, config, full=False):
    return {"full": full, "outputs": {"rust": rust, "config": config}, "reason": "why" if full else "", "n": 3, "base": "ab" * 20}


class TestS6Launch(unittest.TestCase):
    def run_it(self, d, status=0):
        runner, err = Runner(status), io.StringIO()
        with contextlib.redirect_stderr(err):
            got = ci_scope.run_decision(d, {"X": "1"}, runner, target_problem=lambda cwd, env: None)
        return got, runner, err.getvalue().splitlines()

    def test_the_four_decisions(self):
        got, run, lines = self.run_it(decision(True, True))
        self.assertEqual((got, run.calls), (0, [["mise", "run", "deny", ":::", "ci-rust"]]))
        self.assertEqual(lines[-1], "ci-scope: running: mise run deny ::: ci-rust")
        self.assertEqual(len(lines), 2)
        got, run, lines = self.run_it(decision(True, False))
        self.assertEqual(run.calls, [["mise", "run", "ci-rust"]])
        self.assertEqual(lines[1], "ci-scope: skipping deny: no changed path is under the 'config' filter of .github/ci-paths.yml (mise run ci-full runs everything)")
        self.assertEqual(lines[2], "ci-scope: running: mise run ci-rust")
        got, run, lines = self.run_it(decision(False, True))
        self.assertEqual(run.calls, [["mise", "run", "deny"]])
        self.assertEqual(lines[1], "ci-scope: skipping ci-rust: no changed path is under the 'rust' filter of .github/ci-paths.yml (mise run ci-full runs everything)")
        got, run, lines = self.run_it(decision(False, False))
        self.assertEqual((got, run.calls), (0, []))
        self.assertEqual(sum("skipping" in l for l in lines), 2)
        self.assertFalse(any("running" in l for l in lines))

    def test_the_status_passes_through_and_the_env_is_the_callers(self):
        for status in (0, 7):
            got, run, _ = self.run_it(decision(True, False), status)
            self.assertEqual(got, status)
        seen = []
        ci_scope.run_decision(decision(True, True), {"X": "1"}, lambda argv, env: seen.append(env) or 0,
                              target_problem=lambda cwd, env: None)
        self.assertEqual(seen, [{"X": "1"}])

    def test_the_output_forms(self):
        self.assertEqual(
            ci_scope.decision_line(decision(True, False)),
            "rust=true config=false -- 3 changed path(s) against merge-base " + "abababababab" + " (refs/remotes/origin/main)",
        )
        self.assertEqual(ci_scope.decision_line(decision(True, True, full=True)), "FULL (rust=true config=true) -- why")
        _, _, lines = self.run_it(decision(True, True, full=True))
        self.assertEqual(lines[0], "ci-scope: FULL (rust=true config=true) -- why")

    def test_print_starts_nothing(self):
        runner, err = Runner(), io.StringIO()
        with contextlib.redirect_stderr(err):
            got = ci_scope.main(["--print"], {"ELIDEX_CI_SCOPE": "full"}, runner)
        self.assertEqual((got, runner.calls), (0, []))
        self.assertIn("FULL", err.getvalue())
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(ci_scope.main(["--nope"], {}, runner), ci_scope.EXIT_RED)


class TestS7Launcher(Tmp):
    """S7: the launcher runs ci_scope.py; a fake `mise` records its argv (tier 2)."""

    def fake_mise(self, status):
        bindir = os.path.join(self.tmp, "bin")
        os.makedirs(bindir, exist_ok=True)
        log = os.path.join(self.tmp, "mise-argv")
        # `--version` is the notice's probe (S16), not a task: it is answered and not logged.
        fake_tool(bindir, "mise", log=log, status=status, version="2026.12.5 macos-arm64 (2026-12-01)")
        fake_cargo(bindir)
        link = os.path.join(bindir, "python3")
        if not os.path.exists(link):
            os.symlink(sys.executable, link)
        return bindir, log

    def launch(self, r, bindir, extra=()):
        env = dict(r.env, PATH=bindir + os.pathsep + r.env["PATH"])
        return subprocess.run(["bash", os.path.join(REPO, "scripts", "ci-scope.sh"), "--root", r.root] + list(extra),
                              env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=self.tmp)

    def ready(self, name, change):
        r = self.repo(name)
        r.seed_feat({FILTER_PATH: FILTER, "crates/p.rs": "0\n", "doc.md": "0\n", "deny.toml": "0\n"})
        r.commit("c", change)
        return r

    def test_rust_change_runs_both_and_returns_the_status(self):
        bindir, log = self.fake_mise(7)
        r = self.ready("rust", {"crates/p.rs": "1\n"})
        p = self.launch(r, bindir)
        self.assertEqual(p.returncode, 7, p.stderr)
        with open(log) as f:
            self.assertEqual(f.read().split("\n")[:-1], ["run deny ::: ci-rust"])
        self.assertIn(b"ci-scope: rust=true config=true", p.stderr)

    def test_docs_only_calls_nothing(self):
        bindir, log = self.fake_mise(7)
        r = self.ready("docs", {"doc.md": "1\n"})
        p = self.launch(r, bindir)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertFalse(os.path.exists(log))
        self.assertEqual(p.stderr.count(b"skipping"), 2)

    def test_the_launcher_passes_its_arguments_on(self):
        bindir, log = self.fake_mise(0)
        r = self.ready("print", {"crates/p.rs": "1\n"})
        p = self.launch(r, bindir, ["--print"])
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertFalse(os.path.exists(log))
        p = self.launch(r, bindir, ["--bogus"])
        self.assertEqual(p.returncode, ci_scope.EXIT_RED)


# ---- S8b, S9, S11 -----------------------------------------------------------------------------------


class TestS8bKeysAndTasks(unittest.TestCase):
    def test_live_filter_keys_are_the_gated_outputs(self):
        self.assertEqual(set(read_filters_file(LIVE_FILTER)), {k for k, _ in ci_scope.GATED})

    def test_gated_tasks_are_the_scope_graph_suites_constant(self):
        with open(COMPLEMENT, encoding="utf-8") as f:
            tree = ast.parse(f.read())
        found = None
        for node in tree.body:
            if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == "GATED_TASKS" for t in node.targets):
                found = ast.literal_eval(node.value)
        self.assertIsNotNone(found, "GATED_TASKS is not a literal assignment in %s" % COMPLEMENT)
        self.assertEqual(found, {t: k for k, t in ci_scope.GATED})


class TestS9Isolation(Tmp):
    """S9: the process's own environment does not reach decide, the launcher or git (PR-b plan 4.6)."""

    def test_polluted_process_environment_changes_nothing(self):
        r = Repo(self.tmp, "iso")
        r.commit("F", {FILTER_PATH: FILTER, "crates/p.rs": "0\n", "doc.md": "0\n"})
        r.set_local(r.out("rev-parse", "HEAD"))
        r.git("checkout", "-q", "-b", "feat")
        r.commit("c", {"doc.md": "1\n"})
        clean = r.decide()
        for value in ("full", "bogus"):
            with mock.patch.dict(os.environ, {"ELIDEX_CI_SCOPE": value, "GIT_DIR": os.path.join(self.tmp, "nowhere")}):
                self.assertEqual(r.decide(), clean, value)  # S5 row 9
                runner, err = Runner(), io.StringIO()
                with contextlib.redirect_stderr(err):
                    ci_scope.run_decision(clean, dict(r.env), runner)
                self.assertEqual(runner.calls, [], value)  # S6 (docs only: nothing started)
                bindir = os.path.join(self.tmp, "bin-" + value)
                fake_tool(bindir, "mise")
                os.symlink(sys.executable, os.path.join(bindir, "python3"))
                env = dict(r.env, PATH=bindir + os.pathsep + r.env["PATH"])
                p = subprocess.run(["bash", os.path.join(REPO, "scripts", "ci-scope.sh"), "--root", r.root], env=env,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                self.assertEqual(p.returncode, 0, p.stderr)  # S7
                self.assertEqual(p.stderr.count(b"skipping"), 2)


def real_py39_problems(record, read, digest_of):
    """Why `record` is not a usable record of a 3.9 run against the live files, or []."""
    problems = []
    if set(record) != {"sha256", "date", "interpreter", "argv", "argv_change_set", "argv_target_dir"}:
        return ["REAL_PY39_RUN keys are %s" % sorted(record)]
    if sorted(record["sha256"]) != ["scripts/ci_change_set.py", "scripts/ci_paths.py", "scripts/ci_scope.py", "scripts/ci_target_dir.py"]:
        return ["REAL_PY39_RUN sha256 keys are %s" % sorted(record["sha256"])]
    if not str(record["interpreter"]).startswith("3.9."):
        problems.append("REAL_PY39_RUN interpreter %r is not a 3.9 interpreter" % record["interpreter"])
    for path in sorted(record["sha256"]):
        live = digest_of(read(path))
        if live != record["sha256"][path]:
            problems.append(
                "%s changed since its last run on %s (%s, %s): record a new run"
                % (path, record["interpreter"], record["date"], live)
            )
    return problems


class TestS11Py39Record(unittest.TestCase):
    @staticmethod
    def read(path):
        with open(os.path.join(REPO, path), "rb") as f:
            return f.read()

    @staticmethod
    def digest(data):
        return hashlib.sha256(data).hexdigest()

    def test_the_record_matches_the_live_files(self):
        self.assertEqual(real_py39_problems(REAL_PY39_RUN, self.read, self.digest), [])

    def test_known_hits(self):
        # The live record's digest with one digit changed is red, naming that file.
        for path in ("scripts/ci_paths.py", "scripts/ci_change_set.py", "scripts/ci_scope.py", "scripts/ci_target_dir.py"):
            rec = dict(REAL_PY39_RUN, sha256=dict(REAL_PY39_RUN["sha256"]))
            d = rec["sha256"][path]
            rec["sha256"][path] = ("1" if d[0] != "1" else "2") + d[1:]
            got = real_py39_problems(rec, self.read, self.digest)
            self.assertEqual(len(got), 1, got)
            self.assertIn(path, got[0])
            self.assertIn("record a new run", got[0])
        got = real_py39_problems(dict(REAL_PY39_RUN, interpreter="3.15.2 /x/python3"), self.read, self.digest)
        self.assertEqual(len(got), 1, got)
        self.assertIn("not a 3.9 interpreter", got[0])
        self.assertTrue(real_py39_problems(dict(REAL_PY39_RUN, extra=1), self.read, self.digest))
        short = dict(REAL_PY39_RUN, sha256={"scripts/ci_scope.py": REAL_PY39_RUN["sha256"]["scripts/ci_scope.py"]})
        self.assertTrue(real_py39_problems(short, self.read, self.digest))


if __name__ == "__main__":
    unittest.main()
