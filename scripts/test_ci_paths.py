"""Controls S1, S2, S3, S8a and S10 for `scripts/ci_paths.py` (the reader and matcher of
`.github/ci-paths.yml`; plan of record:
docs/plans/2026-12-scoped-local-ci-pr-a-filter-file-complement.md, 5.1 and 5.2).

S1 the grammar and the two entrances (`read_filters` on text, `read_filters_file` on a file); S2 the
matcher's boundaries and `irregular`; S3 a replay of real PRs against what the CI run did; S8a the
filter file names itself in every key; S10 the module parses with the 3.9 grammar.

HOW `scripts/ci_paths_replay.json` WAS MADE (S3). For each of the 40 merged PRs #887..#928 (#902 and
#908 are not in the run), `files` is the list dorny reads (`gh api --paginate
repos/<owner>/<repo>/pulls/<n>/files`, a `renamed` entry expanded to its new and its previous name;
none of the 40 is a rename), `filters` is the `filters:` block of the merge commit's ci.yml (a
reservation: not the PR head's, and not necessarily the filter that PR's own run used), and `observed`
is what the PR's run did (`gh pr view <n> --json statusCheckRollup`: `rust` is true unless every
"Check, Test, Lint" leg was SKIPPED, `config` is true unless "Licenses & Vulnerabilities" was). A
record is a fixed observation; it is not rebuilt periodically. A PR that changes the grammar or the
matcher adds records.
"""

from __future__ import annotations

import ast
import ci_paths
import json
import os
import tempfile
import unittest
from pathlib import Path

from ci_paths import FilterError, irregular, matches, outputs, read_filters, read_filters_file

REPO = Path(__file__).resolve().parents[1]
FILTER_FILE = REPO / ".github" / "ci-paths.yml"
REPLAY = REPO / "scripts" / "ci_paths_replay.json"
SOURCE_REL = "scripts/ci_paths.py"


def entry(pattern, key="k"):
    return "%s:\n  - '%s'\n" % (key, pattern)


class TestS1Grammar(unittest.TestCase):
    def assertRejected(self, text, lineno):
        with self.assertRaises(FilterError) as cm:
            read_filters(text)
        self.assertEqual(cm.exception.lineno, lineno, str(cm.exception))

    def test_live_file_reads(self):
        f = read_filters_file(FILTER_FILE)
        self.assertEqual(sorted(f), ["config", "rust"])
        self.assertIn("crates/**", f["rust"])
        self.assertIn("crates/**", f["config"])

    def test_good_text(self):
        self.assertEqual(
            read_filters("# c\n\nk:\n  # indented comment\n  - 'a/b'\n  - 'a.b-c_d/**'\nj-2:\n  - 'x'\n"),
            {"k": ["a/b", "a.b-c_d/**"], "j-2": ["x"]},
        )

    def test_patterns_outside_the_two_forms_are_rejected(self):
        for bad in ("*.rs", "a/*", "a/**/b", "**", "/**", "a?", "[ab]", "{a,b}", "!a", "/a", "a/", "./a", "a/../b", "a//b",
                    "a b", "a\\b", "a(b)", "a|b", "a+b", "a@b", "a/./b", "..", ".", "a/**/", "é"):
            self.assertRejected(entry(bad), 2)

    def test_lines_outside_the_four_kinds_are_rejected(self):
        for line in ('  - "a"', "  - a", "  -  'a'", "   - 'a'", "- 'a'", "  - 'a' # c", "  - 'a' ", "  - &x 'a'", "  - ['a']",
                     "  k2:", "\t- 'a'", "  - 'a'\t", "  - 'a", "  -", "  - ''", "k2: ['a']", "K:", "k_2:", "k: ", "k:x"):
            self.assertRejected("k:\n%s\n" % line, 2)

    def test_crlf_and_lone_cr(self):
        self.assertRejected("k:\r\n  - 'a'\r\n", 1)
        self.assertRejected("k:\n  - 'a'\r\n", 2)
        self.assertRejected("# c\rk:\n", 1)

    def test_structure(self):
        self.assertRejected("# only a comment\n", 1)
        self.assertRejected("", 1)
        self.assertRejected("  - 'a'\n", 1)  # an entry before any key
        self.assertRejected("k:\n  - 'a'\nk:\n  - 'b'\n", 3)  # duplicate key
        self.assertRejected("k:\n  - 'a'\n  - 'a'\n", 3)  # duplicate entry in a key
        self.assertRejected("k:\nj:\n  - 'a'\n", 1)  # empty key, not last
        self.assertRejected("j:\n  - 'a'\nk:\n", 3)  # empty key, last
        # the same entry in two keys is fine
        self.assertEqual(read_filters("a:\n  - 'x'\nb:\n  - 'x'\n"), {"a": ["x"], "b": ["x"]})

    def write(self, data):
        fd, name = tempfile.mkstemp(suffix=".yml")
        self.addCleanup(os.unlink, name)
        with os.fdopen(fd, "wb") as f:
            f.write(data)
        return name

    def test_the_two_entrances_agree(self):
        live = FILTER_FILE.read_bytes().decode("utf-8")
        self.assertEqual(read_filters_file(FILTER_FILE), read_filters(live))
        # CRLF: the file entrance must see the CR (no newline translation) and refuse exactly as text does.
        crlf = "k:\r\n  - 'a'\r\n"
        name = self.write(crlf.encode())
        with self.assertRaises(FilterError) as via_file:
            read_filters_file(name)
        with self.assertRaises(FilterError) as via_text:
            read_filters(crlf)  # known hit: the grammar's refusal is what is being passed through
        self.assertEqual(via_file.exception.lineno, via_text.exception.lineno)
        self.assertIn(name, str(via_file.exception))
        # trailing whitespace: the file entrance holds no grammar of its own (no strip before the text entrance)
        for text in ("k:\n  - 'a' \n", " k:\n  - 'a'\n"):
            name = self.write(text.encode())
            with self.assertRaises(FilterError) as f:
                read_filters_file(name)
            with self.assertRaises(FilterError) as t:
                read_filters(text)
            self.assertEqual(f.exception.lineno, t.exception.lineno, text)

    def test_file_entrance_keeps_the_offending_line(self):
        name = self.write(b"k:\n  - 'a'\n  - bad entry here\n")
        with self.assertRaises(FilterError) as cm:
            read_filters_file(name)
        self.assertIn("bad entry here", str(cm.exception))

    def test_unreadable_files_name_the_path(self):
        # not UTF-8, on a comment line (a replacement-decode would make the file readable)
        name = self.write(b"# \xff\nk:\n  - 'a'\n")
        with self.assertRaises(FilterError) as cm:
            read_filters_file(name)
        self.assertIn(name, str(cm.exception))
        self.assertEqual(cm.exception.path, name)
        missing = name + ".does-not-exist"
        with self.assertRaises(FilterError) as cm:
            read_filters_file(missing)
        self.assertIn(missing, str(cm.exception))

    def test_a_grammar_error_through_the_file_names_the_path_and_line(self):
        name = self.write(b"k:\n  - 'a/*'\n")
        with self.assertRaises(FilterError) as cm:
            read_filters_file(name)
        self.assertEqual(cm.exception.lineno, 2)
        self.assertIn(name, str(cm.exception))


class TestS2Matcher(unittest.TestCase):
    def test_boundary_table(self):
        table = (
            ("crates/**", "crates/a/b", True),
            ("crates/**", "crates/.x/.y", True),
            ("crates/**", "crates", True),  # `<dir>` itself: picomatch 2.3.1 on its own is true too (plan [C6])
            ("crates/**", "crates-x/a", False),
            ("crates/**", "cratesx", False),
            ("crates/**", "crate", False),
            ("crates/**", "a/crates/b", False),
            ("Cargo.toml", "Cargo.toml", True),
            ("Cargo.toml", "Cargo.toml.orig", False),
            ("Cargo.toml", "x/Cargo.toml", False),
            ("Cargo.toml", "cargo.toml", False),
            (".github/workflows/**", ".github/workflows/ci.yml", True),
            (".github/workflows/**", ".github/dependabot.yml", False),
        )
        for pattern, path, want in table:
            self.assertEqual(matches(pattern, path), want, (pattern, path))

    def test_any_of_any(self):
        f = {"rust": ["crates/**", "Cargo.toml"], "config": ["deny.toml"]}
        self.assertEqual(outputs(f, ["docs/a.md", "crates/x/y.rs"]), {"rust": True, "config": False})
        self.assertEqual(outputs(f, ["deny.toml", "x"]), {"rust": False, "config": True})
        self.assertEqual(outputs(f, []), {"rust": False, "config": False})
        self.assertEqual(outputs(f, ["a", "b"]), {"rust": False, "config": False})

    def test_irregular_names(self):
        for bad in ("crates/a\nb", "crates/a\rb", "crates/a\u2028b", "crates/a\u2029b", "crates/./x", "crates/../x", "crates//x",
                    "/crates", "crates/", "..", "."):
            self.assertTrue(irregular(bad), repr(bad))
        # near misses: dots inside a segment are not `.` or `..`
        for ok in ("crates/.x/y", "crates/a..b/c", "crates/...", "a/b", ".github/x", "a\u00e9b", "a\x0bb"):
            self.assertFalse(irregular(ok), repr(ok))
        # `matches` answers on them as a prefix does; the users of that answer look at `irregular` first
        self.assertTrue(matches("crates/**", "crates/./x"))


def _out(filters, files, match=matches, path_q=any, entry_q=any, key_for=lambda k: k):
    return {k: entry_q(path_q(match(e, f) for f in files) for e in filters[key_for(k)]) for k in filters}


def _drop_exact(e, f):
    return e.endswith("/**") and matches(e, f)


# S3's matcher mutants, each a way the matcher could be wrong; each must disagree with the record of
# at least one real PR, or the fixture is not protecting that part (then S2 gets a row that kills it).
MUTANTS = {
    "no prefix match (`<dir>/**` as an exact name)": dict(match=lambda e, f: f == e),
    "no exact match (complete paths never hit)": dict(match=_drop_exact),
    "key mix-up (`config` answered with `rust`'s list)": dict(key_for=lambda k: "rust"),
    "any path -> all paths": dict(path_q=all),
    "any entry -> all entries": dict(entry_q=all),
}


class TestS3Replay(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.records = json.loads(REPLAY.read_text(encoding="utf-8"))["records"]

    def test_fixture_is_not_trivial(self):
        self.assertGreaterEqual(len(self.records), 40)
        for key in ("rust", "config"):
            self.assertEqual({r["observed"][key] for r in self.records}, {True, False}, key)

    def test_no_irregular_name_in_a_record(self):
        for r in self.records:
            for f in r["files"]:
                self.assertFalse(irregular(f), (r["pr"], f))

    def test_outputs_equal_what_the_runs_did(self):
        for r in self.records:
            self.assertEqual(outputs(r["filters"], r["files"]), r["observed"], r["pr"])

    def test_every_filter_entry_is_one_of_the_two_forms(self):
        for r in self.records:
            text = "".join("%s:\n%s" % (k, "".join("  - '%s'\n" % e for e in v)) for k, v in r["filters"].items())
            self.assertEqual(read_filters(text), r["filters"], r["pr"])

    def test_each_mutant_disagrees_with_some_record(self):
        for name, kw in MUTANTS.items():
            bad = [r["pr"] for r in self.records if _out(r["filters"], r["files"], **kw) != r["observed"]]
            self.assertTrue(bad, "mutant survives the replay (add an S2 row that kills it): %s" % name)
        # the unmutated implementation of the same shape agrees everywhere (the control for the mutants)
        for r in self.records:
            self.assertEqual(_out(r["filters"], r["files"]), r["observed"], r["pr"])


class TestS8aSelf(unittest.TestCase):
    def test_the_filter_file_is_in_every_key(self):
        filters = read_filters_file(FILTER_FILE)
        self.assertTrue(filters)
        for key, pats in filters.items():
            self.assertTrue(any(matches(p, ".github/ci-paths.yml") for p in pats), key)
        # known hit: the predicate fails for a list that lacks it
        self.assertFalse(any(matches(p, ".github/ci-paths.yml") for p in ["crates/**", ".github/workflows/**"]))


class TestS10Grammar39(unittest.TestCase):
    def test_source_parses_as_3_9(self):
        # the file read is the module the other controls import, not another file
        self.assertTrue((REPO / SOURCE_REL).samefile(ci_paths.__file__))
        src = (REPO / SOURCE_REL).read_text(encoding="utf-8")
        ast.parse(src, filename=SOURCE_REL, feature_version=(3, 9))

    def test_the_probe_distinguishes(self):
        with self.assertRaises(SyntaxError):
            ast.parse("match x:\n    case 1:\n        pass\n", feature_version=(3, 9))
        ast.parse("match x:\n    case 1:\n        pass\n", feature_version=(3, 10))


if __name__ == "__main__":
    unittest.main()
