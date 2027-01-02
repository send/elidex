#!/usr/bin/env python3
"""The reader census of docs/plans/2026-12-render-constructs-bx0-census-ratchet.md, section 4.5: every production line
of the five rendering paths that calls the tree's navigation API, by direction. It uses the classifier of
render_constructs_ratchet.py (the masked token stream, the counting rule) and has no allowlist: it is a measurement
for BX-2, not a gate.

Usage: python3 .claude/tools/render_constructs_reader_census.py [--root DIR] [--out FILE]
Exit 0: written. Exit 2: unscanned, or a wrong command line.
"""
import collections
import importlib.util
import os
import posixpath
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def _load_ratchet():
    path = os.path.join(HERE, "render_constructs_ratchet.py")
    spec = importlib.util.spec_from_file_location("render_constructs_ratchet_under_census", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


ratchet = _load_ratchet()

CENSUS_PATHS = ("crates/css/elidex-style", "crates/layout", "crates/core/elidex-render", "crates/dom/elidex-a11y", "crates/shell")
# The way out of a box that layout, painting, hit testing and the DOM API share. It is part of these paths, though its
# crate is not.
CENSUS_FILES = ("crates/core/elidex-ecs/src/containing_box.rs",)
CHILD, PARENT, ORDER = "child", "parent", "order"
# accessor -> direction. The umbrella's expression (its section 5.3) and the names section 1.4 widens it by. Child
# direction: children, siblings, first / last child, composed / flat children, descendant walks, what a slot or a
# shadow root holds. Parent direction: parent, flat / assigned parent, host, ancestor and root walks, connectedness,
# index in parent. `tree_order_cmp` is a class of its own. Direction is by the accessor's name.
READER_ACCESSORS = {
    "children": CHILD, "children_iter": CHILD, "children_iter_rev": CHILD, "get_first_child": CHILD,
    "get_last_child": CHILD, "get_next_sibling": CHILD, "get_prev_sibling": CHILD, "first_element_child": CHILD,
    "last_element_child": CHILD, "next_element_sibling": CHILD, "prev_element_sibling": CHILD,
    "composed_children": CHILD, "composed_children_flat": CHILD, "compatibility_children": CHILD,
    "flatten_contents": CHILD, "traverse_descendants": CHILD,
    "walk_structural_children": CHILD, "next_exposed_sibling": CHILD, "prev_exposed_sibling": CHILD,
    "first_child_with_tag": CHILD, "for_each_shadow_inclusive_descendant": CHILD,
    "for_each_uncapped_shadow_inclusive": CHILD, "find_by_id": CHILD, "get_shadow_root": CHILD,
    "assigned_nodes": CHILD, "assigned_nodes_exclusive": CHILD, "slot_expansion": CHILD,
    "visit_flattened_slot": CHILD, "scoped_slot_members": CHILD,
    "get_parent": PARENT, "flat_tree_parent": PARENT, "parent_of_reached_child": PARENT, "is_ancestor": PARENT, "is_ancestor_or_self": PARENT,
    "is_child_of": PARENT, "find_tree_root": PARENT, "find_tree_root_composed": PARENT, "index_in_parent": PARENT,
    "is_connected": PARENT, "is_light_tree_ancestor_or_self": PARENT, "is_host_including_ancestor_or_self": PARENT,
    "shadow_host": PARENT, "current_assigned_slot": PARENT, "slot_for": PARENT, "prepare_flat_tree_parent": PARENT,
    "in_document_flat_tree": PARENT, "box_parent_of_reached_child": PARENT,
    "containing_nodes": PARENT, "nodes_inside_containing_box": PARENT,
    "tree_order_cmp": ORDER,
}
CHECKED_CHILDREN_DIRECTION = CHILD  # `checked_[a-z_]*children`
# The umbrella's expression takes these names after `.` or `:`, and the three helpers bare.
_BARE_HELPERS = ("composed_children_flat", "compatibility_children", "flatten_contents")
_PREFIXED = sorted((n for n in READER_ACCESSORS if n not in _BARE_HELPERS), key=len, reverse=True)
READER_RE = re.compile(r"[.:]\s*(%s|checked_[a-z_]*children)\s*\(|(?<![A-Za-z0-9_])(%s)\s*\(" % (
    "|".join(_PREFIXED), "|".join(_BARE_HELPERS)))


def reader_direction(name):
    return READER_ACCESSORS.get(name, CHECKED_CHILDREN_DIRECTION)


# The umbrella's known members (its section 5.3, read for BX-0 at 2271f123, each by its code and its enclosing
# function) and the readers of two further classes, keyed by (path, the line's text with comments masked and
# whitespace collapsed), not by line number, so the class survives a moved line and a rewritten line loses it
# loudly (the census control finds each entry exactly once). Class names: raw-child, is-root, membership-walk
# (umbrella: "membership / ancestor walks"), accessibility, hit-result-consumer. `five-helper` is by accessor name
# (below), not listed here.
_HELPERS = "crates/layout/elidex-layout-block/src/"
KNOWN_MEMBERS = (
    # Stream ordinary children. On hosts and assigned slots recover generated siblings only until BX-3.
    ("raw-child", _HELPERS + "positioned/mod.rs", "let mut physical = dom.children_iter(parent);"),
    ("is-root", "crates/layout/elidex-layout-flex/src/lib.rs", "let is_root = dom.get_parent(entity).is_none();"),
    ("is-root", "crates/layout/elidex-layout-grid/src/lib.rs", "let is_root = dom.get_parent(entity).is_none();"),
    ("is-root", "crates/layout/elidex-layout-multicol/src/lib.rs", "let is_root = dom.get_parent(entity).is_none();"),
    ("is-root", "crates/layout/elidex-layout-table/src/lib.rs", "&& (dom.get_parent(entity).is_none()"),
    ("is-root", "crates/core/elidex-render/src/builder/walk.rs", "|| ctx.dom.get_parent(entity).is_none();"),
    ("is-root", "crates/layout/elidex-layout/src/hit_test.rs", "|| dom.get_parent(entity).is_none();"),
    # BF-4 takes membership from the row grid. The two remaining box walks use the inverse of flattening.
    ("membership-walk", _HELPERS + "block/children/shift.rs", "let is_vertical = crate::helpers::box_parent_of_reached_child(dom, child)"),
    ("membership-walk", "crates/core/elidex-render/src/builder/paint/mod.rs", "current = elidex_layout_block::helpers::box_parent_of_reached_child(dom, current)?;"),
    ("membership-walk", "crates/dom/elidex-a11y/src/tree.rs", "let mut parent = dom.get_parent(entity);"),
    ("accessibility", "crates/dom/elidex-a11y/src/tree.rs", "for c in dom.composed_children(document) {"),
    ("accessibility", "crates/dom/elidex-a11y/src/tree.rs", "for c in dom.composed_children(entity) {"),
    ("accessibility", "crates/dom/elidex-a11y/src/names.rs", "let composed = dom.composed_children(entity);"),
    ("hit-result-consumer", "crates/shell/elidex-shell/src/app/hover.rs", "current = dom.get_parent(e);"),
    ("hit-result-consumer", "crates/shell/elidex-shell/src/content/scroll.rs", "std::iter::once(start).chain(elidex_form::BoxTree::containing_nodes(&page.dom, start))"),
    ("hit-result-consumer", "crates/shell/elidex-shell/src/app/events.rs", "current = dom.get_parent(e);"),
    ("hit-result-consumer", "crates/shell/elidex-shell/src/content/form_input.rs", "let mut current = dom.get_parent(entity);"),
    ("hit-result-consumer", "crates/shell/elidex-shell/src/content/form_input.rs", "current = dom.get_parent(e);"),
)
FIVE_HELPERS = ("composed_children", "composed_children_flat", "compatibility_children", "flatten_contents")
CENSUS_FAMILIES = ("layout", "paint", "hit", "style", "a11y", "shell")
CENSUS_COLUMNS = ("path", "line", "accessor", "direction", "crate", "family", "known_member")
CENSUS_DEFAULT_OUT = "docs/audits/2026-12-render-constructs-reader-census.tsv"
CENSUS_BASE = "2271f123"


def reader_census_lines(an):
    """[(path, line, [accessor, ...], text, definition)] for every production line of CENSUS_PATHS that holds a match,
    in file order. `text` is the line with comments and strings masked and whitespace collapsed; `definition` is true
    when every match on the line is the name of an `fn` being defined (a definition is not a read)."""
    out = []
    shared = [src for src in an.prod_files() if src.path in CENSUS_FILES]
    for src in [*an.prod_files(prefixes=CENSUS_PATHS), *shared]:
        by_line = collections.OrderedDict()
        lines = src.masked.split("\n")
        for m in READER_RE.finditer(src.masked):
            if src.in_test(m.start()):
                continue
            g = 1 if m.group(1) else 2
            ln = src.line_of(m.start(g))
            is_def = bool(re.search(r"\bfn\s+$", src.masked[max(0, m.start(g) - 12):m.start(g)]))
            names, defs = by_line.setdefault(ln, ([], []))
            names.append(m.group(g))
            defs.append(is_def)
        for ln, (names, defs) in by_line.items():
            out.append((src.path, ln, names, ratchet.collapse(lines[ln - 1]), all(defs)))
    return out


def census_family(an, path):
    crate = an.crate_name(path)
    if crate == "elidex-style":
        return "style"
    if crate == "elidex-a11y":
        return "a11y"
    if crate == "elidex-render":
        return "paint"
    if crate in ("elidex-shell", "elidex-navigation"):
        return "shell"
    if posixpath.basename(path) == "hit_test.rs":
        return "hit"
    if path.startswith("crates/layout/") or path in CENSUS_FILES:
        return "layout"
    raise ratchet.ScanError("%s: no family for crate %r (unscanned)" % (path, crate))


def census_rows(an):
    """The census, one row per production line: (path, line, accessor, direction, crate, family, known_member)."""
    known = collections.Counter()
    by_key = {(p, t): c for c, p, t in KNOWN_MEMBERS}
    rows = []
    for path, line, names, text, definition in reader_census_lines(an):
        directions = []
        for n in names:
            d = reader_direction(n)
            if d not in directions:
                directions.append(d)
        cls = by_key.get((path, text))
        if cls:
            known[(path, text)] += 1
        elif not definition and any(n in FIVE_HELPERS for n in names):
            cls = "five-helper"
        rows.append((path, line, ",".join(names), ",".join(directions), an.crate_name(path), census_family(an, path), cls or "-"))
    return rows, known


def census_header(root, rows):
    sha = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip() or "unknown"
    by_dir = collections.Counter()
    for r in rows:
        for d in r[3].split(","):
            by_dir[d] += 1
    return [
        "# Reader census for BX-2 (umbrella 5.3, BX-0 memo 4.5): every production line of the five rendering paths that",
        "# calls the tree's navigation API, child direction and parent direction, with `order` (tree_order_cmp) apart.",
        "# measured at: %s (git rev-parse HEAD of the root scanned; BX-2 re-runs the mode at its own base)" % sha,
        "# at the memo's base %s the memo counts 111 lines in 43 files; this mode drops its 3 comment-only lines" % CENSUS_BASE,
        "# command: python3 .claude/tools/render_constructs_reader_census.py",
        "# population: %s" % " ".join(CENSUS_PATHS + CENSUS_FILES),
        "# counts: %d production lines in %d files; by direction (accessor matches) child %d, parent %d, order %d" % (
            len(rows), len({r[0] for r in rows}), by_dir[CHILD], by_dir[PARENT], by_dir[ORDER]),
        "# a row is a measurement, not a verdict: BX-2's memo judges 'moves onto the entry' against 'stays DOM-keyed'.",
        "# known_member: raw-child, is-root, membership-walk, accessibility, hit-result-consumer (umbrella 5.3 and the",
        "# memo's reading of its hit-result and accessibility bullets), five-helper (by accessor name), or - (none).",
        "# This file is not ratcheted.",
        "\t".join(CENSUS_COLUMNS),
    ]


def run_reader_census(root, out_path):
    an = ratchet.Analysis(root)
    rows, _ = census_rows(an)
    text = "\n".join(census_header(root, rows) + ["\t".join(str(c) for c in r) for r in rows]) + "\n"
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(text)
    return rows


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    opts = {"--root": ratchet.DEFAULT_ROOT, "--out": None}
    while argv:
        a = argv.pop(0)
        if a not in opts or not argv:
            print("usage: render_constructs_reader_census.py [--root DIR] [--out FILE]", file=sys.stderr)
            return 2
        opts[a] = argv.pop(0)
    out = opts["--out"] or os.path.join(opts["--root"], CENSUS_DEFAULT_OUT)
    try:
        rows = run_reader_census(opts["--root"], out)
    except ratchet.ScanError as e:
        print("render_constructs_reader_census: %s" % e, file=sys.stderr)
        return 2
    print("render_constructs_reader_census: %d production lines in %d files -> %s" % (
        len(rows), len({r[0] for r in rows}), out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
