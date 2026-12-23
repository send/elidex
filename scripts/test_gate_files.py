"""Tests of `scripts/gate_files.py`: each rule red and green, and the tracked files against them."""

import os
import unittest

import gate_files

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JOB = """[[job]]
name = "check"
legs = { Linux = "ubuntu-latest", macOS = "macos-latest", Windows = "windows-latest" }
"""
CHECK = '{ job = "check", test = "elidex-js vm::host::cors::tests::cors_acac_requires_exact_true" }'
ROW = f"""[[row]]
gate = "G1"
id = "I4"
facet = "credentials-header"
state = "live"
slot = "#11-acac-exact-true-spec-alignment"
checks = [{CHECK}]
"""
UNGUARDED = """[[row]]
gate = "G2"
id = "elidex-example"
state = "unguarded"
slot = "#11-aiii-gate-tamper-hardening"
"""
PENDING = '[[row]]\ngate = "G1"\nid = "I5"\nstate = "pending"\n'
FAILURE = """[[failure]]
gate = "G3"
id = "example-problem"
slot = "#11-aiii-test-callable-kind-classification"
reason = "the menu is drawn under the page"
"""
DECLARATION = """[[declaration]]
gate = "G1"
id = "I4"
change = "row removed"
reason = "moved"
basis = "#11-acac-exact-true-spec-alignment"
"""
TABLE = JOB + ROW + UNGUARDED + PENDING


def problems(table=TABLE, failures="", declarations="", known=("G2", "G3")):
    files = (None if t is None else t if isinstance(t, bytes) else t.encode() for t in (table, failures, declarations))
    return gate_files.problems(*files, known)


def changed(text, old, new):
    assert old in text, old
    return text.replace(old, new, 1)


class Rules(unittest.TestCase):
    def red(self, rule, **files):
        found = problems(**files)
        self.assertTrue(any(p.startswith(rule + ":") for p in found), f"{rule} not in {found} for {files}")

    def cases(self, rule, name, base, edits):
        """Each edit of `base`, given as the file `name`, is red with `rule`."""
        for old, new in edits:
            with self.subTest(old=old, new=new):
                self.red(rule, **{name: changed(base, old, new)})

    def test_the_base_files_are_green(self):
        self.assertEqual(problems(failures=FAILURE, declarations=DECLARATION), [])
        self.assertEqual(problems(table="", known=()), [])

    def test_f1_the_shape_of_a_file(self):
        for name in ("table", "failures", "declarations"):
            for text in (None, b"# \xff", "[", "other = 1", "[[other]]"):
                with self.subTest(file=name, text=text):
                    self.red("F1", **{name: text})
        self.cases("F1", "table", TABLE, [
            ('name = "check"', 'name = "check"\nx = "y"'),
            ('Linux = "ubuntu-latest"', "Linux = 1"),
            ('gate = "G1"', "gate = 1"),
            (f"checks = [{CHECK}]", 'checks = "x"'),
            ('{ job = "check"', '{ x = "y", job = "check"'),
        ])
        self.red("F1", table="row = 1")
        self.red("F1", failures=FAILURE + 'state = "known-failure"')
        self.red("F1", declarations=DECLARATION + "basis2 = 1")

    def test_f2_the_form_of_a_value(self):
        self.cases("F2", "table", TABLE, [
            ('gate = "G1"', 'gate = "G4"'),
            ('gate = "G1"\n', ""),
            ('id = "I4"', 'id = ""'),
            ('id = "I4"', 'id = "I4\\n5"'),
            ('id = "I4"', 'id = " I4"'),
            ('facet = "credentials-header"', 'facet = "Credentials_header"'),
            ('slot = "#11-acac', 'slot = "11-acac'),
        ])
        self.cases("F2", "failures", FAILURE, [('page"', 'page "'), ('gate = "G3"', 'gate = "g3"')])
        self.cases("F2", "declarations", DECLARATION, [('reason = "moved"', 'reason = ""'), ('gate = "G1"', 'gate = "G9"')])

    def test_f3_the_state(self):
        self.cases("F3", "table", TABLE, [('state = "live"', 'state = "done"'), ('state = "live"\n', "")])
        for state, home in (("known-failure", gate_files.FAILURES), ("not-offered", "definition document")):
            found = problems(table=changed(TABLE, 'state = "live"', f'state = "{state}"'))
            self.assertTrue(any(p.startswith("F3:") and home in p for p in found), found)

    def test_f4_the_checks_and_slot_of_a_state(self):
        self.cases("F4", "table", TABLE, [
            (f"checks = [{CHECK}]", "checks = []"),
            ('gate = "G2"', 'gate = "G3"'),
            ('state = "unguarded"', f'state = "unguarded"\nchecks = [{CHECK}]'),
            ('slot = "#11-aiii-gate-tamper-hardening"\n', ""),
        ])
        full = f'state = "pending"\nslot = "#11-aiii-gate-tamper-hardening"\nchecks = [{CHECK}]'
        self.assertEqual(problems(table=changed(TABLE, 'state = "pending"', full)), [])

    def test_f5_a_check_names_a_job_and_a_test(self):
        test = '"elidex-js vm::host::cors::tests::cors_acac_requires_exact_true"'
        self.cases("F5", "table", TABLE, [
            ('{ job = "check"', '{ job = "tools"'),
            (test, '"elidex-js"'),
            (test, '"elidex-js a b"'),
            (test, '"elidex-js  a"'),
            (f", test = {test}", ""),
        ])

    def test_f6_no_two_alike(self):
        self.red("F6", table=TABLE + ROW)
        self.assertEqual(problems(table=TABLE + changed(ROW, '"credentials-header"', '"other-facet"')), [])
        self.red("F6", table=changed(TABLE, f"[{CHECK}]", f"[{CHECK}, {CHECK}]"))
        self.assertEqual(problems(table=changed(TABLE, f"[{CHECK}]", f'[{CHECK}, {changed(CHECK, "_true", "_two")}]')), [])

    def test_f7_known_failures(self):
        self.assertTrue(any(p.startswith("F7:") for p in problems(failures=FAILURE, known=gate_files.KNOWN_FAILURE_GATES)))
        self.cases("F7", "failures", FAILURE, [
            ('gate = "G3"', 'gate = "G1"'),
            ('slot = "#11-aiii-test-callable-kind-classification"\n', ""),
            ('reason = "the menu is drawn under the page"\n', ""),
        ])
        self.red("F7", failures=FAILURE + FAILURE)
        self.red("F7", failures=changed(FAILURE, 'gate = "G3"\nid = "example-problem"', 'gate = "G2"\nid = "elidex-example"'))

    def test_f8_declarations(self):
        self.cases("F8", "declarations", DECLARATION, [
            ('change = "row removed"', 'change = "row removed"\njob = "check"'),
            ('gate = "G1"\nid = "I4"\n', ""),
            ('change = "row removed"\n', ""),
            ('reason = "moved"\n', ""),
            ('basis = "#11-acac-exact-true-spec-alignment"\n', ""),
            ('basis = "#11-acac-exact-true-spec-alignment"', 'basis = "PM"'),
        ])
        for old, new in (('"#11-acac-exact-true-spec-alignment"', '"PM 1662"'), ('gate = "G1"\nid = "I4"', 'job = "check"')):
            self.assertEqual(problems(declarations=changed(DECLARATION, old, new)), [])

    def test_f9_jobs_and_legs(self):
        self.cases("F9", "table", TABLE, [
            ('name = "check"\n', ""),
            (JOB, JOB + JOB),
            ('legs = { Linux = "ubuntu-latest", macOS = "macos-latest", Windows = "windows-latest" }', "legs = {}"),
            ("Linux =", "linux ="),
            ('"ubuntu-latest"', '"macos-latest"'),
        ])


class Live(unittest.TestCase):
    def test_the_tracked_files_follow_the_rules(self):
        files = (gate_files.read_bytes(os.path.join(REPO, path))
                 for path in (gate_files.TABLE, gate_files.FAILURES, gate_files.DECLARATIONS))
        self.assertEqual(gate_files.problems(*files, gate_files.KNOWN_FAILURE_GATES), [])


if __name__ == "__main__":
    unittest.main()
