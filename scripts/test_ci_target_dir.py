"""Tests of `scripts/ci_target_dir.py` and of its place in `scripts/ci_scope.py`. A fake `cargo`
(`fake_cargo` in `scripts/test_ci_scope.py`) answers `metadata` as cargo does for the two ways to move the
target directory, so no Rust toolchain is needed. That cargo itself resolves both ways was checked by hand
with a real cargo; the PR records it."""

import contextlib
import io
import json
import os
import subprocess
import sys
import unittest
from unittest import mock

import ci_scope
import ci_target_dir
from test_ci_scope import CG, FILTER, FILTER_PATH, REPO, Tmp, decision, fake_cargo, fake_tool

TG = "tar" + "get"  # by concatenation, like `CG` (the reason is there)


class TestProblem(Tmp):
    def setUp(self):
        super().setUp()
        self.root, self.bin, self.shared = (os.path.join(self.tmp, n) for n in ("wt", "bin", "shared"))
        for d in (self.root, self.shared):
            os.makedirs(d)
        fake_cargo(self.bin)

    def config(self, text):
        os.makedirs(os.path.join(self.root, ".cargo"))
        with open(os.path.join(self.root, ".cargo", "config.toml"), "w") as f:
            f.write("[build]\n" + text)

    def ask(self, **env):
        return ci_target_dir.problem(self.root, dict({"PATH": self.bin}, **env))

    def test_the_default_directory_is_accepted(self):
        self.assertIsNone(self.ask())

    def test_another_directory_inside_the_worktree_is_accepted(self):
        self.assertIsNone(self.ask(CARGO_TARGET_DIR=os.path.join(self.root, TG, "ci")))

    def test_the_environment_variable_is_refused(self):
        self.assertIn("target_directory is " + self.shared, self.ask(CARGO_TARGET_DIR=self.shared) or "")

    def test_the_config_file_is_refused(self):
        self.config('target-dir = "%s"\n' % self.shared)
        self.assertIn("target_directory is " + self.shared, self.ask() or "")

    def test_a_build_directory_alone_is_refused(self):
        self.config('build-dir = "%s"\n' % self.shared)
        self.assertIn("cargo's build_directory is " + self.shared, self.ask() or "")

    def test_a_sibling_whose_name_starts_with_the_worktree_is_refused(self):
        self.assertIn(self.root + "-2", self.ask(CARGO_TARGET_DIR=self.root + "-2") or "")

    def test_a_target_symlink_that_leaves_the_worktree_is_refused(self):
        os.symlink(self.shared, os.path.join(self.root, TG))
        self.assertIn("target_directory is ", self.ask() or "")

    def test_a_cargo_without_a_build_directory_is_accepted(self):
        fake_cargo(self.bin, "echo '%s'" % json.dumps({"workspace_root": self.root, "target_directory": os.path.join(self.root, TG)}))
        self.assertIsNone(self.ask())

    def test_no_usable_answer_is_refused(self):
        for text, named in (("echo no such manifest >&2; exit 101", "exited 101: no such manifest"), ("echo '{}'", "no usable answer"), ("echo x", "no usable answer")):
            fake_cargo(self.bin, text)
            self.assertIn(named, self.ask() or "")
        os.unlink(os.path.join(self.bin, CG))
        self.assertIn("cannot be started", self.ask() or "")


class TestInScope(Tmp):
    """Where `ci_scope` asks: only with a task to start, about the child's own directory and environment."""

    def test_the_question_is_about_the_childs_directory_and_environment(self):
        asked, started, env, err = [], [], {"X": "1"}, io.StringIO()
        for answer, status in (("why", ci_scope.EXIT_RED), (None, 0)):
            with contextlib.redirect_stderr(err):
                got = ci_scope.run_decision(decision(True, True), env, lambda argv, e: started.append(argv) or 0,
                                            target_problem=lambda cwd, e: asked.append((cwd, e)) or answer)
            self.assertEqual((got, len(started)), (status, 0 if answer else 1))
        self.assertEqual(asked, [(os.getcwd(), env)] * 2)
        self.assertIn("ci-scope: REFUSED: why\n", err.getvalue())

    def test_nothing_is_asked_without_a_task(self):
        asked = mock.Mock(return_value="why")
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(ci_scope.run_decision(decision(False, False), {}, target_problem=asked), 0)
        asked.assert_not_called()

    def launch(self, change, *extra, cargo=None, **env):
        """`ci-scope.sh --root . <extra>` in a scratch worktree with `change` committed: (status, stderr, what mise ran)."""
        r = self.repo()
        r.seed_feat({FILTER_PATH: FILTER, "crates/p.rs": "0\n", "README.md": "0\n"})
        r.commit("c", change)
        bindir, log = os.path.join(self.tmp, "bin"), os.path.join(self.tmp, "mise-argv")
        fake_tool(bindir, "mise", log=log, version="2026.12.5 macos-arm64 (2026-12-01)")
        fake_cargo(bindir, cargo)
        os.symlink(sys.executable, os.path.join(bindir, "python3"))
        p = subprocess.run(["bash", os.path.join(REPO, "scripts", "ci-scope.sh"), "--root", "."] + list(extra), cwd=r.root,
                           env=dict(r.env, PATH=bindir + os.pathsep + r.env["PATH"], **env), capture_output=True, text=True)
        ran = ""
        if os.path.exists(log):
            with open(log) as f:
                ran = f.read()
        return p.returncode, p.stderr, ran

    def test_root_dot_with_a_shared_directory_starts_nothing(self):
        status, err, ran = self.launch({"crates/p.rs": "1\n"}, CARGO_TARGET_DIR=os.path.join(self.tmp, "shared"))
        self.assertEqual((status, ran), (ci_scope.EXIT_RED, ""), err)
        self.assertIn("ci-scope: REFUSED: cargo's target_directory is ", err)

    def test_root_dot_with_its_own_directory_starts_the_tasks(self):
        status, err, ran = self.launch({"crates/p.rs": "1\n"})
        self.assertEqual((status, ran), (0, "run deny ::: ci-rust\n"), err)

    def test_a_readme_change_needs_no_toolchain(self):
        status, err, ran = self.launch({"README.md": "1\n"}, cargo="exit 1")
        self.assertEqual((status, ran), (0, ""), err)
        self.assertNotIn("REFUSED", err)

    def test_print_needs_no_toolchain(self):
        status, err, ran = self.launch({"crates/p.rs": "1\n"}, "--print", cargo="exit 1")
        self.assertEqual((status, ran), (0, ""), err)
        self.assertNotIn("REFUSED", err)

    def test_a_rust_change_without_a_toolchain_is_refused(self):
        status, err, ran = self.launch({"crates/p.rs": "1\n"}, cargo="exit 1")
        self.assertEqual((status, ran), (ci_scope.EXIT_RED, ""), err)
        self.assertIn("exited 1", err)


if __name__ == "__main__":
    unittest.main()
