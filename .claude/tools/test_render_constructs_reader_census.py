"""Tests for render_constructs_reader_census.py (runs in the `tools` job): the census controls and mutants of
docs/plans/2026-12-render-constructs-bx0-census-ratchet.md, sections 4.2 and 4.5. The scratch repositories and the
fixture skeleton are those of test_render_constructs_ratchet.py.
"""
import collections
import contextlib
import importlib.util
import io
import os
import re
import shutil
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name):
    spec = importlib.util.spec_from_file_location(name + "_for_census_tests", os.path.join(HERE, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


census = load("render_constructs_reader_census")
base = load("test_render_constructs_ratchet")
_REPO_AN = []


def repo_analysis():
    if not _REPO_AN:
        _REPO_AN.append(census.ratchet.Analysis(base.REPO))
    return _REPO_AN[0]


TSV = os.path.join(base.REPO, census.CENSUS_DEFAULT_OUT)
HIT_TEST = "crates/layout/elidex-layout/src/hit_test.rs"
# K1b and K6 removed three physical tree reads. Keep them out of both consumers.
RETIRED_POSITIONED_READS = (
    ("crates/layout/elidex-layout-block/src/paint_order.rs", "for child in dom.children_iter(entity) {"),
    ("crates/core/elidex-render/src/builder/walk.rs", "layer6.sort_by(|&a, &b| ctx.dom.tree_order_cmp(a, b));"),
    (HIT_TEST, "layer6.sort_by(|&a, &b| dom.tree_order_cmp(a, b));"),
)
# The eight remaining lines added in section 1.4, keyed by path and masked text so they can move.
WIDENING = (
    ("crates/css/elidex-style/src/walk/traversal.rs", "match visit.dom_mut().slot_expansion(entity) {"),
    ("crates/css/elidex-style/src/walk/traversal.rs", "if let Some(root) = dom.get_shadow_root(entity) {"),
    ("crates/shell/elidex-shell/src/animation.rs", "if let Some(slot) = dom.current_assigned_slot(entity, false) {"),
    ("crates/shell/elidex-shell/src/animation.rs", "Some(dom.shadow_host(parent).unwrap_or(parent))"),
    ("crates/shell/elidex-shell/src/animation/frame.rs", "1 + dom.index_in_parent(entity).unwrap_or_default()"),
    ("crates/shell/elidex-shell/src/animation/frame.rs", "if dom.node_document(record.target) == Some(document) && dom.is_connected(record.target) {"),
    ("crates/shell/elidex-shell/src/content/iframe/lifecycle.rs", "pipeline.dom.for_each_uncapped_shadow_inclusive("),
    ("crates/shell/elidex-shell/src/content/scroll.rs", "if let Some(entity) = dom.find_by_id(root, fragment) {"),
)
CENSUS_FX = "crates/layout/x/src/hit_test.rs"


def census_fx(case, files, m=census):
    d = case.repo(base.skeleton(files))
    rows, known = m.census_rows(m.ratchet.Analysis(d))
    return rows, known


def c_census_fixture(case, m=census):
    code = ("fn prod(dom: &D, e: Entity) {\n    let a = dom.get_parent(e);\n    let b = dom\n        .\ncomposed_children(e);\n"
            "    // dom.get_parent(e) in a comment\n    let s = \"dom.children_iter(e)\";\n    dom.tree_order_cmp(a, b);\n}\n"
            "pub fn composed_children_flat(dom: &D, e: Entity) -> Vec<Entity> { dom.composed_children(e) }\n"
            "#[cfg(test)]\nmod tests {\n    fn t(dom: &D, e: Entity) { dom.get_parent(e); dom.children(e); }\n}\n"
            "fn after(dom: &D, e: Entity) { dom.get_first_child(e); }\n"
            "fn reached(dom: &D, e: Entity) { dom.parent_of_reached_child(e); }\n")
    rows, _ = census_fx(case, {CENSUS_FX: code}, m)
    # the call split over lines 3-5 is one row on its token's line (5); the comment (6) and the string (7) are no rows; line
    # 10 holds the helper's definition and a call in its body; the test module (11-14) is no row
    got = [(r[1], r[2], r[3], r[4], r[5], r[6]) for r in rows]
    base.chk(got == [(2, "get_parent", "parent", "x", "hit", "-"),
                     (5, "composed_children", "child", "x", "hit", "five-helper"),
                     (8, "tree_order_cmp", "order", "x", "hit", "-"),
                     (10, "composed_children_flat,composed_children", "child", "x", "hit", "five-helper"),
                     (15, "get_first_child", "child", "x", "hit", "-"),
                     (16, "parent_of_reached_child", "parent", "x", "hit", "-")], got)
    # a fn definition alone is a row with class `-`
    rows, _ = census_fx(case, {base.LX: "pub fn composed_children_flat(dom: &D) {}\nfn g(dom: &D) { dom.get_parent(e); }\n"}, m)
    base.chk([(r[1], r[6]) for r in rows] == [(1, "-"), (2, "-")], rows)
    # the families and crates
    files = {"crates/css/y/src/lib.rs": "fn f() { dom.get_parent(e); }\n", "crates/dom/elidex-a11y/src/lib.rs": "fn f() { dom.get_parent(e); }\n",
             "crates/core/elidex-render/src/lib.rs": "fn f() { dom.get_parent(e); }\n", "crates/shell/elidex-shell/src/lib.rs": "fn f() { dom.get_parent(e); }\n",
             base.LX: "fn f() { dom.get_parent(e); }\n"}
    rows, _ = census_fx(case, files, m)
    # the css fixture crate is not `elidex-style`: crates/css/y is outside the census paths
    base.chk(sorted((r[0], r[5]) for r in rows) == sorted([("crates/dom/elidex-a11y/src/lib.rs", "a11y"), ("crates/core/elidex-render/src/lib.rs", "paint"),
                                                           ("crates/shell/elidex-shell/src/lib.rs", "shell"), (base.LX, "layout")]), rows)


def c_census_repo(case, m=census, an=None):
    an = an or repo_analysis()
    rows, known = m.census_rows(an)
    by_key = {}
    for path, line, names, text, _ in m.reader_census_lines(an):
        by_key.setdefault((path, text), []).append(line)
    base.chk(len(rows) > 0 and len({(r[0], r[1]) for r in rows}) == len(rows), "rows are one per line")
    # the 10 remaining known members (#1062 took some; the painter takes the columns' axis from their container, not
    # from a walk up the tree), the 3 accessibility lines and the 5 hit-result consumers: each once
    for cls, path, text in m.KNOWN_MEMBERS:
        base.chk(len(by_key.get((path, text), [])) == 1, "known member %s %s %r: %r" % (cls, path, text, by_key.get((path, text))))
    classes = collections.Counter(c for c, _, _ in m.KNOWN_MEMBERS)
    base.chk([classes[c] for c in ("raw-child", "is-root", "membership-walk")] == [1, 6, 3], classes)
    base.chk(classes["accessibility"] == 3 and classes["hit-result-consumer"] == 5, classes)
    base.chk(sum(known.values()) == len(m.KNOWN_MEMBERS), known)
    for path, text in RETIRED_POSITIONED_READS:
        base.chk((path, text) not in by_key, "retired positioned read %s %r" % (path, text))
    table_helpers = "crates/layout/elidex-layout-table/src/helpers.rs"
    base.chk(not any(p == table_helpers and ("dom.get_first_child(" in text or "dom.get_next_sibling(" in text)
                     for p, text in by_key), "column groups must use flattened children")
    for name in ("fragment.rs", "structure.rs"):
        path = "crates/layout/elidex-layout-table/src/" + name
        base.chk(not any(p == path and ("dom.get_parent(ri.entity)" in t or "dom.get_parent(rows[" in t)
                         for p, t in by_key), "row membership regressed to a physical parent in " + path)
    # the eight remaining widening lines of section 1.4
    for path, text in WIDENING:
        base.chk(len(by_key.get((path, text), [])) == 1, "widening line %s %r: %r" % (path, text, by_key.get((path, text))))
    # The direct box parent for perspective, followed by the containing-block walk.
    for path in m.CENSUS_FILES:
        shared = [(r[2], r[3], r[5]) for r in rows if r[0] == path]
        base.chk(shared == [("parent_of_reached_child", "parent", "layout"),
                            ("current_assigned_slot", "parent", "layout"), ("get_parent", "parent", "layout"),
                            ("shadow_host", "parent", "layout"), ("get_parent", "parent", "layout")], shared)
    # no line of a `#[cfg(test)]` item: hit_test.rs's test module is the named case
    ht = an.srcs[HIT_TEST]
    opens = [ht.line_of(a["start"]) for a in ht.attrs if ht.cfg_is_test(a["body"])]
    base.chk(opens, "hit_test.rs has no #[cfg(test)] item")
    base.chk([r for r in rows if r[0] == HIT_TEST and r[1] >= min(opens)] == [], "a line of hit_test.rs's test module is in the census")
    for r in rows:
        s = an.srcs[r[0]]
        base.chk(r[0] not in an.test_files and not s.in_test(s.nl[r[1] - 2] + 1 if r[1] > 1 else 0), r)
    base.chk({r[3] for r in rows} <= {"child", "parent", "order"}, {r[3] for r in rows})
    base.chk({r[5] for r in rows} <= set(m.CENSUS_FAMILIES), {r[5] for r in rows})


def c_census_tsv(case):
    with open(TSV, encoding="utf-8") as f:
        lines = f.read().splitlines()
    head = [l for l in lines if l.startswith("#")]
    body = [l for l in lines if not l.startswith("#")]
    base.chk(any(re.fullmatch(r"# measured at: [0-9a-f]{40}( .*)?", l) for l in head), "the header carries no head sha")
    base.chk(body[0].split("\t") == list(census.CENSUS_COLUMNS), body[0])
    rows = [l.split("\t") for l in body[1:]]
    base.chk(rows and all(len(r) == 7 for r in rows), "a row has not seven columns")
    n = int(re.search(r"# counts: (\d+) production lines in (\d+) files", "\n".join(head)).group(1))
    base.chk(n == len(rows), (n, len(rows)))
    base.chk(len({(r[0], r[1]) for r in rows}) == len(rows), "a (path, line) repeats")
    base.chk({r[3] for r in rows} <= {"child", "parent", "order"} and {r[5] for r in rows} <= set(census.CENSUS_FAMILIES), "an unknown direction or family")
    # The pinned TSV predates #1062. Only the live census loses the block root check.
    known = collections.Counter(r[6] for r in rows)
    base.chk(known["raw-child"] == 6 and known["is-root"] == 7 and known["membership-walk"] == 5 and known["accessibility"] == 3
             and known["hit-result-consumer"] == 5, known)
    base.chk(not [r for r in rows if r[0] == HIT_TEST and int(r[1]) >= 277], "a line of hit_test.rs's test module is in the TSV")
    tracked = set(census.ratchet.git_tracked(base.REPO))
    # BF-1 removed this file after the pinned measurement. Check the exact
    # retired rows even in a shallow checkout without the measurement commit.
    retired = "crates/layout/elidex-layout/src/layout/anonymous_table.rs"
    missing = [tuple(r) for r in rows if r[0] not in tracked]
    expected = [(retired, line, accessor, "child", "elidex-layout", "layout", "five-helper")
                for line, accessor in (("44", "composed_children_flat"), ("62", "composed_children_flat"),
                                       ("84", "composed_children_flat"), ("104", "composed_children"),
                                       ("113", "composed_children_flat"))]
    base.chk(missing == expected, ("unexpected untracked census rows", missing))


def c_census_cli(case):
    d = case.repo(base.skeleton({base.LX: "fn f(dom: &D) { dom.get_parent(e); }\n"}))
    out = os.path.join(tempfile.mkdtemp(prefix="rcr-out-"), "c.tsv")
    case.addCleanup(shutil.rmtree, os.path.dirname(out), True)
    o, e = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(o), contextlib.redirect_stderr(e):
        code = census.main(["--root", d, "--out", out])
    base.chk(code == 0, (code, e.getvalue()))
    with open(out, encoding="utf-8") as f:
        text = f.read()
    base.chk("\t".join(census.CENSUS_COLUMNS) in text and "%s\t2\tget_parent" % base.LX not in text and "%s\t1\tget_parent\tparent\tx\tlayout\t-" % base.LX in text, text)
    # the default output is under the root
    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
        base.chk(census.main(["--root", d]) == 0, "default output")
    base.chk(os.path.exists(os.path.join(d, census.CENSUS_DEFAULT_OUT)), "the default output is not under the root")
    # an unresolved `mod x;` is exit 2, here as in the ratchet
    d2 = case.repo(base.skeleton({base.LX: "mod missing;\n"}))
    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
        base.chk(census.main(["--root", d2, "--out", out]) == 2, "unresolved mod")


class Controls(base.Scratch):
    def test_C_census_fixture(self): c_census_fixture(self)
    def test_C_census_repo(self): c_census_repo(self)
    def test_C_census_tsv(self): c_census_tsv(self)
    def test_C_census_cli(self): c_census_cli(self)


class Mutants(base.Scratch):
    scan_error = census.ratchet.ScanError

    def test_M_census(self):
        """Mutants of the census: each turns its control red."""
        c_census_fixture(self)
        with mock.patch.object(census.ratchet.Src, "cfg_is_test", lambda self, body: False):
            self.red(c_census_fixture)
        with mock.patch.object(census.ratchet.Src, "cfg_is_test", lambda self, body: False):
            self.red(c_census_repo, an=census.ratchet.Analysis(base.REPO))
        # a census over the unmasked text counts the comment and the string
        with mock.patch.object(census.ratchet.lex, "mask", lambda text, spans: text):
            self.red(c_census_fixture)
        # dropping one accessor from the expression
        names = [n for n in census._PREFIXED if n != "get_parent"]
        with mock.patch.object(census, "READER_RE", re.compile(r"[.:]\s*(%s)\s*\(|(?<![A-Za-z0-9_])(%s)\s*\(" % ("|".join(names), "|".join(census._BARE_HELPERS)))):
            self.red(c_census_fixture)
            self.red(c_census_repo)
        # a known member whose text no longer matches is a red control, not a silent `-`
        moved = tuple((c, p, t + " ") for c, p, t in census.KNOWN_MEMBERS[:1]) + census.KNOWN_MEMBERS[1:]
        with mock.patch.object(census, "KNOWN_MEMBERS", moved):
            self.red(c_census_repo)
        # every direction by name: a different direction map is a red control
        with mock.patch.dict(census.READER_ACCESSORS, {"get_parent": "child"}):
            self.red(c_census_fixture)
        # the census paths: the `crates/css` of the ratchet instead of `elidex-style` adds rows
        with mock.patch.object(census, "CENSUS_PATHS", ("crates/css",) + census.CENSUS_PATHS[1:]):
            self.red(c_census_fixture)


if __name__ == "__main__":
    unittest.main()
