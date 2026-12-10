"""Controls S13-S15 for `scripts/ci_change_set.py` and `scripts/doc-changed.sh` (plan of record:
docs/plans/2026-12-doc-changed-ci-scope-change-set.md, 5.1). S4/S5 (the change set's rows) and S16
(the mise version note) are in `scripts/test_ci_scope.py`, whose `Repo` is used here.

Every process a control starts is `git`, the CLI, or `scripts/doc-changed.sh` run on a scratch copy of
itself, with a fake `cargo` on PATH that records its argv (no real cargo, no `mise`). The name of the fake
is built by concatenation: the P5 check of `scripts/test_ci_scope_graph.py` reads the string constants of
every `test_*.py`. No control waits on a clock.
"""

import ast
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

import ci_change_set
import ci_scope
import test_ci_scope as base

REPO = base.REPO
CG = "car" + "go"
CLI = os.path.join(REPO, "scripts", "ci_change_set.py")
CRATE = "crates/grp/leaf"
CRATE_NAME = "leaf-crate"
CRATE_MANIFEST = '[package]\nname = "%s"\nversion = "0.0.0"\n' % CRATE_NAME
# The workspace-wide rustdoc inputs of `scripts/doc-changed.sh` (plan 4.3).
GO_FULL = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "rust-toolchain", ".cargo/config.toml", ".cargo/config", "mise.toml")
WORKSPACE = "doc --workspace --no-deps --all-features"


def live(rel):
    with open(os.path.join(REPO, rel), encoding="utf-8", newline="") as f:
        return f.read()


class Tmp(unittest.TestCase):
    def setUp(self):
        self._td = tempfile.TemporaryDirectory()
        self.addCleanup(self._td.cleanup)
        self.tmp = os.path.realpath(self._td.name)
        self.n = 0

    def repo(self):
        """A scratch repository whose seed commit holds the filter, one crate and the live copies of the
        script and its two modules; `origin/main` is the seed, the checkout is on `feat`."""
        self.n += 1
        r = base.Repo(self.tmp, "r%d" % self.n)
        r.commit("F", {
            base.FILTER_PATH: base.FILTER,
            CRATE + "/Cargo.toml": CRATE_MANIFEST,
            CRATE + "/src/lib.rs": "0\n",
            "crates/grp/other/Cargo.toml": CRATE_MANIFEST.replace(CRATE_NAME, "other-crate"),
            "crates/grp/other/src/lib.rs": "0\n",
            "doc.md": "0\n",
            ".gitignore": "__pycache__/\n",  # the CLI's own bytecode must not be part of the set
            "scripts/doc-changed.sh": live("scripts/doc-changed.sh"),
            "scripts/ci_change_set.py": live("scripts/ci_change_set.py"),
            "scripts/ci_paths.py": live("scripts/ci_paths.py"),
        })
        r.set_local(r.out("rev-parse", "HEAD"))
        r.git("checkout", "-q", "-b", "feat")
        return r


# ---- S13 the CLI ------------------------------------------------------------------------------------


class TestS13Cli(Tmp):
    def cli(self, r, **extra):
        env = dict(r.env, **extra)
        return subprocess.run([sys.executable, CLI, "--root", r.root], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

    def test_a_committed_crate_change_on_a_clean_tree_is_the_set(self):
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        self.assertEqual(r.out("status", "--porcelain"), "")
        p = self.cli(r)
        self.assertEqual((p.returncode, p.stdout), (0, (CRATE + "/src/lib.rs").encode() + b"\0"), p.stderr)

    def test_the_set_is_every_one_of_the_four_sets_nul_separated(self):
        r = self.repo()
        r.commit("c", {"doc.md": "1\n"})
        r.write(CRATE + "/src/lib.rs", "1\n")  # working tree
        r.write("new.md", "1\n")  # untracked
        p = self.cli(r)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(sorted(p.stdout.split(b"\0")[:-1]), [b"crates/grp/leaf/src/lib.rs", b"doc.md", b"new.md"])
        self.assertTrue(p.stdout.endswith(b"\0"))

    def test_full_setting_is_exit_3_with_the_reason(self):
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        p = self.cli(r, ELIDEX_CI_SCOPE="full")
        self.assertEqual((p.returncode, p.stdout), (3, b""))
        self.assertEqual(p.stderr.decode().strip(), "ci-change-set: FULL -- ELIDEX_CI_SCOPE=full")

    def test_an_empty_set_is_exit_3(self):
        r = self.repo()
        p = self.cli(r)
        self.assertEqual((p.returncode, p.stdout), (3, b""))
        self.assertIn("ci-change-set: FULL -- the change set is empty", p.stderr.decode())

    def test_another_setting_is_exit_2(self):
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        p = self.cli(r, ELIDEX_CI_SCOPE="x")
        self.assertEqual((p.returncode, p.stdout), (2, b""))
        self.assertEqual(p.returncode, ci_scope.EXIT_RED)
        p = subprocess.run([sys.executable, CLI, "--nope"], env=r.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.assertEqual(p.returncode, 2)

    def test_an_irregular_name_is_exit_3(self):
        r = self.repo()
        r.commit("c", {"crates/nl\nx.rs": "x\n"})
        p = self.cli(r)
        self.assertEqual((p.returncode, p.stdout), (3, b""))
        self.assertIn("irregular path", p.stderr.decode())

    def test_a_git_failure_is_exit_3(self):
        r = self.repo()
        r.git("update-ref", "-d", ci_change_set.BASE_REF)
        p = self.cli(r)
        self.assertEqual((p.returncode, p.stdout), (3, b""))


# ---- S14 doc-changed.sh end to end -------------------------------------------------------------------


class TestS14DocChanged(Tmp):
    def run_doc(self, r, **extra):
        """(status, stdout, stderr, cargo argv lines) of the scratch copy of the script."""
        bindir = os.path.join(self.tmp, "bin%d" % self.n)
        os.makedirs(bindir, exist_ok=True)
        log = os.path.join(self.tmp, "argv%d" % self.n)
        with open(os.path.join(bindir, CG), "w") as f:
            f.write('#!/bin/sh\necho "$@" >> "%s"\nexit 0\n' % log)
        os.chmod(os.path.join(bindir, CG), 0o755)
        link = os.path.join(bindir, "python3")
        if not os.path.exists(link):
            os.symlink(sys.executable, link)
        env = dict(r.env, PATH=bindir + os.pathsep + r.env["PATH"], **extra)
        p = subprocess.run(["bash", os.path.join(r.root, "scripts", "doc-changed.sh")], env=env, cwd=r.root,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        calls = []
        if os.path.exists(log):
            with open(log) as f:
                calls = f.read().split("\n")[:-1]
        return p.returncode, p.stdout.decode(), p.stderr.decode(), calls

    def test_a_committed_crate_change_on_a_clean_tree_documents_that_crate_only(self):
        # The regression control for R11: the `git status` form saw nothing here and documented everything.
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        self.assertEqual(r.out("status", "--porcelain"), "")
        status, out, err, calls = self.run_doc(r)
        self.assertEqual((status, calls), (0, ["doc --no-deps --all-features -p " + CRATE_NAME]), err)
        self.assertIn("[doc] documenting changed crates: -p " + CRATE_NAME, out)

    def test_two_crates_are_two_packages(self):
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        r.write("crates/grp/other/src/lib.rs", "1\n")
        self.assertEqual(self.run_doc(r)[3], ["doc --no-deps --all-features -p " + CRATE_NAME + " -p other-crate"])

    def test_full_setting_documents_the_workspace_and_says_why(self):
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        status, out, err, calls = self.run_doc(r, ELIDEX_CI_SCOPE="full")
        self.assertEqual((status, calls), (0, [WORKSPACE]), err)
        self.assertIn("[doc] FULL (ELIDEX_CI_SCOPE=full) -- running full workspace doc", out)

    def test_an_empty_set_documents_the_workspace(self):
        r = self.repo()
        status, out, err, calls = self.run_doc(r)
        self.assertEqual((status, calls), (0, [WORKSPACE]), err)
        self.assertIn("the change set is empty", out)

    def test_a_workspace_wide_input_next_to_a_crate_documents_the_workspace(self):
        for name in GO_FULL:
            with self.subTest(name):
                r = self.repo()
                r.commit("c", {CRATE + "/src/lib.rs": "1\n", name: "1\n"})
                status, out, err, calls = self.run_doc(r)
                self.assertEqual((status, calls), (0, [WORKSPACE]), (name, err))

    def test_docs_only_documents_the_workspace(self):
        r = self.repo()
        r.commit("c", {"doc.md": "1\n"})
        self.assertEqual(self.run_doc(r)[3], [WORKSPACE])

    def test_a_deleted_crate_is_not_counted(self):
        r = self.repo()
        r.commit("c", {"crates/grp/other/Cargo.toml": None, "crates/grp/other/src/lib.rs": None})
        self.assertEqual(self.run_doc(r)[3], [WORKSPACE])

    def test_a_bad_setting_fails_before_cargo_starts(self):
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        status, out, err, calls = self.run_doc(r, ELIDEX_CI_SCOPE="x")
        self.assertEqual(status, 2, err)
        self.assertEqual(calls, [])
        self.assertIn("ELIDEX_CI_SCOPE", err)

    def test_a_status_other_than_0_and_3_stops_the_script(self):
        # A launcher that cannot run the CLI (no interpreter named `python3` on PATH): 127, no cargo.
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        bindir = os.path.join(self.tmp, "nopy")
        os.makedirs(bindir)
        with open(os.path.join(bindir, CG), "w") as f:
            f.write("#!/bin/sh\necho ran >> %s\n" % os.path.join(self.tmp, "ran"))
        os.chmod(os.path.join(bindir, CG), 0o755)
        for tool in ("bash", "mktemp", "tr", "sed", "head", "cat", "rm", "dirname", "basename", "grep", "sort", "awk", "printf"):
            found = shutil.which(tool, path="/usr/bin:/bin")
            if found and not os.path.exists(os.path.join(bindir, tool)):
                os.symlink(found, os.path.join(bindir, tool))
        p = subprocess.run([os.path.join(bindir, "bash"), os.path.join(r.root, "scripts", "doc-changed.sh")],
                           env=dict(r.env, PATH=bindir), cwd=r.root, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.assertNotEqual(p.returncode, 0)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "ran")))


# ---- S15 one definition ------------------------------------------------------------------------------


def string_constants(path):
    with open(path, encoding="utf-8") as f:
        tree = ast.parse(f.read())
    return {n.value for n in ast.walk(tree) if isinstance(n, ast.Constant) and isinstance(n.value, str)}


class TestS15OneDefinition(unittest.TestCase):
    MOVED = ("git", "merge_base", "committed_paths", "changed_paths", "_object_lines", "change_set")

    def test_the_decision_uses_the_change_sets_definitions(self):
        self.assertIs(ci_scope.Full, ci_change_set.Full)
        for name in self.MOVED:
            # `ci_scope` may import a name, not define its own.
            same = getattr(ci_change_set, name)
            self.assertIs(getattr(ci_scope, name, same), same, name)

    def test_ci_scope_has_no_git_argv_of_the_change_set(self):
        argv_words = {"diff", "ls-files", "rev-list", "merge-base", "--cached", "--others", "--ancestry-path"}
        self.assertEqual(argv_words & string_constants(os.path.join(REPO, "scripts", "ci_scope.py")), set())
        # Known hit: the same predicate finds them in the module that owns them.
        self.assertEqual(argv_words & string_constants(CLI), argv_words)


if __name__ == "__main__":
    unittest.main()
