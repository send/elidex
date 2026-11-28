"""Tests for ecs_mission_ratchet.py (runs in the `tools` job). No skips: the hook comparison
degrades to fixtures-only when the hook file is absent (CI)."""
import contextlib
import importlib.util
import io
import json
import os
import signal
import subprocess
import sys
import tempfile
import time
import types
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


mod = load(os.path.join(HERE, "ecs_mission_ratchet.py"), "ecs_mission_ratchet_under_test")
iso = load(os.path.join(HERE, "githooks", "isolated_git.py"), "isolated_git_under_test")  # T4: the `--rev` tests run in its Sandbox
with open(os.path.join(HERE, "ecs_mission_fixtures.json"), encoding="utf-8") as _f:
    FX = json.load(_f)
HOOK_PATH = os.environ.get("ECS_GUARD_HOOK") or os.path.expanduser("~/.claude/hooks/ecs-mission-guard.py")
REPO = mod.repo_root_of(HERE)
ALLOWLIST = mod.DEFAULT_ALLOWLIST


def tagged_pairs():
    return [(l, t) for l in FX["deny"] for t in FX["tags"]]


def fixture_lines():
    return list(FX["deny"]) + list(FX["pass"]) + [l + " " + t for l, t in tagged_pairs()]


class Fixtures(unittest.TestCase):
    def test_deny(self):
        for l in FX["deny"]:
            with self.subTest(line=l):
                self.assertEqual(mod.line_denied(l), "deny")

    def test_tagged(self):
        for l, t in tagged_pairs():
            with self.subTest(line=l, tag=t):
                self.assertEqual(mod.line_denied(l + " " + t), "tagged")

    def test_pass(self):
        for l in FX["pass"]:
            with self.subTest(line=l):
                self.assertIsNone(mod.line_denied(l))


class HookParity(unittest.TestCase):
    def test_parity(self):
        if not os.path.isfile(HOOK_PATH):
            print("ecs-mission hook parity: hook not present (%s); fixtures only, hook comparison not available" % HOOK_PATH)
            return
        hook = load(HOOK_PATH, "ecs_guard_hook_under_test")
        lines = fixture_lines() + [l for _, text in mod.iter_texts(REPO) for l in text.splitlines()]
        mism = [l for l in lines if hook.line_denied(l) != mod.line_denied(l)]
        print("ecs-mission hook parity: hook present: %d lines compared, %d mismatches" % (len(lines), len(mism)))
        self.assertEqual(mism[:5], [])


class WholeTree(unittest.TestCase):
    def test_tree_matches_allowlist(self):
        self.assertEqual(mod.check(REPO, ALLOWLIST), [])


SRC = os.path.join(HERE, "ecs_mission_ratchet.py")
LINE = "matches Chrome here"


class ScratchRepo:
    """The one temp-repo fixture: a hermetic repository under a temp dir (own HOME, no global or system
    git config, commit identity fixed, hooks off); `m` is the checker module (the real one, or a mutant copy)."""

    def __init__(self, m, files=None):
        self.m = m
        self.td = tempfile.TemporaryDirectory()
        self.root = os.path.join(self.td.name, "repo")
        os.makedirs(self.root)
        home = os.path.join(self.td.name, "home")
        os.makedirs(home)
        self.env = dict(m.git_env(), HOME=home, GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_NOSYSTEM="1")
        self.git("init", "-q")
        self.put_files(files or {})

    def git(self, *args):
        cmd = ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"]
        return subprocess.run(cmd + list(args), cwd=self.root, check=True, env=self.env, capture_output=True).stdout.decode().strip()

    def write(self, name, data):
        p = os.path.join(self.root, name)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb") as f:
            f.write(data if isinstance(data, bytes) else data.encode("utf-8"))

    def put_files(self, files):
        """Write and stage `files` (name -> data) with one `git add`."""
        for name, data in files.items():
            self.write(name, data)
        if files:
            self.git("add", "--", *files)

    def put(self, name, data):
        self.put_files({name: data})

    def commit(self, msg="c"):
        self.git("commit", "-q", "--allow-empty", "-m", msg)
        return self.git("rev-parse", "HEAD")

    def close(self):
        self.td.cleanup()


class AddNewHarness(ScratchRepo):
    """Runs the --add-new / --relabel checker on a scratch repository whose base commit carries a classifier
    that denies nothing."""

    def __init__(self, m, files=None, rows=()):
        super().__init__(m, files)
        self.base_src("def denied(line):\n    return False\n")  # the default base classifier denies nothing
        self.al = os.path.join(self.td.name, "allow.tsv")
        self.allow(*rows)

    def base_src(self, src):
        """Commit `src` as the classifier module together with every file put so far; HEAD is the base
        the scenarios pass as the base (a file put afterwards is a line added after the base)."""
        self.put(mod.RATCHET_REL, src)
        self.commit("base")

    def allow(self, *rows, header="# header\n"):
        with open(self.al, "w", encoding="utf-8") as f:
            f.write(header + "".join(r + "\n" for r in rows))

    def slurp(self):
        with open(self.al, "rb") as f:
            return f.read()

    def add(self, *spec, base="HEAD"):
        return self.m.add_new(self.root, self.al, self.m.parse_tsv("\n".join(spec) + "\n"), base)

    def relabel(self, *spec):
        return self.m.relabel(self.root, self.al, self.m.parse_tsv("\n".join(spec) + "\n"))


class Controls(unittest.TestCase):
    def setUp(self):
        self.h = AddNewHarness(mod)
        self.addCleanup(self.h.close)
        self.root, self.al, self.env = self.h.root, self.h.al, self.h.env

    def put(self, name, data):
        self.h.put(name, data)

    def allow(self, *rows, header="# header\n"):
        self.h.al = self.al
        self.h.allow(*rows, header=header)

    def slurp(self):
        with open(self.al, encoding="utf-8") as f:
            return f.read()

    def check(self):
        return mod.check(self.root, self.al)

    def test_new_hit(self):
        self.put("a.md", "ok\nmatches Chrome here\n")
        self.allow()
        errs = self.check()
        self.assertTrue(any(e.startswith("new untagged browser mention: a.md:2: matches Chrome here") for e in errs), errs)
        self.assertTrue(any("not a remedy" in e for e in errs))

    def test_tagged_ok(self):
        self.put("a.md", "matches Chrome here [spec]\nplain\n")
        self.allow()
        self.assertEqual(self.check(), [])

    def test_allowlisted_ok(self):
        self.put("a.md", "matches   Chrome here\n")
        self.allow("N\t-\ta.md\tmatches Chrome here")
        self.assertEqual(self.check(), [])

    def test_stale(self):
        self.put("a.md", "plain\n")
        self.allow("N\t-\ta.md\tmatches Chrome here")
        errs = self.check()
        self.assertEqual(len(errs), 1)
        self.assertIn("stale allowlist row", errs[0])

    def test_multiplicity(self):
        self.put("a.md", "matches Chrome here\nmatches Chrome here\n")
        self.allow("N\t-\ta.md\tmatches Chrome here")
        errs = [e for e in self.check() if e.startswith("new untagged")]
        self.assertEqual(len(errs), 1)
        self.assertIn("a.md:2:", errs[0])

    def test_t_row_needs_slot(self):
        self.put("a.md", "matches Chrome here\n")
        self.allow("T\t-\ta.md\tmatches Chrome here")
        errs = self.check()
        self.assertEqual(len(errs), 1)
        self.assertIn("must carry a slot", errs[0])

    def test_t_row_with_slot_ok(self):
        self.put("a.md", "matches Chrome here\n")
        self.allow("T\t#11-some-slot\ta.md\tmatches Chrome here")
        self.assertEqual(self.check(), [])

    def test_bad_slot_class_columns(self):
        self.put("a.md", "matches Chrome here\n")
        self.allow("N\tslot\ta.md\tmatches Chrome here", "?\t-\ta.md\tmatches Chrome here", "N\ta.md")
        errs = self.check()
        self.assertTrue(any("bad slot shape" in e for e in errs))
        self.assertTrue(any("unknown class" in e for e in errs))
        self.assertTrue(any("need 4 TAB-separated columns" in e for e in errs))

    def test_unsorted(self):
        self.put("a.md", "matches Chrome here\nmatches Blink here\n")
        self.allow("N\t-\ta.md\tmatches draft", "N\t-\ta.md\tmatches Chrome here")
        errs = self.check()
        self.assertTrue(any("sorted" in e for e in errs), errs)
        self.put("b.md", "matches Chrome here\nmatches Blink here\n")
        self.allow("N\t-\ta.md\tmatches Chrome here", "N\t-\ta.md\tmatches Blink here",
                   "N\t-\tb.md\tmatches Blink here", "N\t-\tb.md\tmatches Chrome here")
        self.assertTrue(any("sorted" in e for e in self.check()))
        self.allow("N\t-\ta.md\tmatches Blink here", "N\t-\ta.md\tmatches Chrome here",
                   "N\t-\tb.md\tmatches Blink here", "N\t-\tb.md\tmatches Chrome here")
        self.assertEqual(self.check(), [])

    def test_row_text_not_deny_line(self):
        self.put("a.md", "plain\n")
        self.allow("N\t-\ta.md\tplain text")
        errs = self.check()
        self.assertTrue(any("not a normalised deny line" in e for e in errs), errs)

    def test_prune_drops_only_stale(self):
        self.put("a.md", "matches Chrome here\nmatches Blink here\nmatches Servo here\n")
        self.allow("N\t-\ta.md\tmatches Blink here",
                   "N\t-\ta.md\tmatches Chrome here",
                   "N\t-\ta.md\tmatches Gecko here",
                   "N\t-\tz.md\tgone Chrome line",
                   header="# keep me\n")
        before = self.slurp()
        dropped, _ = mod.prune(self.root, self.al)
        after = self.slurp()
        self.assertEqual(dropped, 2)
        self.assertTrue(after.startswith("# keep me\n"))
        self.assertNotIn("Gecko", after)
        self.assertNotIn("gone", after)
        self.assertNotIn("Servo", after)  # the untracked-by-allowlist hit is not added
        self.assertEqual(after.count("\n"), before.count("\n") - 2)
        errs = self.check()
        self.assertTrue(any("new untagged browser mention: a.md:3: matches Servo here" in e for e in errs))
        self.assertFalse(any("stale" in e for e in errs))

    def test_nul_skipped_non_utf8_scanned(self):
        self.put("bin.dat", b"matches Chrome here\0\n")
        self.put("late_nul.md", b"x" * 8000 + b"\nmatches Chrome here\0\n")
        self.put("nul_7999.md", b"matches Chrome here\n" + b"x" * (7999 - 20) + b"\0")
        self.put("nul_8000.md", b"matches Chrome here\n" + b"x" * (8000 - 20) + b"\0")
        self.put("latin1.md", b"caf\xe9\nmatches Chrome here\n")
        self.allow()
        errs = self.check()
        self.assertTrue(any("latin1.md:2: matches Chrome here" in e for e in errs), errs)
        self.assertFalse(any("bin.dat" in e for e in errs), errs)
        self.assertTrue(any("late_nul.md:2: matches Chrome here" in e for e in errs), errs)
        self.assertFalse(any("nul_7999.md" in e for e in errs), errs)
        self.assertTrue(any("nul_8000.md:1: matches Chrome here" in e for e in errs), errs)

    def test_line_numbers_split_on_newline_only(self):
        self.put("a.md", "x\x0cy\u2028z\r\nmatches Chrome here\r\n")
        self.allow()
        self.assertTrue(any("a.md:2: matches Chrome here" in e for e in self.check()))

    def test_tag_behind_cr_does_not_cover_other_segment(self):
        self.put("a.md", b"matches Chrome here\rnote [spec]\n")
        self.allow()
        self.assertTrue(any("a.md:1: matches Chrome here note [spec]" in e for e in self.check()))

    def test_tracked_symlink_allowlist_excluded_by_own_name(self):
        target = os.path.join(os.path.dirname(self.root), "outside.tsv")  # untracked target
        open(target, "w").close()
        os.symlink(target, os.path.join(self.root, "allow.tsv"))
        subprocess.run(["git", "add", "allow.tsv"], cwd=self.root, check=True, env=self.env)
        self.al = os.path.join(self.root, "allow.tsv")
        self.put("a.md", "matches Chrome here\n")
        self.allow("N\t-\ta.md\tmatches Chrome here")
        self.assertEqual(self.check(), [])

    def test_self_files_not_scanned(self):
        for rel in mod.SELF_FILES:
            self.put(rel, "matches Chrome here\n")
        self.allow()
        self.assertEqual(self.check(), [])

    def test_symlinked_root_still_excludes_allowlist(self):
        link = self.root + "-link"
        os.symlink(self.root, link)
        self.al = os.path.join(link, "allow.tsv")
        self.put("a.md", "matches Chrome here\n")
        self.allow("N\t-\ta.md\tmatches Chrome here")
        subprocess.run(["git", "add", "allow.tsv"], cwd=self.root, check=True, env=self.env)
        self.assertEqual(mod.check(os.path.realpath(self.root), self.al), [])

    def test_inherited_git_dir_ignored(self):
        self.put("a.md", "matches Chrome here\n")
        self.allow()
        other = tempfile.TemporaryDirectory()
        self.addCleanup(other.cleanup)
        subprocess.run(["git", "init", "-q", other.name], check=True, env=self.env)
        with mock.patch.dict(os.environ, {"GIT_DIR": os.path.join(other.name, ".git")}):
            errs = self.check()
        self.assertTrue(any("a.md:1: matches Chrome here" in e for e in errs), errs)

    def test_allowlist_inside_repo_not_scanned(self):
        self.al = os.path.join(self.root, "allow.tsv")
        self.put("a.md", "matches Chrome here\n")
        self.allow("N\t-\ta.md\tmatches Chrome here")
        subprocess.run(["git", "add", "allow.tsv"], cwd=self.root, check=True, env=self.env)
        self.assertEqual(self.check(), [])


def sc_control(m):
    h = AddNewHarness(m, {"a.md": "ok\n" + LINE + "\n"})
    try:
        errs, added = h.add("T\t#11-x\ta.md\t2")
        return (errs == [] and added == ["T\t#11-x\ta.md\t" + LINE]
                and h.slurp() == ("# header\nT\t#11-x\ta.md\t" + LINE + "\n").encode()
                and m.check(h.root, h.al) == [])
    finally:
        h.close()


def _rejected(m, files, spec, rows=()):
    h = AddNewHarness(m, files, rows)
    try:
        before = h.slurp()
        errs, added = h.add(*spec)
        return bool(errs) and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_class_s(m):  # (a)
    return _rejected(m, {"a.md": LINE + "\n"}, ["S\t#11-x\ta.md\t1"])


def sc_class_substr(m):  # (a) exact membership: "" and "TD" are not classes (Codex #652)
    return _rejected(m, {"a.md": LINE + "\n"}, ["\t#11-x\ta.md\t1"]) and _rejected(m, {"a.md": LINE + "\n"}, ["TD\t#11-x\ta.md\t1"])


def sc_slot_dash(m):  # (b)
    return _rejected(m, {"a.md": LINE + "\n"}, ["T\t-\ta.md\t1"])


def sc_not_denied(m):  # (d) denied()
    return _rejected(m, {"a.md": "plain\n" + LINE + "\n"}, ["T\t#11-x\ta.md\t1"])


def sc_covered(m):  # (d) count vs existing row
    return _rejected(m, {"a.md": LINE + "\n"}, ["T\t#11-x\ta.md\t1"], ["N\t-\ta.md\t" + LINE])


def sc_range(m):  # (c) line_no
    return _rejected(m, {"a.md": LINE + "\n"}, ["T\t#11-x\ta.md\t9"])


def sc_self_file(m):  # (c) SELF_FILES
    rel = m.SELF_FILES[0]
    return _rejected(m, {rel: LINE + "\n"}, ["T\t#11-x\t%s\t1" % rel])


def sc_base_denies(m):  # base scope: the base classifier already denies the line
    h = AddNewHarness(m, {"a.md": LINE + "\n"})
    try:
        with open(SRC, encoding="utf-8") as f:
            h.base_src(f.read())
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t1")
        return bool(errs) and "not newly denied" in errs[0] and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_base_raw_line(m):  # the base judges the raw line: \x0c is collapsed by normalise() but splits segments
    h = AddNewHarness(m, {"a.md": "matches Chrome\x0chere\n"})
    try:
        h.base_src("def denied(line):\n    return '\\x0c' in line\n")
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t1")
        return bool(errs) and "not newly denied" in errs[0] and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_base_real_ff(m):  # real classifier at base: `Chrome is fast\x0c[spec]` is denied at base, tagged once normalised
    h = AddNewHarness(m, {"a.md": "Chrome is fast\x0c[spec]\n"})
    try:
        with open(SRC, encoding="utf-8") as f:
            h.base_src(f.read())
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t1")
        return bool(errs) and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_norm_not_denied(m):  # normalised text not denied now: the row would be malformed (base denies nothing)
    h = AddNewHarness(m, {"a.md": "Chrome is fast\x0c[spec]\n"})
    try:
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t1")
        return bool(errs) and "not itself denied" in errs[0] and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_not_at_base(m):  # a line added after the base commit is never allowlisted, even if base does not deny it
    h = AddNewHarness(m, {"a.md": "ok\n"})
    try:
        h.put("a.md", "ok\n" + LINE + "\n")
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t2")
        return bool(errs) and "not present at base" in errs[0] and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_new_file(m):  # a file that is not at base at all
    h = AddNewHarness(m, {"b.md": "ok\n"})
    try:
        h.put("a.md", LINE + "\n")
        errs, added = h.add("T\t#11-x\ta.md\t1")
        return bool(errs) and "not present at base" in errs[0] and added == []
    finally:
        h.close()


def sc_base_count(m):  # count-based: base has one occurrence, the PR added a second; one row exists already
    h = AddNewHarness(m, {"a.md": LINE + "\n"}, ["N\t-\ta.md\t" + LINE])
    try:
        h.put("a.md", LINE + "\n" + LINE + "\n")
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t2")
        return bool(errs) and "not present at base" in errs[0] and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_ln_garbage(m):  # '\u00b2' passes isdigit() but not int(): an error item, no traceback
    return _rejected(m, {"a.md": LINE + "\n"}, ["T\t#11-x\ta.md\t\u00b2"])


def sc_ln_zero(m):
    return _rejected(m, {"a.md": LINE + "\n"}, ["T\t#11-x\ta.md\t0"])


def sc_dup_named(m):  # line 1 named twice must not cover the un-named identical line 2
    return _rejected(m, {"a.md": LINE + "\n" + LINE + "\n"}, ["T\t#11-x\ta.md\t1", "T\t#11-x\ta.md\t1"])


def sc_shape_add(m):  # a 5-column row blocks the write; the file is untouched, rows are not dropped
    h = AddNewHarness(m, {"a.md": LINE + "\n"}, ["N\t-\tb.md\tx\textra"])
    try:
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t1")
        return bool(errs) and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_shape_prune(m):  # a 3-column row beside a stale row: no traceback, file unchanged
    h = AddNewHarness(m, {"a.md": "plain\n"}, ["N\t-\tb.md", "S\t-\ta.md\t" + LINE])
    try:
        before = h.slurp()
        n, diff = h.m.prune(h.root, h.al)
        return n == 0 and h.slurp() == before and bool(h.m.errors(*diff))
    finally:
        h.close()


def sc_shape_relabel(m):
    return _relabel_rejected(m, ["T\t#11-x\ta.md\t1"], [ROW_S, "N\t-\tb.md"])


def sc_base_unreadable(m):  # a base that cannot be read accepts nothing
    h = AddNewHarness(m, {"a.md": LINE + "\n"})
    try:
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t1", base="no-such-rev")
        return bool(errs) and added == [] and h.slurp() == before
    finally:
        h.close()


ROW_S = "S\t-\ta.md\t" + LINE


def _relabel_rejected(m, spec, rows=(ROW_S,), files=None):
    h = AddNewHarness(m, files or {"a.md": LINE + "\n"}, rows)
    try:
        before = h.slurp()
        errs, moved = h.relabel(*spec)
        return bool(errs) and moved == [] and h.slurp() == before
    finally:
        h.close()


def sc_rl_control(m):  # S -> T with a slot: row count unchanged, check passes
    h = AddNewHarness(m, {"a.md": LINE + "\n"}, [ROW_S])
    try:
        errs, moved = h.relabel("T\t#11-x\ta.md\t1")
        return (errs == [] and moved == [ROW_S + " -> T\t#11-x\ta.md\t" + LINE]
                and h.slurp() == ("# header\nT\t#11-x\ta.md\t" + LINE + "\n").encode()
                and m.check(h.root, h.al) == [])
    finally:
        h.close()


def sc_rl_class_s(m):  # relabel moves only toward T / D
    return _relabel_rejected(m, ["S\t#11-x\ta.md\t1"], ["N\t-\ta.md\t" + LINE])


def sc_rl_class_substr(m):  # exact membership on the target class (Codex #652)
    return (_relabel_rejected(m, ["\t#11-x\ta.md\t1"], ["N\t-\ta.md\t" + LINE])
            and _relabel_rejected(m, ["TD\t#11-x\ta.md\t1"], ["N\t-\ta.md\t" + LINE]))


def sc_rl_t_to_d(m):  # a T row is never moved (T <-> D would swap the slot)
    return _relabel_rejected(m, ["D\t#11-y\ta.md\t1"], ["T\t#11-x\ta.md\t" + LINE])


def sc_rl_line0(m):
    return _relabel_rejected(m, ["T\t#11-x\ta.md\t0"], files={"a.md": LINE})  # line 0 must not wrap to the last line


def sc_rl_ln_garbage(m):
    return _relabel_rejected(m, ["T\t#11-x\ta.md\t\u00b2"])


def sc_rl_slot_dash(m):
    return _relabel_rejected(m, ["T\t-\ta.md\t1"])


def sc_rl_slot_empty(m):
    return _relabel_rejected(m, ["T\t\ta.md\t1"])


def sc_rl_no_row(m):  # a row for another text of the same path is not a match
    return _relabel_rejected(m, ["T\t#11-x\ta.md\t1"], ["N\t-\ta.md\tmatches Firefox here"])


def sc_rl_already(m):
    return _relabel_rejected(m, ["T\t#11-x\ta.md\t1"], ["T\t#11-y\ta.md\t" + LINE])


def sc_rl_not_denied(m):
    return _relabel_rejected(m, ["T\t#11-x\ta.md\t1"], ["S\t-\ta.md\tplain"], {"a.md": "plain\n"})


def sc_rl_atomic(m):  # one bad row in the batch: nothing is written
    return _relabel_rejected(m, ["T\t#11-x\ta.md\t1", "T\t#11-x\tb.md\t1"], [ROW_S, "S\t-\tb.md\tplain"],
                             {"a.md": LINE + "\n", "b.md": "plain\n"})


def sc_rl_consumed(m):  # two spec rows for one allowlist row: the second finds none left
    return _relabel_rejected(m, ["T\t#11-x\ta.md\t1", "D\t#11-x\ta.md\t1"])


def sc_base_used(m):  # base has the line once, the PR has it on 2 lines, no rows yet: the 2nd spec row exceeds the base count
    h = AddNewHarness(m, {"a.md": LINE + "\n"})
    try:
        h.put("a.md", LINE + "\n" + LINE + "\n")
        before = h.slurp()
        errs, added = h.add("T\t#11-x\ta.md\t1", "T\t#11-x\ta.md\t2")
        return len(errs) == 1 and "spec line 2" in errs[0] and "not present at base" in errs[0] and added == [] and h.slurp() == before
    finally:
        h.close()


def sc_atomic(m):
    return _rejected(m, {"a.md": LINE + "\n", "b.md": "plain\n"},
                     ["T\t#11-x\ta.md\t1", "T\t#11-y\tb.md\t1"])


def sc_count(m):  # a batch naming the one new hit twice is rejected (named twice); the existing row covers the other occurrence
    return _rejected(m, {"a.md": LINE + "\n" + LINE + "\n"}, ["T\t#11-x\ta.md\t2", "T\t#11-x\ta.md\t2"],
                     ["N\t-\ta.md\t" + LINE])


def sc_cli_default_base(m):  # main(["--add-new", spec]) succeeds against refs/remotes/origin/main and prints its sha
    h = AddNewHarness(m, {"a.md": LINE + "\n"})  # base commit: the classifier denies nothing
    try:
        base_sha = subprocess.run(["git", "rev-parse", "HEAD"], cwd=h.root, check=True, env=h.env,
                                  capture_output=True).stdout.decode().strip()
        subprocess.run(["git", "update-ref", "refs/remotes/origin/main", base_sha], cwd=h.root, check=True, env=h.env)
        with open(SRC, encoding="utf-8") as f:
            h.base_src(f.read())  # HEAD widens the classifier: base HEAD would deny the line, origin/main does not
        spec = os.path.join(h.td.name, "spec.tsv")
        with open(spec, "w", encoding="utf-8") as f:
            f.write("T\t#11-x\ta.md\t1\n")
        out = io.StringIO()
        with mock.patch.object(m, "__file__", os.path.join(h.root, ".claude", "tools", "ecs_mission_ratchet.py"), create=True), \
                mock.patch.object(m, "DEFAULT_ALLOWLIST", h.al), contextlib.redirect_stdout(out):
            rc = m.main(["--add-new", spec])
        return rc == 0 and ("base: origin/main = " + base_sha) in out.getvalue() and "\ta.md\t" in h.slurp().decode()
    finally:
        h.close()


SCENARIOS = {
    "control": sc_control, "class_s": sc_class_s, "class_substr": sc_class_substr, "slot_dash": sc_slot_dash, "not_denied": sc_not_denied,
    "covered": sc_covered, "range": sc_range, "self_file": sc_self_file, "atomic": sc_atomic, "count": sc_count,
    "base_denies": sc_base_denies, "base_unreadable": sc_base_unreadable,
    "base_raw_line": sc_base_raw_line, "base_real_ff": sc_base_real_ff, "norm_not_denied": sc_norm_not_denied,
    "not_at_base": sc_not_at_base, "new_file": sc_new_file, "base_count": sc_base_count, "base_used": sc_base_used,
    "ln_garbage": sc_ln_garbage, "ln_zero": sc_ln_zero, "dup_named": sc_dup_named,
    "shape_add": sc_shape_add, "shape_prune": sc_shape_prune, "shape_relabel": sc_shape_relabel,
    "rl_t_to_d": sc_rl_t_to_d, "rl_line0": sc_rl_line0, "rl_ln_garbage": sc_rl_ln_garbage,
    "rl_control": sc_rl_control, "rl_class_s": sc_rl_class_s, "rl_class_substr": sc_rl_class_substr, "rl_slot_dash": sc_rl_slot_dash,
    "rl_slot_empty": sc_rl_slot_empty, "rl_no_row": sc_rl_no_row, "rl_already": sc_rl_already,
    "rl_not_denied": sc_rl_not_denied, "rl_atomic": sc_rl_atomic, "rl_consumed": sc_rl_consumed,
    "cli_default_base": sc_cli_default_base,
}
ALLOW_REL = ".claude/tools/ecs-mission-allowlist.tsv"


class RevRepo:
    """Sandbox repository for `--rev` (T4): commits carry the ratchet module (`src`), its allowlist and `files`.
    `run(rev)` is the hook's call shape in a child process: the ratchet text on stdin, `python3 -I - --rev <rev>`.
    The text is `m`'s (the real module's, or a mutant's SRC_TEXT)."""

    def __init__(self, m, files=None, src=None, rows=(), ratchet=True):
        self.m, self.sb = m, iso.Sandbox(__file__)
        self.root = self.sb.init(self.sb.path("repo"))
        self.put_files(files or {})
        if ratchet:
            self.add_ratchet(src, rows)

    def git(self, *args, **kw):
        return self.sb.git(self.root, *args, **kw).strip()

    def write(self, name, data):
        p = os.path.join(self.root, name)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w") as f:
            f.write(data)

    def put_files(self, files):
        for name, data in files.items():
            self.write(name, data)
        if files:
            self.git("add", "--", *files)

    def put(self, name, data):
        self.put_files({name: data})

    def commit(self, msg="c"):
        self.git("commit", "-q", "--allow-empty", "-m", msg)
        return self.git("rev-parse", "HEAD")

    def add_ratchet(self, src=None, rows=()):
        self.put_files({mod.RATCHET_REL: _src() if src is None else src,
                        ALLOW_REL: "# header\n" + "".join(r + "\n" for r in rows)})

    def run(self, rev, cwd=None, env=None):
        return self.sb.run(["python3", "-I", "-", "--rev", rev], cwd or self.root, input=_text(self.m), env=env)

    def close(self):
        self.sb.close()


def _text(m):  # what a `--rev` run of module `m` feeds the child: a mutant's source, else the real one
    return getattr(m, "SRC_TEXT", None) or _src()


def _src():
    with open(SRC, encoding="utf-8") as f:
        return f.read()


def _src_with(old, new):
    return mutated_source([(old, new)])


def _rev(m, fn, **kw):
    r = RevRepo(m, **kw)
    try:
        return bool(fn(r))
    finally:
        r.close()


def sc_rev_tree(m):  # the committed tree is judged, not the files on disk
    def f(r):
        ok_sha = r.commit("clean")
        r.write("a.md", LINE + "\n")  # working tree only
        rc, out, _ = r.run(ok_sha)
        if not (rc == 0 and "ok (0 allowlisted" in out):
            return False
        r.put("a.md", LINE + "\n")
        bad_sha = r.commit("mention")
        r.write("a.md", "ok\n")  # removed from the working tree only
        rc, out, _ = r.run(bad_sha)
        return rc == 1 and "new untagged browser mention: a.md:1" in out
    return _rev(m, f, files={"a.md": "ok\n"})


def sc_rev_classifier(m):  # <sha>'s classifier denies an extra word and <sha>'s allowlist rows cover it
    row = "N\t-\ta.md\tmatches Zorblax here"
    src = _src_with("Servo|Ladybird)", "Servo|Ladybird|Zorblax)")
    def f(r):
        rc, out, _ = r.run(r.commit())
        return rc == 0 and "ok (1 allowlisted" in out
    return _rev(m, f, files={"a.md": "matches Zorblax here\n"}, src=src, rows=[row])


def sc_rev_selffiles(m):  # <sha>'s SELF_FILES names a fixture full of engine names
    src = _src_with('"ecs_mission_fixtures.json"))', '"ecs_mission_fixtures.json", "extra_fixture.txt"))')
    def f(r):
        rc, out, _ = r.run(r.commit())
        return rc == 0 and "ok (0 allowlisted" in out
    return _rev(m, f, files={".claude/tools/extra_fixture.txt": "Chrome and Gecko here\n"}, src=src)


def sc_rev_no_ratchet(m):
    def f(r):
        c0 = r.commit("before")
        r.add_ratchet()
        c1 = r.commit("adds the ratchet")
        r.git("update-ref", "refs/remotes/origin/main", c1)
        r.git("rm", "-q", mod.RATCHET_REL)
        c2 = r.commit("deletes it")
        rc0, out0, _ = r.run(c0)
        rc2, out2, _ = r.run(c2)
        return (rc0 == 0 and "no ratchet at %s (before %s)" % (c0, c1) in out0
                and rc2 == 1 and "deleted" in out2)
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


def sc_rev_error(m):
    def syntax(r):
        rc, out, err = r.run(r.commit())
        return rc == 3 and out == "" and "SyntaxError" in err
    def returns_2(r):
        rc, out, err = r.run(r.commit())
        return rc == 3 and "returned 2" in err
    def bad_rev(r):
        r.commit()
        return r.run("no-such-rev")[0] == 3
    return (_rev(m, syntax, src=_src() + "\nthis is not python(\n")
            and _rev(m, returns_2, src=_src() + "\ndef main(argv):\n    return 2\n")
            and _rev(m, bad_rev))


def sc_rev_symlink(m):  # a tracked symlink to a file holding a mention: both modes report the same lines
    def f(r):
        os.symlink("real.md", os.path.join(r.root, "link.md"))
        r.git("add", "link.md")
        rc, out, _ = r.run(r.commit())
        wt = mod.check(r.root, os.path.join(r.root, ALLOW_REL))
        return (rc == 1 and any("link.md:1" in l for l in wt) and out.splitlines() == wt)
    return _rev(m, f, files={"real.md": LINE + "\n"})


def sc_rev_interface(m):  # <sha>'s module lacks `tracked_files`
    src = _src_with("def tracked_files(repo_root):", "def tracked_files_renamed(repo_root):")
    def f(r):
        rc, out, err = r.run(r.commit())
        return rc == 3 and "tracked_files" in err
    return _rev(m, f, src=src)


def _before_and_after(r):  # c0 predates the ratchet, c1 adds it and is origin/main; returns (c0, c1)
    c0 = r.commit("before")
    r.add_ratchet()
    c1 = r.commit("adds the ratchet")
    r.git("update-ref", "refs/remotes/origin/main", c1)
    return c0, c1


def sc_rev_where(m):  # from a worktree subdirectory and from a bare clone: the verdict of the worktree root
    def f(r):
        c0, c1 = _before_and_after(r)
        sub, bare = os.path.join(r.root, "d"), r.sb.path("bare.git")
        os.makedirs(sub)
        r.sb.run(["git", "clone", "-q", "--bare", r.root, bare], r.sb.root, repo=False)
        r.sb.git(bare, "update-ref", "refs/remotes/origin/main", c1)
        return all(r.run(rev)[0] == rc and len({r.run(rev, cwd=w)[:2] for w in (r.root, sub, bare)}) == 1
                   for rev, rc in ((c0, 0), (c1, 1)))
    return _rev(m, f, files={"a.md": LINE + "\n"}, ratchet=False)


def sc_rev_attributes(m):  # no attribute setup of the pushing repository reaches the checkout
    def f(r):
        sha, enc, attrs = r.commit(), "*.md working-tree-encoding=UTF-16LE\n", os.path.join(r.sb.home, "attrs")
        cfg = {"GIT_CONFIG_GLOBAL": os.path.join(r.sb.home, "gitconfig")}  # the one global file git reads in the sandbox
        want = r.run(sha)[:2]
        groups = ([(os.path.join(r.root, ".gitattributes"), enc)],  # untracked, at the worktree root
                  [(os.path.join(r.root, ".git", "info", "attributes"), enc)],
                  [(cfg["GIT_CONFIG_GLOBAL"], "[core]\n\tattributesFile = %s\n" % attrs), (attrs, enc)])
        for group in groups:
            for path, text in group:
                with open(path, "w") as fh:
                    fh.write(text)
            same = r.run(sha, env=cfg)[:2] == want
            for path, _ in group:
                os.remove(path)
            if not same:
                return False
        return want[0] == 1
    return _rev(m, f, files={"a.md": LINE + "\n"})


def sc_rev_replace(m):  # a replace ref on the commit changes neither its paths nor its ancestry
    def f(r):
        clean = r.commit("clean")
        r.put("a.md", LINE + "\n")
        bad = r.commit("mention")
        r.git("replace", bad, clean)
        return r.run(bad)[0] == 1
    return _rev(m, f)


def sc_rev_showsig(m):  # log.showSignature=true: gpg's lines do not stand in for the commit id
    def f(r):
        gpg = r.sb.path("fake-gpg")
        iso.Sandbox.write_exe(gpg, "#!/bin/sh\ncat >/dev/null\necho 'gpg: Good signature from fake' >&2\n"
                              "echo '[GNUPG:] GOODSIG 0123456789ABCDEF fake'\n"
                              "echo '[GNUPG:] VALIDSIG 0123456789ABCDEF 2026-01-01 1 0 4 0 1 8 00 0123456789ABCDEF'\n")
        r.git("config", "gpg.program", gpg)
        r.git("config", "log.showSignature", "true")
        c0 = r.commit("before")
        r.add_ratchet()
        r.commit("adds the ratchet")
        raw = r.git("cat-file", "commit", "HEAD")
        head, _, msg = raw.partition("\n\n")
        signed = head + "\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n fake\n -----END PGP SIGNATURE-----\n\n" + msg + "\n"
        c1 = r.git("hash-object", "-t", "commit", "-w", "--stdin", input=signed)
        r.git("update-ref", "refs/remotes/origin/main", c1)
        if "gpg: Good signature" not in r.git("log", "-1", "--show-signature", "--format=%H", c1):
            return False  # the fixture does not show a signature
        rc, out, _ = r.run(c0)
        return rc == 0 and "(before %s)" % c1 in out
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


def sc_rev_pathspec_env(m):  # pathspec-magic variables in the caller's environment change nothing
    def f(r):
        c0, _ = _before_and_after(r)
        return all(r.run(c0, env={v: "1"})[0] == 0 for v in mod.PATHSPEC_VARS)
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


def sc_rev_cwd_gone(m):  # the cwd was removed: exit 3, not a traceback read as a finding
    old, gone, err = os.getcwd(), tempfile.mkdtemp(), io.StringIO()
    os.chdir(gone)
    os.rmdir(gone)
    try:
        with contextlib.redirect_stderr(err):
            return m.run_rev("HEAD") == 3 and "error:" in err.getvalue()
    finally:
        os.chdir(old)


def sc_rev_signals(m):  # SIGTERM / SIGHUP while <sha>'s code runs: the temp dir is removed
    src = _src() + "\ndef main(argv):\n    import time\n    time.sleep(60)\n"
    def f(r):
        r.add_ratchet(src)
        sha, tmpd = r.commit(), r.sb.path("tmp")
        os.makedirs(tmpd)
        for sig in (signal.SIGTERM, signal.SIGHUP):
            p = subprocess.Popen(["python3", "-I", "-", "--rev", sha], cwd=r.root, env=dict(r.sb.env, TMPDIR=tmpd),
                                 stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            p.stdin.write(_text(m).encode())
            p.stdin.close()
            for _ in range(600):
                if any(os.path.exists(os.path.join(tmpd, d, "tree", mod.RATCHET_REL)) for d in os.listdir(tmpd)):
                    break
                time.sleep(0.05)
            p.send_signal(sig)
            p.wait(timeout=60)
            if os.listdir(tmpd):
                return False
        return True
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


REV_SCENARIOS = {
    "rev_tree": sc_rev_tree, "rev_classifier": sc_rev_classifier, "rev_selffiles": sc_rev_selffiles,
    "rev_no_ratchet": sc_rev_no_ratchet, "rev_error": sc_rev_error, "rev_symlink": sc_rev_symlink,
    "rev_interface": sc_rev_interface, "rev_where": sc_rev_where, "rev_attributes": sc_rev_attributes,
    "rev_replace": sc_rev_replace, "rev_showsig": sc_rev_showsig, "rev_pathspec_env": sc_rev_pathspec_env,
    "rev_cwd_gone": sc_rev_cwd_gone, "rev_signals": sc_rev_signals,
}
SCENARIOS.update(REV_SCENARIOS)
# (mutant name, ((source text, replacement), ...), scenarios that must go red)
NEWHIT = "(path, ln) not in text_at"
MUTANTS = [
    ("class: any class", (('ADD_CLASSES = ("T", "D")', 'ADD_CLASSES = ("T", "D", "S", "E", "C", "N")'),), ["class_s"]),
    ("class: substring membership", (('ADD_CLASSES = ("T", "D")', 'ADD_CLASSES = "TD"'),), ["class_substr", "rl_class_substr"]),
    ("slot: any slot", (("if not SLOT.match(slot):", "if False:"),), ["slot_dash"]),
    # the new-hit position check is the only gate for denied / in-range; the lookup that follows needs a
    # default, else the mutant dies by KeyError instead of by the scenario
    ("new-hit position not required", ((NEWHIT, "False"), ("text_at[(path, ln)]", "text_at.get((path, ln), LINE_)")),
     ["not_denied", "range"]),
    ("duplicate named line ignored", (("if (path, ln) in named:", "if False:"),), ["dup_named"]),
    ("atomic: writes despite errors", (("    if errs:\n        return errs, []\n    write_allowlist(allowlist_path, _comments(allowlist_path), [f for _, f in rows] + added)",
                                         "    if False:\n        return errs, []\n    write_allowlist(allowlist_path, _comments(allowlist_path), [f for _, f in rows] + added)"),), ["atomic"]),
    ("relabel class: any class", (("or f[0] not in ADD_CLASSES ", ""),), ["rl_class_s"]),
    ("relabel slot: any slot", (("or not SLOT.match(f[1]) ", ""),), ["rl_slot_dash", "rl_slot_empty"]),
    ("relabel row match: text ignored", (("r[3] == normalise(text) and ", ""),), ["rl_no_row"]),
    ("relabel row match: class ignored", ((" and r[0] in LIGHT", ""),), ["rl_already", "rl_t_to_d"]),
    ("relabel denied-now not required", (("if text is None or not denied(text):", "if text is None:"),), ["rl_not_denied"]),
    ("relabel atomic: writes despite errors", (("    if errs:\n        return errs, []\n    write_allowlist(allowlist_path, _comments(allowlist_path), [r for _, r in rows])",
                                                "    if False:\n        return errs, []\n    write_allowlist(allowlist_path, _comments(allowlist_path), [r for _, r in rows])"),), ["rl_atomic"]),
    ("base scope: base-denied lines accepted", (("if was_denied(_line_of(repo_root, path, ln)):", "if False:"),), ["base_denies", "base_raw_line"]),
    ("base scope: normalised text judged, not the raw line", (("was_denied(_line_of(repo_root, path, ln))", "was_denied(key[1])"),), ["base_raw_line"]),
    ("normalised text need not be denied now", (("if not denied(key[1]):", "if False:"),), ["norm_not_denied"]),
    ("base presence not required", (("if at_base[path] is None or not at_base[path][key[1]] - existing[key] - used[key] > 0:", "if False:"),), ["not_at_base", "new_file", "base_count"]),
    ("base presence: earlier rows of the batch not subtracted", (("- existing[key] - used[key] > 0", "- existing[key] > 0"),), ["base_used"]),
    ("base presence: not count-based", (("- existing[key] - used[key] > 0", "> 0"),), ["base_count"]),
    ("line_no parsed by isdigit", (("    try:\n        n = int(s)\n    except ValueError:\n        return None\n    return n if n >= 1 else None",
                                    "    n = int(s) if s.isdigit() else None\n    return n if n is None or n >= 1 else None"),), ["ln_garbage", "rl_ln_garbage"]),
    ("line_no >= 1 not required", (("return n if n >= 1 else None", "return n"), ("    if ln < 1:\n        return None\n", "")), ["rl_line0"]),
    ("base unreadable: accepted as 'denies nothing'", (("was_denied = base_denied(repo_root, base)", "was_denied = lambda t: False"),
                                                      ("at_base[path] = _base_texts(repo_root, base, path)", "at_base[path] = collections.Counter({key[1]: 9})")), ["base_unreadable"]),
    ("--add-new default base is HEAD, not origin/main", (('spec_rows, base="origin/main"):', 'spec_rows, base="HEAD"):'),), ["cli_default_base"]),
    ("--add-new does not print the base sha", (('            print("base: origin/main = %s" % _git(["rev-parse", "origin/main"], root).decode().strip())', "            pass"),), ["cli_default_base"]),
    ("--rev: files read from disk, not <sha>'s tree", (("lambda _p: tdir", "lambda _p: os.getcwd()"),), ["rev_tree"]),
    ("--rev: running module's denied set in <sha>'s namespace", (('        ns["tracked_files"] = lambda _root: paths\n', '        ns["tracked_files"] = lambda _root: paths\n        ns["denied"] = denied\n'),), ["rev_classifier"]),
    ("--rev: running module's malformed set in <sha>'s namespace", (('        ns["tracked_files"] = lambda _root: paths\n', '        ns["tracked_files"] = lambda _root: paths\n        ns["malformed"] = malformed\n'),), ["rev_classifier"]),
    ("--rev: allowlist path of the running copy", (('        ns["tracked_files"] = lambda _root: paths\n', '        ns["tracked_files"] = lambda _root: paths\n        ns["DEFAULT_ALLOWLIST"] = DEFAULT_ALLOWLIST\n'),), ["rev_classifier"]),
    ("--rev: running module's SELF_FILES set in <sha>'s namespace", (('        ns["tracked_files"] = lambda _root: paths\n', '        ns["tracked_files"] = lambda _root: paths\n        ns["SELF_FILES"] = SELF_FILES\n'),), ["rev_selffiles"]),
    ("--rev: absent ratchet always exit 0", (("if ancestry == 1:", "if True:"),), ["rev_no_ratchet"]),
    ("--rev: absent ratchet always exit 1", (("if ancestry == 1:", "if False:"), ("if ancestry == 0:", "if True:")), ["rev_no_ratchet"]),
    ("--rev: exception from <sha>'s code propagates", (("except (Exception, SystemExit) as e:", "except KeyboardInterrupt as e:"),), ["rev_error", "rev_cwd_gone"]),
    ("--rev: ls-tree of the ratchet relative to the cwd", (('["ls-tree", "--full-tree", sha, "--", RATCHET_REL]', '["ls-tree", sha, "--", RATCHET_REL]'),), ["rev_where"]),
    ("--rev: path list relative to the cwd", (('"--name-only", "--full-tree", sha]', '"--name-only", sha]'),), ["rev_where"]),
    ("--rev: log pathspec relative to the cwd", (('":(top)" + RATCHET_REL', "RATCHET_REL"),), ["rev_where"]),
    ("--rev: checkout in the cwd's work tree", (('"--work-tree=" + tdir, ', ""),), ["rev_attributes", "rev_where"]),
    ("--rev: checkout with the repository's own git dir", (("GIT_DIR=gdir,", "GIT_DIR=common,"),), ["rev_attributes"]),
    ("--rev: the user's global attributes file applies", (('"-c", "core.attributesFile=/dev/null", ', ""),), ["rev_attributes"]),
    ("--rev: replace refs followed", (('dict(git_env() if env is None else env, GIT_NO_REPLACE_OBJECTS="1")', "dict(git_env() if env is None else env)"),), ["rev_replace"]),
    ("--rev: gpg lines read as the commit id", (('"log", "--no-show-signature", ', '"log", '),), ["rev_showsig"]),
    ("--rev: pathspec variables inherited", (("if k not in _LOCAL_ENV and k not in PATHSPEC_VARS}", "if k not in _LOCAL_ENV}"),), ["rev_pathspec_env"]),
    ("--rev: no signal handlers", (("old[sig] = signal.signal(sig, _on_signal)", "old[sig] = signal.getsignal(sig)"),), ["rev_signals"]),
    ("--rev: no SIGHUP handler", (("(signal.SIGTERM, signal.SIGHUP):\n            old[sig]", "(signal.SIGTERM,):\n            old[sig]"),), ["rev_signals"]),
    ("--rev: any return value passed through", (("if type(rv) is int and rv in (0, 1):", "if type(rv) is int:"),), ["rev_error"]),
    ("--rev: checkout without symlinks", (('"-c", "core.attributesFile=/dev/null", "checkout-index"', '"-c", "core.symlinks=false", "checkout-index"'),), ["rev_symlink"]),
    ("--rev: a missing interface name is 'no ratchet'", (("if missing:", "if missing:\n            return 0"),), ["rev_interface"]),
]


def mutated_source(pairs):
    """The ratchet's source with each (old, new) pair applied; each old text occurs exactly once."""
    src = _src()
    for o, n in pairs:
        assert src.count(o) == 1, o
        src = src.replace(o, n)
    return src


def mutant_module(pairs):
    src = mutated_source(pairs)
    m = types.ModuleType("ecs_ratchet_mutant")
    m.__file__ = SRC
    m.SRC_TEXT = src  # what a `--rev` run of this mutant feeds the child on stdin
    m.LINE_ = LINE
    exec(compile(src, SRC, "exec"), m.__dict__)
    return m


def passes(fn, m):
    try:
        return bool(fn(m))
    except Exception:
        return False


class AddNew(unittest.TestCase):
    def test_scenarios_hold(self):
        for name, fn in SCENARIOS.items():
            with self.subTest(scenario=name):
                self.assertTrue(fn(mod))

    def test_mutants_are_caught(self):
        for name, old, must_fail in MUTANTS:
            m = mutant_module(old)
            for sc in must_fail:
                with self.subTest(mutant=name, scenario=sc):
                    self.assertFalse(passes(SCENARIOS[sc], m))

    def test_inserted_in_sorted_position(self):
        h = AddNewHarness(mod, {"a.md": LINE + "\n", "b.md": LINE + "\n"}, ["N\t-\tb.md\t" + LINE])
        self.addCleanup(h.close)
        errs, _ = h.add("D\t#11-x\ta.md\t1")
        self.assertEqual(errs, [])
        self.assertEqual(mod.check(h.root, h.al), [])

    def test_cli_mutually_exclusive_and_usage(self):
        self.assertEqual(mod.main(["--add-new"]), 2)
        self.assertEqual(mod.main(["--add-new", "x", "--prune"]), 2)
        self.assertEqual(mod.main(["--prune", "--add-new", "x"]), 2)
        self.assertEqual(mod.main(["--add-new", "x", "--base", "HEAD"]), 2)  # the base is not choosable from the CLI
        self.assertEqual(mod.main(["--prune", "--base", "HEAD"]), 2)
        self.assertEqual(mod.main(["--relabel"]), 2)
        self.assertEqual(mod.main(["--relabel", "x", "--prune"]), 2)
        self.assertEqual(mod.main(["--add-new", "x", "--relabel", "y"]), 2)
        self.assertEqual(mod.main(["--relabel", "x", "--base", "HEAD"]), 2)

    def test_rev_combines_with_no_other_flag(self):
        for argv in (["--rev"], ["--rev", "x", "--prune"], ["--prune", "--rev", "x"], ["--rev", "x", "--add-new", "y"],
                     ["--add-new", "x", "--rev", "y"], ["--rev", "--prune"], ["--rev", "-x"]):
            with self.subTest(argv=argv), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(mod.main(argv), 2)

    def test_rev_interface_pinned(self):  # what `--rev` needs of <sha>'s module: a rename is red here first
        self.assertEqual(tuple(mod.INTERFACE), ("main", "repo_root_of", "tracked_files", "DEFAULT_ALLOWLIST"))
        for name in mod.INTERFACE:
            with self.subTest(name=name):
                self.assertTrue(hasattr(mod, name))
        self.assertTrue(all(callable(getattr(mod, n)) for n in mod.INTERFACE if n != "DEFAULT_ALLOWLIST"))

    def test_rev_removes_its_temp_dir_on_every_exit(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        for src in (None, _src() + "\nthis is not python(\n", _src() + "\ndef main(argv):\n    return 2\n"):
            r = RevRepo(mod, files={"a.md": "ok\n"}, src=src)
            self.addCleanup(r.close)
            r.run(r.commit(), env={"TMPDIR": scratch.name})
            self.assertEqual(os.listdir(scratch.name), [])


if __name__ == "__main__":
    unittest.main()
