"""Tests of `scripts/gate_changes.py`: the kinds of change on texts, the choice of the base on scratch
git repositories, and the check itself on this repository (that test is how the check runs in CI)."""

import json
import os
import re
import tempfile
import unittest

import gate_changes
import gate_files
import test_ci_scope as base

REPO = base.REPO
LEGS = 'legs = { Linux = "ubuntu-latest", macOS = "macos-latest" }'
JOB = f'[[job]]\nname = "check"\n{LEGS}\n'
CORS = "elidex-js vm::host::cors::tests::cors_acac_requires_exact_true"
OTHER = "elidex-js vm::host::cors::tests::another"
ONE = f'{{ job = "check", test = "{CORS}" }}'
TWO = f'{{ job = "check", test = "{OTHER}" }}'


def row(id="I4", state="live", checks=(ONE, TWO), facet=None, gate="G1"):
    facet = f'facet = "{facet}"\n' if facet else ""
    return (f'[[row]]\ngate = "{gate}"\nid = "{id}"\n{facet}state = "{state}"\n'
            f'slot = "#11-acac-exact-true-spec-alignment"\nchecks = [{", ".join(checks)}]\n')


def unguarded(facet):
    return row("elidex-example", "unguarded", (), facet, "G2")


FAILURE = '[[failure]]\ngate = "G3"\nid = "example-problem"\nslot = "#11-aiii-gate-tamper-hardening"\nreason = "r"\n'
DECLARATION = ('[[declaration]]\ngate = "G1"\nid = "I4"\nchange = "row removed"\nreason = "moved"\n'
               'basis = "PM 1662"\n')


def files(table="", failures="", declarations=""):
    return {path: text.encode() for path, text in zip(gate_changes.PATHS, (table, failures, declarations))}


def changes(lines):
    """The `change` of each block the report offers."""
    return [json.loads(text) for text in re.findall(r"^change = (.*)$", "\n".join(lines), re.M)]


def filled(lines):
    """The offered blocks, pasted and filled in."""
    blocks = re.findall(r"^\[\[declaration\]\]\n(?:.+\n)+", "\n".join(lines) + "\n", re.M)
    return "".join(b.replace('reason = ""', 'reason = "r"').replace('basis = ""', 'basis = "PM 1662"') for b in blocks)


# name: (old table, new table, the changes that need a declaration)
TABLE_CHANGES = {
    "a removed row covers its checks": (JOB + row(), JOB, ["row removed"]),
    "a renamed facet": (row(facet="a"), row(facet="b"), ["row removed"]),
    "live -> unguarded covers its checks": (row(), row(state="unguarded", checks=()), ["live -> unguarded"]),
    "pending -> unguarded": (row(state="pending"), row(state="unguarded", checks=()), ["pending -> unguarded"]),
    "live -> pending with a check dropped": (row(), row(state="pending", checks=(ONE,)),
                                             ["live -> pending", f"check removed: check, {OTHER}"]),
    "a check another row still names": (row() + row("I5"), row(checks=(ONE,)) + row("I5"),
                                        [f"check removed: check, {OTHER}"]),
    "a check moved to another job": (row(checks=(ONE,)), row(checks=(ONE.replace('"check"', '"tools"'),)),
                                     [f"check removed: check, {CORS}"]),
    "a renamed unguarded facet": (unguarded("a"), unguarded("b"), ["row removed", "unguarded added"]),
    "a removed job covers its legs": (JOB, "", ["job removed"]),
    "a removed leg": (JOB, JOB.replace(', macOS = "macos-latest"', ""), ["leg removed: macOS"]),
    "another image": (JOB, JOB.replace("macos-latest", "macos-99"), []),
    "additions": ("", JOB + row() + unguarded("a"), []),
    "pending -> live": (row(state="pending"), row(), []),
}


class Kinds(unittest.TestCase):
    def check(self, old, new, expected):
        passed, lines = gate_changes.compare(old, new)
        self.assertEqual((passed, changes(lines)), (not expected, expected), lines)
        if expected:
            declared = dict(new)
            declared[gate_files.DECLARATIONS] += filled(lines).encode()
            passed, lines = gate_changes.compare(old, declared)
            self.assertTrue(passed, lines)

    def test_the_table(self):
        for name, (old, new, expected) in TABLE_CHANGES.items():
            with self.subTest(name):
                self.check(files(old), files(new), expected)

    def test_known_failures(self):
        self.check(files(), files(failures=FAILURE), ["known failure added"])
        self.check(files(failures=FAILURE), files(), [])
        self.check(files(failures=FAILURE), files(failures=FAILURE), [])

    def test_declarations_are_counted_among_the_added_ones(self):
        removal = (row(), "")
        for name, old, new, passed in (
            ("a new one for the weakening", "", DECLARATION, True),
            ("a leftover", "", DECLARATION + DECLARATION, False),
            ("another subject", "", DECLARATION.replace('"I4"', '"I5"'), False),
            ("another change", "", DECLARATION.replace("row removed", "job removed"), False),
            ("an old one alone", DECLARATION, DECLARATION, False),
            ("an old one repeated", DECLARATION, DECLARATION + DECLARATION, True),
            ("an old one taken out, a new one in", DECLARATION.replace("row removed", "job removed"), DECLARATION, True),
        ):
            with self.subTest(name):
                got, lines = gate_changes.compare(files(removal[0], declarations=old), files(removal[1], declarations=new))
                self.assertEqual(got, passed, lines)
        for name, new in (("an edited old one", DECLARATION.replace("moved", "moved away")),
                          ("one with no weakening", DECLARATION + DECLARATION)):
            with self.subTest(name):
                passed, lines = gate_changes.compare(files(declarations=DECLARATION), files(declarations=new))
                self.assertFalse(passed, lines)

    def test_a_file_that_cannot_be_read_is_red(self):
        passed, lines = gate_changes.compare(files("["), files())
        self.assertEqual((passed, lines[0][:3]), (False, "F1:"))


class Scratch(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = os.path.realpath(tmp.name)
        self.repo = base.Repo(self.tmp, "source")
        self.seed = self.repo.commit("seed", self.gates(row() + row("I5")))

    def gates(self, table, declarations=""):
        return {gate_files.TABLE: table, gate_files.FAILURES: "", gate_files.DECLARATIONS: declarations}

    def merge(self, branch_files):
        """HEAD: the merge of a branch into a `main` that dropped row I5 after the branch forked."""
        self.repo.git("checkout", "-q", "-b", "feat")
        self.repo.commit("branch", branch_files)
        self.repo.git("checkout", "-q", "main")
        self.repo.commit("main", self.gates(row()))
        self.repo.git("merge", "-q", "--no-ff", "--no-edit", "feat")

    def in_ci(self, depth=2, sha=None):
        clone = base.Repo(self.tmp, f"clone{len(os.listdir(self.tmp))}", init=False)
        clone.git("clone", "-q", "--depth", str(depth), "file://" + self.repo.root, ".")
        env = dict(clone.env, GITHUB_ACTIONS="true", GITHUB_SHA=sha or clone.out("rev-parse", "HEAD"))
        return gate_changes.run(clone.root, env)

    def test_what_main_weakened_is_not_the_branchs(self):
        self.merge({"other": "x\n"})
        passed, lines = self.in_ci()
        self.assertTrue(passed, lines)
        self.assertIn(self.repo.out("rev-parse", "HEAD^1"), lines[0])

    def test_what_the_branch_weakened_is_red(self):
        self.merge({gate_files.FAILURES: FAILURE})
        passed, lines = self.in_ci()
        self.assertEqual((passed, changes(lines)), (False, ["known failure added"]), lines)

    def test_without_the_parent_or_on_another_commit_it_is_red(self):
        self.repo.commit("next", {"other": "x\n"})
        for name, arguments in (("depth 1", {"depth": 1}), ("another sha", {"sha": self.seed})):
            with self.subTest(name):
                passed, lines = self.in_ci(**arguments)
                self.assertEqual((passed, "cannot compare" in lines[0]), (False, True), lines)
        self.assertTrue(self.in_ci()[0])

    def test_a_revert_of_a_declared_weakening_is_green(self):
        declaration = DECLARATION.replace('"I4"', '"I5"')
        self.repo.commit("drop", self.gates(row(), declaration))
        self.assertTrue(self.in_ci()[0])
        self.repo.git("revert", "--no-edit", "HEAD")
        passed, lines = self.in_ci()
        self.assertTrue(passed, lines)

    def test_a_file_absent_from_the_base_is_empty(self):
        self.repo.commit("without", {gate_files.TABLE: None})
        self.repo.commit("with", self.gates(row()))
        passed, lines = self.in_ci()
        self.assertTrue(passed, lines)

    def test_locally_the_base_is_the_merge_base_and_without_one_it_passes(self):
        self.repo.write(gate_files.TABLE, row())
        passed, lines = gate_changes.run(self.repo.root, self.repo.env)
        self.assertEqual((passed, "not compared" in lines[0]), (True, True), lines)
        self.repo.set_local(self.seed)
        passed, lines = gate_changes.run(self.repo.root, self.repo.env)
        self.assertEqual((passed, changes(lines)), (False, ["row removed"]), lines)


class Live(unittest.TestCase):
    def test_this_change_declares_what_it_weakens(self):
        passed, lines = gate_changes.run(REPO, dict(os.environ))
        print("\n".join(lines))
        self.assertTrue(passed, "\n".join(lines))


if __name__ == "__main__":
    unittest.main()
