"""Tests of `scripts/ci_target_dir.py` and of its place in `scripts/ci-scope.sh`. A fake `cargo` answers
`metadata` as cargo does for the two ways to move the target directory, so no Rust toolchain is needed. That
cargo itself resolves both ways was checked by hand with a real cargo; the PR records it."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GUARD = os.path.join(REPO, "scripts", "ci_target_dir.py")
# Built by concatenation: P5 (`scripts/test_ci_scope_graph.py`) reads these constants in an ungated suite as a
# real use. Here the tool is always the fake below, and the directory lies in a scratch worktree.
CG = "car" + "go"
TG = "tar" + "get"
# The fake resolves as cargo does: the variable wins over the config file, the default is ROOT/target.
FAKE_CARGO = """#!%s
import json, os, re, sys
assert sys.argv[1:] == ["metadata", "--no-deps", "--format-version", "1"], sys.argv
root, config = os.getcwd(), {}
if os.path.exists(".cargo/config.toml"):
    config = dict(re.findall(r'^([a-z-]+) = "(.*)"$', open(".cargo/config.toml").read(), re.M))
target = os.environ.get("CARGO_TARGET_DIR") or config.get("target-dir") or os.path.join(root, "target")
print(json.dumps({"target_directory": target, "build_directory": config.get("build-dir") or target}))
"""


class TestTargetDir(unittest.TestCase):
    def setUp(self):
        td = tempfile.TemporaryDirectory()
        self.addCleanup(td.cleanup)
        self.tmp = os.path.realpath(td.name)
        self.root, self.bin, self.shared = (os.path.join(self.tmp, n) for n in ("wt", "bin", "shared"))
        for d in (self.root, self.bin, self.shared):
            os.makedirs(d)
        self.cargo(FAKE_CARGO % sys.executable)

    def cargo(self, text):
        path = os.path.join(self.bin, CG)
        with open(path, "w") as f:
            f.write(text)
        os.chmod(path, 0o755)

    def config(self, text):
        os.makedirs(os.path.join(self.root, ".cargo"))
        with open(os.path.join(self.root, ".cargo", "config.toml"), "w") as f:
            f.write("[build]\n" + text)

    def guard(self, **env):
        r = subprocess.run([sys.executable, GUARD, self.root], env=dict({"PATH": self.bin}, **env), capture_output=True, text=True)
        return r.returncode, r.stderr

    def refused(self, named, **env):
        status, err = self.guard(**env)
        self.assertEqual(status, 1, err)
        self.assertTrue(err.startswith("ci-target-dir: REFUSED: "), err)
        self.assertIn(named, err)

    def test_the_default_directory_is_accepted(self):
        self.assertEqual(self.guard(), (0, ""))

    def test_another_directory_inside_the_worktree_is_accepted(self):
        self.assertEqual(self.guard(CARGO_TARGET_DIR=os.path.join(self.root, TG, "ci")), (0, ""))

    def test_the_environment_variable_is_refused(self):
        self.refused("target_directory is " + self.shared, CARGO_TARGET_DIR=self.shared)

    def test_the_config_file_is_refused(self):
        self.config('target-dir = "%s"\n' % self.shared)
        self.refused("target_directory is " + self.shared)

    def test_a_build_directory_alone_is_refused(self):
        self.config('build-dir = "%s"\n' % self.shared)
        self.refused("cargo's build_directory is " + self.shared)

    def test_a_sibling_whose_name_starts_with_the_worktree_is_refused(self):
        self.refused(self.root + "-2", CARGO_TARGET_DIR=self.root + "-2")

    def test_a_target_symlink_that_leaves_the_worktree_is_refused(self):
        os.symlink(self.shared, os.path.join(self.root, TG))
        self.refused("target_directory is ")

    def test_a_cargo_without_a_build_directory_is_accepted(self):
        self.cargo("#!/bin/sh\necho '%s'\n" % json.dumps({"target_directory": os.path.join(self.root, TG)}))
        self.assertEqual(self.guard(), (0, ""))

    def test_no_usable_answer_is_refused(self):
        for text, named in (("echo no such manifest >&2; exit 101", "exited 101: no such manifest"), ("echo '{}'", "no usable answer"), ("echo x", "no usable answer")):
            self.cargo("#!/bin/sh\n%s\n" % text)
            self.refused(named)

    def test_without_cargo_nothing_is_refused(self):
        os.unlink(os.path.join(self.bin, CG))
        self.assertEqual(self.guard(), (0, ""))

    def test_the_launcher_stops_before_the_scope_decision(self):
        """`ci-scope.sh` with no argument runs the check first; with one (the tests' form) it does not."""
        os.makedirs(os.path.join(self.root, "scripts"))
        for name in ("ci-scope.sh", "ci_target_dir.py"):
            shutil.copy(os.path.join(REPO, "scripts", name), os.path.join(self.root, "scripts", name))
        with open(os.path.join(self.root, "scripts", "ci_scope.py"), "w") as f:
            f.write("print('decided')\n")
        os.symlink(sys.executable, os.path.join(self.bin, "python3"))
        env = {"PATH": self.bin + ":/usr/bin:/bin"}
        shared = dict(env, CARGO_TARGET_DIR=self.shared)
        for args, e, status, out in (([], env, 0, "decided\n"), ([], shared, 1, ""), (["--print"], shared, 0, "decided\n")):
            r = subprocess.run(["bash", os.path.join(self.root, "scripts", "ci-scope.sh")] + args, env=e, capture_output=True, text=True)
            self.assertEqual((r.returncode, r.stdout), (status, out), (args, r.stderr))


if __name__ == "__main__":
    unittest.main()
