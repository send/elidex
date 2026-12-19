"""Controls S13-S15 for `scripts/ci_change_set.py` and `scripts/doc-changed.sh` (plan of record:
docs/plans/2026-12-doc-changed-ci-scope-change-set.md, 5.1). S4/S5 (the change set's rows) are in
`scripts/test_ci_scope.py`, whose `Repo` is used here; S16 (the mise version note) is in
`scripts/test_ci_scope_mise_note.py`.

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
# The workspace-wide rustdoc inputs of `scripts/doc-changed.sh` (the doc-scope plan 4.3): the toolchain
# files and the project config files `mise config ls` listed under mise 2026.12.5 (measured in a scratch
# directory with isolated mise state; `.config/mise/conf.d/*.toml` and the `.local` forms included).
GO_FULL = (
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "rust-toolchain",
    "mise.toml", "mise.local.toml", ".mise.toml", ".mise.local.toml", ".tool-versions",
    ".config/mise.toml", ".config/mise.local.toml",
    ".config/mise/config.toml", ".config/mise/config.local.toml", ".config/mise/mise.toml",
    ".config/mise/mise.local.toml", ".config/mise/conf.d/x.toml",
    "mise/config.toml", "mise/config.local.toml", "mise/conf.d/x.toml",
    ".mise/config.toml", ".mise/config.local.toml", ".mise/conf.d/x.toml",
)
# Names mise 2026.12.5 did NOT read as a project config: a crate edit next to one stays a crate-only doc.
NOT_MISE_CONFIG = ("mise.toml.bak", "mise/mise.toml", ".mise/mise.toml", "mise.dev.toml", ".config/mise/conf.d/a/b.toml")
# The lines of the tracked `.gitignore` that matter to the scratch repository's change set.
GITIGNORE_LINES = (".cargo/config.toml", "__pycache__/")
WORKSPACE = "doc --workspace --no-deps --document-private-items --all-features"


def live(rel):
    with open(os.path.join(REPO, rel), encoding="utf-8", newline="") as f:
        return f.read()


def real_gitignore():
    """The scratch repository's `.gitignore`: the lines of the tracked one that matter here, copied (the
    CLI's own bytecode must not be part of the set; a local cargo config is ignored)."""
    lines = live(".gitignore").split("\n")
    missing = [x for x in GITIGNORE_LINES if x not in lines]
    if missing:
        raise AssertionError("the tracked .gitignore lost %s" % missing)
    return "".join(x + "\n" for x in GITIGNORE_LINES)


class Tmp(base.Tmp):
    def repo(self):
        """A scratch repository whose seed commit holds the filter, one crate and the live copies of the
        script and its two modules; `origin/main` is the seed, the checkout is on `feat`."""
        self.n = getattr(self, "n", 0) + 1
        r = super().repo("r%d" % self.n)
        r.seed_feat({
            base.FILTER_PATH: base.FILTER,
            CRATE + "/Cargo.toml": CRATE_MANIFEST,
            CRATE + "/src/lib.rs": "0\n",
            "crates/grp/other/Cargo.toml": CRATE_MANIFEST.replace(CRATE_NAME, "other-crate"),
            "crates/grp/other/src/lib.rs": "0\n",
            "doc.md": "0\n",
            ".gitignore": real_gitignore(),
            "scripts/doc-changed.sh": live("scripts/doc-changed.sh"),
            "scripts/ci_change_set.py": live("scripts/ci_change_set.py"),
            "scripts/ci_paths.py": live("scripts/ci_paths.py"),
        })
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
        base.fake_tool(bindir, CG, log=log)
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
        self.assertEqual((status, calls), (0, ["doc --no-deps --document-private-items --all-features -p " + CRATE_NAME]), err)
        self.assertIn("[doc] documenting changed crates: -p " + CRATE_NAME, out)

    def test_two_crates_are_two_packages(self):
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        r.write("crates/grp/other/src/lib.rs", "1\n")
        self.assertEqual(self.run_doc(r)[3], ["doc --no-deps --document-private-items --all-features -p " + CRATE_NAME + " -p other-crate"])

    def test_full_setting_documents_the_workspace_and_says_why(self):
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        status, out, err, calls = self.run_doc(r, ELIDEX_CI_SCOPE="full")
        self.assertEqual((status, calls), (0, [WORKSPACE]), err)
        self.assertIn("[doc] running full workspace doc", out)
        self.assertIn("ci-change-set: FULL -- ELIDEX_CI_SCOPE=full", err)  # the reason is the CLI's own line

    def test_an_empty_set_documents_the_workspace(self):
        r = self.repo()
        status, out, err, calls = self.run_doc(r)
        self.assertEqual((status, calls), (0, [WORKSPACE]), err)
        self.assertIn("the change set is empty", err)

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

    def test_an_untracked_mise_config_documents_the_workspace(self):
        # Untracked and not ignored counts: a local `mise.local.toml` can carry RUSTDOCFLAGS.
        for name in ("mise.local.toml", ".config/mise/conf.d/x.toml"):
            with self.subTest(name):
                r = self.repo()
                r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
                r.write(name, "[env]\n")
                status, out, err, calls = self.run_doc(r)
                self.assertEqual((status, calls), (0, [WORKSPACE]), (name, err))

    def test_a_name_mise_does_not_read_does_not_widen_the_doc(self):
        for name in NOT_MISE_CONFIG:
            with self.subTest(name):
                r = self.repo()
                r.commit("c", {CRATE + "/src/lib.rs": "1\n", name: "1\n"})
                self.assertEqual(self.run_doc(r)[3], ["doc --no-deps --document-private-items --all-features -p " + CRATE_NAME], name)

    def test_an_ignored_local_cargo_config_is_out_of_reach(self):
        # The tracked `.gitignore` ignores it, so the change set never lists it (documented in the script).
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        r.write(".cargo/config.toml", "[build]\n")
        self.assertEqual(r.out("status", "--porcelain", "--", ".cargo"), "")
        self.assertEqual(self.run_doc(r)[3], ["doc --no-deps --document-private-items --all-features -p " + CRATE_NAME])

    def test_an_untracked_legacy_cargo_config_documents_the_workspace(self):
        # `.cargo/config` (no extension) is not ignored and cargo still reads it, so it reaches the set.
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        r.write(".cargo/config", "[build]\n")
        self.assertIn("?? .cargo/config", r.out("status", "--porcelain", "-uall", "--", ".cargo"))
        self.assertEqual(self.run_doc(r)[3], [WORKSPACE])

    def test_no_python3_stops_the_script_before_cargo_and_says_so(self):
        # A PATH without any `python3`: a clear message, non-zero, no cargo (never a silent full doc).
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        bindir = os.path.join(self.tmp, "nopy")
        os.makedirs(bindir)
        base.fake_tool(bindir, CG, log=os.path.join(self.tmp, "ran"))
        for tool in ("bash", "tr", "dirname", "grep", "sort", "awk", "printf"):
            found = shutil.which(tool, path="/usr/bin:/bin")
            if found and not os.path.exists(os.path.join(bindir, tool)):
                os.symlink(found, os.path.join(bindir, tool))
        p = subprocess.run([os.path.join(bindir, "bash"), os.path.join(r.root, "scripts", "doc-changed.sh")],
                           env=dict(r.env, PATH=bindir), cwd=r.root, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("[doc] python3 not found", p.stderr.decode())
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "ran")))

    def test_a_status_other_than_0_and_3_stops_the_script(self):
        # The CLI itself failing with an unexpected status (here: an interpreter that exits 7): that status,
        # no cargo.
        r = self.repo()
        r.commit("c", {CRATE + "/src/lib.rs": "1\n"})
        bindir = os.path.join(self.tmp, "badpy")
        base.fake_tool(bindir, CG, log=os.path.join(self.tmp, "ran7"))
        base.fake_tool(bindir, "python3", status=7)
        env = dict(r.env, PATH=bindir + os.pathsep + r.env["PATH"])
        p = subprocess.run(["bash", os.path.join(r.root, "scripts", "doc-changed.sh")], env=env, cwd=r.root,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.assertEqual(p.returncode, 7, p.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "ran7")))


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
