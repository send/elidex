#!/usr/bin/env python3
"""Shrink-only ratchet for the render phase's tree writes and the marker reads (CI `tools` job).

Plan of record: docs/plans/2026-12-render-constructs-bx0-census-ratchet.md (section 4.1), under the umbrella
docs/plans/2026-12-render-constructs-out-of-dom-tree.md. The allowlist is `render-constructs-allowlist.tsv`:
header of `#` lines, then TAB-separated rows `section id kind path normalised_text`. It is edited by hand only to
delete rows, in the commit that deletes or rewrites the line; BX-3 and BX-4 empty it and BX-5 deletes it. There
is no command that appends a row. `FROZEN` below is the frozen set of IDs (W1-W15, E1-E5, K1-K8) with each ID's
rows and the slice that deletes it; it cannot grow (T-frozen pins it).

Population, by property, on the masked token stream (comments, strings and char literals blanked by
scripts/rust_lex.py, so a call that spans lines is one match):
  `produce`: in the five paths (PATHS), a production line of a writer call (`.verb(` for the 19 WRITER_VERBS), a
             creator call (CREATOR), a marker insert (an `insert` / `insert_one` whose argument list holds
             AnonymousTableMarker or PseudoElementMarker) or a content write (`insert` / `insert_one` naming
             `TextContent`, a typed TextContent binding or mutable borrow, `set_text_data(`, `replace_text_data(`).
  `read`:    in `crates/**/src/**`, every production occurrence of a marker type's name that is not its `struct`
             declaration, a `use` item or a `produce` marker match.
Limit: grouped marker aliases such as PseudoElementMarker::{self as P} escape the direct alias check.
Production excludes items gated on test or the dev-only fixtures feature, files reached only through such a
mod (transitively, resolving #[path]), and crate tests/ benches/ examples/. An all needs one test-only branch,
an any needs every branch to be test-only. File names decide nothing. An unresolved mod exits 2.

A row is keyed by (kind, path, text): the text is every line the call spans with whitespace runs collapsed, so a
moved line does not churn the allowlist and an edited line forces a row change. Exit 0 only when, in each
section, the live multiset equals the allowlist's, every ID is frozen and whole (rule 3: an ID's rows, as
(section, kind, text), equal FROZEN's), the five paths exist, the `#[ignore]` cell lint (L1-L3) is clean and the
name bans N1-N3 find nothing. Exit 1: findings. Exit 2: unscanned, not clean (a parse error, an unterminated
span, an unresolved `mod`, no or two cell tables, a malformed allowlist).

What it cannot see: a tree write inside a function, trait method or macro defined outside the five paths and
called from them under its own name (slot `#11-render-tree-write-through-out-of-path-callee`); a new caller of a
function that holds a frozen W / E row, or of a frozen reader; an `#[ignore]` naming BX-1 / BX-2 before BX-3 or
BX-4 lands; a revert that restores a deleted ID whole; a slot or plan receiver after it closes; a write through
`world_mut()` on `TreeRelation` (slot `#11-ecs-component-write-capability`). An alias, a function pointer and a
pasted macro name are banned (N1-N3) rather than unseen.

Usage: python3 .claude/tools/render_constructs_ratchet.py [--root DIR] [--allowlist FILE] [--umbrella FILE]
       python3 .claude/tools/render_constructs_ratchet.py --reader-census [--root DIR] [--census-out FILE]
       (the census is a measurement for BX-2, section 4.5 of the plan: it is not part of the ratchet and gates nothing)
"""
import bisect
import collections
import importlib.util
import os
import posixpath
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_ALLOWLIST = os.path.join(HERE, "render-constructs-allowlist.tsv")
UMBRELLA = "docs/plans/2026-12-render-constructs-out-of-dom-tree.md"
CELLS_DIR = "crates/shell/elidex-shell/src/render_constructs_cells/"
CELL_TABLE_HEADER = "| Cell | Setup | Required observable | Owner | Slice |"
RULING = 'the umbrella\'s "Exit criterion (ruling, adopted)" (section 0)'


def _load_lex():
    path = os.path.join(DEFAULT_ROOT, "scripts", "rust_lex.py")
    spec = importlib.util.spec_from_file_location("rust_lex_under_ratchet", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


lex = _load_lex()

PATHS = ("crates/layout", "crates/css", "crates/core/elidex-render", "crates/shell", "crates/dom/elidex-a11y")
WRITER_VERBS = (
    "append_child", "insert_before", "insert_children_before", "insert_fragment_children", "insert_fragment_phases",
    "remove_child", "remove_children_reversed", "replace_child", "replace_child_phases", "adopt", "destroy_entity",
    "despawn_subtree", "begin_detached_fragment", "finish_detached_fragment", "attach_shadow",
    "attach_shadow_with_init", "clone_subtree", "clone_node_shallow", "attach_template_contents",
)
MARKERS = ("PseudoElementMarker", "AnonymousTableMarker")
PLAN_NAMES = {"2026-09-inline-box-predicate": "IBP"}

_CREATOR_NAME = r"(?:create_(?:element|text|comment|document)|spawn_node)(?:_[a-z_]*)?"
WRITER_RE = re.compile(r"\.\s*(%s)\s*\(" % "|".join(WRITER_VERBS))
CREATOR_RE = re.compile(r"(?<![A-Za-z0-9_])%s\s*\(|\.\s*spawn\s*\(" % _CREATOR_NAME)
CREATOR_NAME_FULL = re.compile(_CREATOR_NAME)
INSERT_RE = re.compile(r"(?<![A-Za-z0-9_])(insert_one|insert)\s*\(")
CONTENT_FN_RE = re.compile(r"(?<![A-Za-z0-9_])(?:set_text_data|replace_text_data)\s*\(")
MARKER_TOKEN_RE = re.compile(r"(?<![A-Za-z0-9_])(?:%s)(?![A-Za-z0-9_])" % "|".join(MARKERS))
TEXTCONTENT_RE = re.compile(r"\bTextContent\b")
# Count a typed value at its declaration, without attempting variable dataflow.
CONTENT_BINDING = re.compile(r"(?:(?<!:):(?!:)\s*|&\s*mut\s+)(?:\w+\s*::\s*)*TextContent\b")
IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


# The frozen set: id -> (the slice that deletes it, the multiset of its rows' (section, kind, text) at the base).
FROZEN = {
    "W1": ("BX-4", (
        ('produce', 'write', 'let _ = dom.insert_before(parent, c, anon);'),
    )),
    "W2": ("BX-4", (
        ('produce', 'write', 'let _ = dom.remove_child(parent, anon);'),
    )),
    "W3": ("BX-4", (
        ('produce', 'write', 'let _ = dom.insert_before(parent, entity, children[0]);'),
    )),
    "W4": ("BX-4", (
        ('produce', 'write', 'let _ = dom.insert_before(parent, w, children[0]);'),
    )),
    "W5": ("BX-4", (
        ('produce', 'write', 'let _ = dom.append_child(wrapper, child);'),
    )),
    "W6": ("BX-4", (
        ('produce', 'write', 'let _ = dom.append_child(anon, c);'),
    )),
    "W7": ("BX-4", (
        ('produce', 'write', 'let _ = dom.append_child(anon, c);'),
    )),
    "W8": ("BX-4", (
        ('produce', 'write', 'let _ = dom.append_child(parent, anon);'),
    )),
    "W9": ("BX-4", (
        ('produce', 'write', 'let _ = dom.append_child(parent, anon);'),
    )),
    "W10": ("BX-4", (
        ('produce', 'write', 'let _ = dom.remove_child(entity, child);'),
    )),
    "W11": ("BX-4", (
        ('produce', 'write', 'let _ = dom.append_child(anon_row, cell);'),
    )),
    "W12": ("BX-3", (
        ('produce', 'write', 'if dom.world().get::<&PseudoElementMarker>(child).is_ok() && !dom.destroy_entity(child) {'),
        ('read', 'read', 'if dom.world().get::<&PseudoElementMarker>(child).is_ok() && !dom.destroy_entity(child) {'),
    )),
    "W13": ("BX-3", (
        ('produce', 'write', 'let _ = dom.insert_before(entity, pe_entity, fc);'),
    )),
    "W14": ("BX-3", (
        ('produce', 'write', 'let _ = dom.append_child(entity, pe_entity);'),
    )),
    "W15": ("BX-3", (
        ('produce', 'write', 'let _ = dom.append_child(entity, pe_entity);'),
    )),
    "E1": ("BX-4", (
        ('produce', 'create', 'let w = dom.create_element_with_owner(tag, elidex_ecs::Attributes::default(), owner);'),
        ('produce', 'mark', '.insert(w, (AnonymousTableMarker, anon_style));'),
    )),
    "E2": ("BX-4", (
        ('produce', 'create', 'let anon = dom.create_element_with_owner(tag, Attributes::default(), owner);'),
        ('produce', 'mark', 'let _ = dom.world_mut().insert(anon, (AnonymousTableMarker, style));'),
        ('read', 'read', 'let has_marker = dom.world().get::<&AnonymousTableMarker>(child).is_ok();'),
    )),
    "E3": ("BX-4", (
        ('produce', 'create', 'let anon = dom.create_element_with_owner(tag, Attributes::default(), owner);'),
        ('produce', 'mark', 'let _ = dom.world_mut().insert(anon, (AnonymousTableMarker, style));'),
        ('read', 'read', 'dom.world().get::<&AnonymousTableMarker>(child).is_ok()'),
    )),
    "E4": ("BX-3", (
        ('produce', 'create', 'let pe_entity = dom.create_text_with_owner(String::new(), owner);'),
        ('produce', 'mark', 'let _ = dom.world_mut().insert_one(pe_entity, PseudoElementMarker);'),
    )),
    "E5": ("BX-3", (
        ('produce', 'content', 'let _ = dom.world_mut().insert_one(entity, TextContent(text.into()));'),
        ('read', 'read', 'if dom.world().get::<&PseudoElementMarker>(entity).is_ok() {'),
    )),
    "K1": ("BX-3", (
        ('read', 'read', '.get::<&crate::PseudoElementMarker>(child)'),
    )),
    "K2": ("BX-3", (
        ('read', 'read', ') && self.world.get::<&PseudoElementMarker>(node).is_err()'),
        ('read', 'read', '&& self.world.get::<&PseudoElementMarker>(child).is_err()'),
        ('read', 'read', '&& self.world.get::<&PseudoElementMarker>(child).is_err()'),
    )),
    "K3": ("BX-3", (
        ('read', 'read', 'if self.world.get::<&PseudoElementMarker>(child).is_ok() || self.is_shadow_root(child) {'),
        ('read', 'read', 'if self.world.get::<&PseudoElementMarker>(child).is_ok() || self.is_shadow_root(child) {'),
    )),
    "K4": ("BX-3", (
        ('read', 'read', 'if self.world.get::<&crate::PseudoElementMarker>(child).is_ok() {'),
    )),
    "K5": ("BX-3", (
        ('read', 'read', 'dom.world().get::<&PseudoElementMarker>(entity).is_ok()'),
    )),
    "K6": ("BX-3", (
        ('read', 'read', 'if dom.world().get::<&PseudoElementMarker>(entity).is_ok() {'),
        ('read', 'read', 'if dom.world().get::<&PseudoElementMarker>(child).is_ok() {'),
    )),
    "K7": ("BX-3", (
        ('read', 'read', 'self.world.get::<&crate::PseudoElementMarker>(node).is_ok()'),
    )),
    "K8": ("BX-3", (
        ('read', 'read', '.get::<&elidex_ecs::PseudoElementMarker>(node)'),
    )),
}


class ScanError(Exception):
    """The tree could not be scanned: exit 2 (unscanned, not clean)."""


# ---------------------------------------------------------------------------------------------------------------
# One file: masked text, bracket pairs, attributes, `#[cfg(test)]` extents, `mod` declarations.

def collapse(s):
    return re.sub(r"\s+", " ", s).strip()


class Src:
    def __init__(self, path, text):
        self.path = path
        self.text = text
        try:
            self.spans = lex.rust_spans(text)
        except lex.UnterminatedSpan as e:
            raise ScanError("%s:%d: unterminated %s (unscanned)" % (path, e.line, e.kind))
        self.masked = lex.mask(text, self.spans)
        self.nl = [i for i, c in enumerate(text) if c == "\n"]
        self.pairs = self._pairs()
        self.attrs = self._attrs()
        self.attr_by_start = {a["start"]: a for a in self.attrs}
        self.attr_by_end = {a["end"]: a for a in self.attrs}
        self.extents = self._extents()
        self.ext_starts = [s for s, _ in self.extents]
        self.mods = self._mods()

    def line_of(self, off):
        return bisect.bisect_left(self.nl, off) + 1

    def _pairs(self):
        out, stack = {}, []
        close = {")": "(", "]": "[", "}": "{"}
        for m in re.finditer(r"[()\[\]{}]", self.masked):
            c = m.group(0)
            if c in "([{":
                stack.append((c, m.start()))
            else:
                if not stack or stack[-1][0] != close[c]:
                    raise ScanError("%s:%d: unbalanced `%s` (unscanned)" % (self.path, self.line_of(m.start()), c))
                out[stack.pop()[1]] = m.start()
        if stack:
            raise ScanError("%s:%d: unclosed `%s` (unscanned)" % (self.path, self.line_of(stack[-1][1]), stack[-1][0]))
        return out

    def _attrs(self):
        out = []
        # Preserve just the exact feature literal in attributes. Other strings
        # and comments stay masked, including commas and nested predicates.
        attrs = lex.mask(self.text, [span for span in self.spans
                                    if self.text[span[1]:span[2]] != '"fixtures"'])
        for m in re.finditer(r"#\s*(!?)\s*\[", self.masked):
            op = m.end() - 1
            cl = self.pairs[op]
            out.append({"start": m.start(), "end": cl + 1, "inner": bool(m.group(1)),
                        "body": attrs[op + 1:cl].strip(), "orig": self.text[op + 1:cl]})
        return out

    def cfg_is_test(self, body):
        m = re.match(r"cfg\s*\(", body)
        if not m or not body.rstrip().endswith(")"):
            return False
        return _pred_is_test(body[m.end():body.rstrip().rindex(")")])

    def item_end(self, pos):
        """End offset of the item that starts at `pos` (after its attributes)."""
        block = re.compile(
            r"(?:pub\b\s*(?:\([^)]*\)\s*)?|unsafe\b\s*|async\b\s*|default\b\s*|const\b\s*(?=(?:unsafe|async|extern|fn)\b))*"
            r"(?:fn|mod|impl|struct|enum|trait|union|extern|macro_rules)\b").match(self.masked, pos)
        block = bool(block) or self.masked.startswith("{", pos) or bool(self._BRACE_FORM.match(self.masked, pos))
        if not block and self._CONTROL.match(self.masked, pos):
            return self._skip_control(pos)
        return self._skip_item(pos, block)

    _CONTROL = re.compile(r"(?:if|match|while|for|loop|unsafe)\b")
    # Statements that end at their first `}` with no `;`: a brace macro call, a labelled loop or block, a const / async block.
    _BRACE_FORM = re.compile(
        r"(?:::\s*)?(?:[A-Za-z_]\w*\s*::\s*)*[A-Za-z_]\w*\s*!\s*\{"
        r"|'[A-Za-z_]\w*\s*:\s*(?:loop\b|while\b|for\b|\{)|(?:const|async(?:\s+move)?)\s*\{")
    _ELSE = re.compile(r"\s*else\b\s*")

    def _skip_control(self, pos):
        """A control-flow expression statement (`if`, `match`, `while`, `for`, `loop`, `unsafe`) has no `;` of its
        own: it ends at the `}` of its last block, through an `else` / `else if` chain. Reading it as an expression
        item would run it into the next statement's `;`. A `;` or an enclosing closer before the first block ends it
        there (early, the safe direction)."""
        while True:
            i = self._first_block_open(pos)
            if i is None:
                return self._skip_item(pos, False)
            end = self.pairs[i] + 1
            if self.masked.startswith("if", pos) and not re.match(r"[A-Za-z0-9_]", self.masked[pos + 2:pos + 3] or " "):
                m = self._ELSE.match(self.masked, end)
                if m:
                    pos = m.end()
                    if self.masked.startswith("{", pos):
                        return self.pairs[pos] + 1
                    continue
            return end

    def _first_block_open(self, pos):
        """The offset of the first `{` at the item's own depth, or None when a `;` or a closer comes first."""
        while True:
            m = self._STOP.search(self.masked, pos)
            if m is None:
                return None
            i, c = m.start(), m.group(0)
            if c == "{":
                return i
            if c in "([":
                pos = self.pairs[i] + 1
            elif c == ",":
                pos = i + 1
            else:
                return None

    _STOP = re.compile(r"[;,{(\[})\]]")
    _ARM_START = re.compile(r"=>\s*")
    _ARROW_BEFORE = re.compile(r"=>\s*$")

    def _skip_item(self, pos, block):
        """Scan an item from `pos`. A block-form item (fn, mod, impl, struct, ...) ends at the `}` of its first brace
        block. Any other item ends at a `;` or `,` at its own depth (a struct field, enum variant, struct-literal or
        array element, match arm), at the `}` of a brace block that follows its `=>` (a match arm with a block body),
        or before an unmatched closer of the enclosing scope; other brackets are skipped whole. Where the end is
        uncertain (a `,` inside the `<A, B>` of a `let` type) it ends early: the rest of the item then counts as
        production, the safe direction for a ratchet."""
        while True:
            m = self._STOP.search(self.masked, pos)
            if m is None:
                return len(self.masked)
            i = m.start()
            c = self.masked[i]
            if not block and c in "{([":
                arm = self._ARM_START.search(self.masked, pos, i)
                if arm and self._CONTROL.match(self.masked, arm.end()):
                    return self._skip_control(arm.end())
            if c == "{" and not block and self._ARROW_BEFORE.search(self.masked, pos, i):
                return self.pairs[i] + 1
            if c in "([" or (c == "{" and not block):
                pos = self.pairs[i] + 1
            elif c == "{":
                return self.pairs[i] + 1
            elif c == ";":
                return i + 1
            elif c == ",":
                if block:
                    pos = i + 1
                else:
                    return i + 1
            else:
                return i

    def _extents(self):
        out = []
        for a in self.attrs:
            if not self.cfg_is_test(a["body"]):
                continue
            if a["inner"]:
                enc = [(o, c) for o, c in self.pairs.items() if self.masked[o] == "{" and o < a["start"] < c]
                out.append((min(enc, key=lambda oc: oc[1] - oc[0]) if enc else (0, len(self.text))))
                continue
            q = a["end"]
            while True:
                m = re.compile(r"\s*").match(self.masked, q)
                nxt = self.attr_by_start.get(m.end())
                if nxt is None or nxt["inner"]:
                    q = m.end()
                    break
                q = nxt["end"]
            out.append((a["start"], self.item_end(q)))
        out.sort()
        merged = []
        for s, e in out:
            if merged and s <= merged[-1][1]:
                merged[-1] = (merged[-1][0], max(e, merged[-1][1]))
            else:
                merged.append((s, e))
        return merged

    def in_test(self, off):
        i = bisect.bisect_right(self.ext_starts, off) - 1
        return i >= 0 and self.extents[i][0] <= off < self.extents[i][1]

    def attrs_before(self, pos):
        """The attributes that directly precede the item whose first token (or `pub`) is at `pos`."""
        out = []
        while True:
            q = len(self.masked[:pos].rstrip())
            a = self.attr_by_end.get(q)
            if a is None or a["inner"]:
                return out
            out.append(a)
            pos = a["start"]

    def _mods(self):
        out = []
        for m in re.finditer(r"(?<![A-Za-z0-9_])mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*([;{])", self.masked):
            head = m.start()
            vm = re.search(r"pub\s*(?:\([^)]*\)\s*)?$", self.masked[max(0, head - 80):head])
            first = head - len(vm.group(0)) if vm else head
            path_attr = None
            for a in self.attrs_before(first):
                pm = re.match(r"path\s*=", a["body"])
                if pm:
                    sm = re.search(r'"((?:[^"\\]|\\.)*)"', a["orig"])
                    path_attr = sm.group(1) if sm else None
            op = m.end() - 1
            out.append({"name": m.group(1), "inline": m.group(2) == "{", "pos": head, "open": op,
                        "close": self.pairs[op] if m.group(2) == "{" else None, "path": path_attr})
        return out

    def key_text(self, start, end):
        """The lines from offset `start` to offset `end` (inclusive), comment-only lines dropped, collapsed."""
        a, b = self.line_of(start), self.line_of(end)
        lines = self.text.split("\n")
        mlines = self.masked.split("\n")
        return collapse(" ".join(lines[i - 1] for i in range(a, b + 1) if mlines[i - 1].strip()))


def _split_args(s):
    out, depth, cur = [], 0, ""
    for c in s:
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
        if c == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += c
    out.append(cur)
    return [x.strip() for x in out if x.strip()]


def _pred_is_test(p):
    """Exclude an item only when its predicate implies a test-only build."""
    p = p.strip()
    if p == "test" or re.fullmatch(r'feature\s*=\s*"fixtures"', p):
        return True
    m = re.fullmatch(r"(all|any)\s*\((.*)\)", p, re.S)
    if not m:
        return False
    branches = _split_args(m.group(2))
    requires_test = any if m.group(1) == "all" else all
    return bool(branches) and requires_test(_pred_is_test(x) for x in branches)


# ---------------------------------------------------------------------------------------------------------------
# The module graph: which files are test files.

ROOTLIKE = re.compile(r"(?:build\.rs|src/bin/[^/]+\.rs|tests/[^/]+\.rs|benches/[^/]+\.rs|examples/[^/]+\.rs|src/(?:lib|main)\.rs)$")


def git_tracked(root):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    r = subprocess.run(["git", "-C", root, "ls-files", "-z"], capture_output=True, env=env)
    if r.returncode != 0:
        raise ScanError("git ls-files failed in %s: %s" % (root, r.stderr.decode("utf-8", "replace").strip()))
    return [p for p in r.stdout.decode("utf-8", "surrogateescape").split("\0") if p]


class Analysis:
    def __init__(self, root, tracked=None):
        self.root = root
        self.tracked = tracked if tracked is not None else git_tracked(root)
        self.tracked_set = set(self.tracked)
        self.srcs = {}
        self.crate_dirs = sorted((posixpath.dirname(p) for p in self.tracked if posixpath.basename(p) == "Cargo.toml"), key=len, reverse=True)
        for p in self.tracked:
            if p.startswith("crates/") and p.endswith(".rs"):
                self.get(p)
        self._graph()

    def get(self, path):
        s = self.srcs.get(path)
        if s is None:
            try:
                with open(os.path.join(self.root, path), encoding="utf-8", errors="replace") as f:
                    text = f.read()
            except OSError as e:
                raise ScanError("%s: cannot read (%s)" % (path, e))
            s = self.srcs[path] = Src(path, text)
        return s

    def crate_rel(self, path):
        for d in self.crate_dirs:
            if path.startswith(d + "/") or d == "":
                return path[len(d) + 1:] if d else path
        return None

    def crate_name(self, path):
        """The name of the directory that holds the Cargo.toml owning `path`."""
        for d in self.crate_dirs:
            if path.startswith(d + "/"):
                return posixpath.basename(d)
        return None

    def rootlike(self, path):
        rel = self.crate_rel(path)
        return bool(rel is not None and ROOTLIKE.match(rel))

    def _resolve(self, f, owning, mod):
        d = posixpath.dirname(f)
        stem = posixpath.basename(f)[:-3]
        base = d if owning else posixpath.join(d, stem)
        enclosing = sorted((m for m in self.srcs[f].mods if m["inline"] and m["open"] < mod["pos"] < m["close"]), key=lambda m: m["open"])
        for m in enclosing:
            base = posixpath.join(base, m["path"] if m["path"] else m["name"])
        if mod["path"] is not None:
            rel = posixpath.join(base if enclosing else d, mod["path"])
            cands = [posixpath.normpath(rel)]
            via_path = True
        else:
            cands = [posixpath.join(base, mod["name"] + ".rs"), posixpath.join(base, mod["name"], "mod.rs")]
            via_path = False
        for c in cands:
            if c in self.tracked_set:
                return c, via_path
        raise ScanError("%s:%d: `mod %s;` resolves to no tracked file (tried %s) (unscanned)" % (
            f, self.srcs[f].line_of(mod["pos"]), mod["name"], ", ".join(cands)))

    def _graph(self):
        self.owning, self.edges, incoming = {}, [], collections.defaultdict(list)
        crates_rs = sorted(p for p in self.srcs)
        seen, queue = set(), []

        def visit(start):
            queue.append(start)
            while queue:
                f = queue.pop(0)
                if f in seen:
                    continue
                seen.add(f)
                src = self.get(f)
                for mod in src.mods:
                    if mod["inline"]:
                        continue
                    t, via_path = self._resolve(f, self.owning.get(f, False), mod)
                    if not t.endswith(".rs"):
                        continue
                    self.owning.setdefault(t, via_path or posixpath.basename(t) == "mod.rs")
                    e = (f, t, src.in_test(mod["pos"]))
                    self.edges.append(e)
                    incoming[t].append(e)
                    queue.append(t)

        for p in crates_rs:
            if self.rootlike(p) or posixpath.basename(p) in ("lib.rs", "main.rs"):
                self.owning[p] = True
                visit(p)
        for p in crates_rs:  # orphans: processed as roots of their own
            if p not in seen:
                self.owning.setdefault(p, posixpath.basename(p) == "mod.rs")
                visit(p)
        self.incoming = incoming
        prod = set()
        work = [p for p in self.srcs if not incoming.get(p) and not self.is_test_dir(p)]
        prod.update(work)
        while work:
            f = work.pop()
            for (a, t, tst) in self.edges:
                if a == f and not tst and t not in prod:
                    prod.add(t)
                    work.append(t)
        self.test_files = {p for p in self.srcs if p not in prod}

    def is_test_dir(self, path):
        rel = self.crate_rel(path)
        return bool(rel and re.match(r"(?:tests|benches|examples)/", rel))

    def is_production(self, src, off):
        return src.path not in self.test_files and not src.in_test(off)

    def prod_files(self, prefixes=None, pattern=None):
        for p in sorted(self.srcs):
            if p in self.test_files:
                continue
            if prefixes is not None and not any(p.startswith(x + "/") for x in prefixes):
                continue
            if pattern is not None and not pattern.match(p):
                continue
            yield self.srcs[p]


SRC_RE = re.compile(r"crates/(?:.*/)?src/.+\.rs$")


# ---------------------------------------------------------------------------------------------------------------
# The population.

Hit = collections.namedtuple("Hit", "section kind path line text")


def _call(src, m, open_pos):
    close = src.pairs[open_pos]
    return src.key_text(m, close), src.line_of(m), src.masked[open_pos + 1:close]


def produce_hits(an):
    out = []
    for src in an.prod_files(prefixes=PATHS):
        mk = src.masked

        def add(kind, start, open_pos):
            if src.in_test(start):
                return
            text, line, _ = _call(src, start, open_pos)
            out.append(Hit("produce", kind, src.path, line, text))

        for m in WRITER_RE.finditer(mk):
            add("write", m.start(1), m.end() - 1)
        for m in CREATOR_RE.finditer(mk):
            tok = IDENT_RE.search(mk, m.start())
            add("create", tok.start() if mk[m.start()] != "." else m.start(), m.end() - 1)
        for m in CONTENT_FN_RE.finditer(mk):
            add("content", m.start(), m.end() - 1)
        for m in CONTENT_BINDING.finditer(mk):
            if not src.in_test(m.start()):
                out.append(Hit("produce", "content", src.path, src.line_of(m.start()),
                               src.key_text(m.start(), m.end() - 1)))
        for m in INSERT_RE.finditer(mk):
            op = m.end() - 1
            args = mk[op + 1:src.pairs[op]]
            if MARKER_TOKEN_RE.search(args):
                add("mark", m.start(), op)
            if TEXTCONTENT_RE.search(args):
                add("content", m.start(), op)
    return out


def _use_ranges(src):
    out = []
    for m in re.finditer(r"(?<![A-Za-z0-9_])use\s", src.masked):
        i = m.end()
        while i < len(src.masked):
            c = src.masked[i]
            if c == "{":
                i = src.pairs[i] + 1
                continue
            if c == ";":
                break
            i += 1
        out.append((m.start(), i))
    return out


def read_hits(an):
    out = []
    for src in an.prod_files(pattern=SRC_RE):
        if not MARKER_TOKEN_RE.search(src.masked):
            continue
        uses = _use_ranges(src)
        arglists = []
        if any(src.path.startswith(p + "/") for p in PATHS):
            for m in INSERT_RE.finditer(src.masked):
                op = m.end() - 1
                if MARKER_TOKEN_RE.search(src.masked[op + 1:src.pairs[op]]):
                    arglists.append((op, src.pairs[op]))
        for m in MARKER_TOKEN_RE.finditer(src.masked):
            o = m.start()
            if src.in_test(o):
                continue
            if re.search(r"(?<![A-Za-z0-9_])struct\s+$", src.masked[max(0, o - 40):o]):
                continue
            if any(a <= o < b for a, b in uses) or any(a < o < b for a, b in arglists):
                continue
            out.append(Hit("read", "read", src.path, src.line_of(o), src.key_text(o, o)))
    return out


# ---------------------------------------------------------------------------------------------------------------
# Name bans N1-N3 and the information line.

# ---------------------------------------------------------------------------------------------------------------
# The reader census of the memo's section 4.5 (`--reader-census`): every production line of the five rendering paths
# that calls the tree's navigation API, by direction. Same classifier as the ratchet (the masked token stream, the
# counting rule), no allowlist: it is a measurement, not a gate.

CENSUS_PATHS = ("crates/css/elidex-style", "crates/layout", "crates/core/elidex-render", "crates/dom/elidex-a11y", "crates/shell")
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
    "flatten_contents": CHILD, "child_list_uncapped": CHILD, "traverse_descendants": CHILD,
    "walk_structural_children": CHILD, "next_exposed_sibling": CHILD, "prev_exposed_sibling": CHILD,
    "first_child_with_tag": CHILD, "for_each_shadow_inclusive_descendant": CHILD,
    "for_each_uncapped_shadow_inclusive": CHILD, "find_by_id": CHILD, "get_shadow_root": CHILD,
    "assigned_nodes": CHILD, "assigned_nodes_exclusive": CHILD, "slot_expansion": CHILD,
    "visit_flattened_slot": CHILD, "scoped_slot_members": CHILD,
    "get_parent": PARENT, "flat_tree_parent": PARENT, "is_ancestor": PARENT, "is_ancestor_or_self": PARENT,
    "is_child_of": PARENT, "find_tree_root": PARENT, "find_tree_root_composed": PARENT, "index_in_parent": PARENT,
    "is_connected": PARENT, "is_light_tree_ancestor_or_self": PARENT, "is_host_including_ancestor_or_self": PARENT,
    "shadow_host": PARENT, "current_assigned_slot": PARENT, "slot_for": PARENT, "prepare_flat_tree_parent": PARENT,
    "in_document_flat_tree": PARENT,
    "tree_order_cmp": ORDER,
}
CHECKED_CHILDREN_DIRECTION = CHILD  # `checked_[a-z_]*children`
# The umbrella's expression takes these names after `.` or `:`, and the three helpers bare.
_BARE_HELPERS = ("composed_children_flat", "compatibility_children", "flatten_contents")
_PREFIXED = sorted((n for n in READER_ACCESSORS if n not in ("composed_children_flat", "compatibility_children", "flatten_contents")),
                   key=len, reverse=True)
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
    ("raw-child", _HELPERS + "positioned/mod.rs", "for child in dom.children_iter(parent) {"),
    ("raw-child", _HELPERS + "paint_order.rs", "for child in dom.children_iter(entity) {"),
    ("raw-child", "crates/layout/elidex-layout/src/layout/mod.rs", "let children: Vec<_> = dom.children_iter(entity).collect();"),
    ("raw-child", "crates/core/elidex-render/src/builder/walk.rs", "let children: Vec<_> = dom.children_iter(entity).collect();"),
    ("raw-child", _HELPERS + "helpers.rs", "let mut child = dom.get_first_child(entity);"),
    ("raw-child", "crates/layout/elidex-layout-table/src/helpers.rs", "let mut col_child = dom.get_first_child(child);"),
    ("is-root", "crates/layout/elidex-layout-flex/src/lib.rs", "let is_root = dom.get_parent(entity).is_none();"),
    ("is-root", "crates/layout/elidex-layout-grid/src/lib.rs", "let is_root = dom.get_parent(entity).is_none();"),
    ("is-root", "crates/layout/elidex-layout-multicol/src/lib.rs", "let is_root = dom.get_parent(entity).is_none();"),
    ("is-root", "crates/layout/elidex-layout-table/src/lib.rs", "&& (dom.get_parent(entity).is_none()"),
    ("is-root", "crates/core/elidex-render/src/builder/walk.rs", "|| ctx.dom.get_parent(entity).is_none();"),
    ("is-root", "crates/layout/elidex-layout/src/hit_test.rs", "|| dom.get_parent(entity).is_none();"),
    ("membership-walk", "crates/layout/elidex-layout-table/src/fragment.rs", "if dom.get_parent(ri.entity) == Some(thead) {"),
    ("membership-walk", "crates/layout/elidex-layout-table/src/lib.rs", "let parent = dom.get_parent(all_rows[i].entity);"),
    ("membership-walk", "crates/core/elidex-render/src/builder/paint/mod.rs", "current = dom.get_parent(current)?;"),
    ("membership-walk", "crates/core/elidex-render/src/builder/walk.rs", "let parent = dom.get_parent(current)?;"),
    ("membership-walk", "crates/dom/elidex-a11y/src/tree.rs", "let mut parent = dom.get_parent(entity);"),
    ("accessibility", "crates/dom/elidex-a11y/src/tree.rs", "for c in dom.composed_children(document) {"),
    ("accessibility", "crates/dom/elidex-a11y/src/tree.rs", "for c in dom.composed_children(entity) {"),
    ("accessibility", "crates/dom/elidex-a11y/src/names.rs", "let composed = dom.composed_children(entity);"),
    ("hit-result-consumer", "crates/shell/elidex-shell/src/app/hover.rs", "current = dom.get_parent(e);"),
    ("hit-result-consumer", "crates/shell/elidex-shell/src/content/scroll.rs", "current = dom.get_parent(entity);"),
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
    for src in an.prod_files(prefixes=CENSUS_PATHS):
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
            out.append((src.path, ln, names, collapse(lines[ln - 1]), all(defs)))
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
    if path.startswith("crates/layout/"):
        return "layout"
    raise ScanError("%s: no family for crate %r (unscanned)" % (path, crate))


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
        "# command: python3 .claude/tools/render_constructs_ratchet.py --reader-census",
        "# population: %s" % " ".join(CENSUS_PATHS),
        "# counts: %d production lines in %d files; by direction (accessor matches) child %d, parent %d, order %d" % (
            len(rows), len({r[0] for r in rows}), by_dir[CHILD], by_dir[PARENT], by_dir[ORDER]),
        "# a row is a measurement, not a verdict: BX-2's memo judges 'moves onto the entry' against 'stays DOM-keyed'.",
        "# known_member: raw-child, is-root, membership-walk, accessibility, hit-result-consumer (umbrella 5.3 and the",
        "# memo's reading of its hit-result and accessibility bullets), five-helper (by accessor name), or - (none).",
        "# This file is not ratcheted.",
        "\t".join(CENSUS_COLUMNS),
    ]


def run_reader_census(root, out_path):
    an = Analysis(root)
    rows, _ = census_rows(an)
    text = "\n".join(census_header(root, rows) + ["\t".join(str(c) for c in r) for r in rows]) + "\n"
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(text)
    return rows


def n1_findings(an):
    out = []
    verbs = set(WRITER_VERBS)
    for src in an.prod_files(prefixes=PATHS):
        mk = src.masked
        for m in IDENT_RE.finditer(mk):
            w = m.group(0)
            is_verb = w in verbs
            is_creator = bool(CREATOR_NAME_FULL.fullmatch(w))
            if not (is_verb or is_creator) or src.in_test(m.start()):
                continue
            call = mk[m.end():].lstrip().startswith("(")
            dotted = mk[:m.start()].rstrip().endswith(".")
            if call and (dotted or not is_verb):
                continue
            out.append("%s:%d: N1: `%s` is not in call form (an alias, a function value, a UFCS call or a local definition hides a tree write)" % (
                src.path, src.line_of(m.start()), w))
    return out


def n2_findings(an, names=MARKERS):
    """`use ..Name as X` and `type X = ..Name` in `crates/**/src/**` production; returns [(path, line)]."""
    alt = "|".join(re.escape(n) for n in names)
    use_re = re.compile(r"(?<![A-Za-z0-9_])use\b[^;]*?(?<![A-Za-z0-9_])(?:%s)\s+as\s+[A-Za-z_]" % alt, re.S)
    type_re = re.compile(r"(?<![A-Za-z0-9_])type\s+[A-Za-z_]\w*[^;=]*=[^;]*?(?<![A-Za-z0-9_])(?:%s)(?![A-Za-z0-9_])" % alt, re.S)
    out = []
    for src in an.prod_files(pattern=SRC_RE):
        for rx in (use_re, type_re):
            for m in rx.finditer(src.masked):
                if not src.in_test(m.start()):
                    out.append((src.path, src.line_of(m.start())))
    return sorted(set(out))


def n3_findings(an):
    out = []
    rx = re.compile(r"(?<![A-Za-z0-9_])(?:paste|concat_idents)\s*!")
    for src in an.prod_files(prefixes=PATHS):
        for m in rx.finditer(src.masked):
            if not src.in_test(m.start()):
                out.append("%s:%d: N3: `%s` can assemble a tree writer's name from pieces" % (src.path, src.line_of(m.start()), m.group(0)))
    return out


def tree_relation_lines(an):
    n = 0
    for src in an.prod_files(prefixes=PATHS):
        lines = {src.line_of(m.start()) for m in re.finditer(r"(?<![A-Za-z0-9_])TreeRelation(?![A-Za-z0-9_])", src.masked) if not src.in_test(m.start())}
        n += len(lines)
    return n


# ---------------------------------------------------------------------------------------------------------------
# The allowlist.

Row = collections.namedtuple("Row", "section id kind path text lineno")
SECTION_KINDS = {"produce": ("write", "create", "mark", "content"), "read": ("read",)}


def load_allowlist(path):
    """None when the file is absent; else its rows."""
    if not os.path.exists(path):
        return None
    rows = []
    with open(path, encoding="utf-8") as f:
        for n, line in enumerate(f.read().split("\n"), 1):
            if not line.strip() or line.startswith("#"):
                continue
            c = line.split("\t")
            if len(c) != 5:
                raise ScanError("%s:%d: a row has 5 TAB-separated fields, found %d (unscanned)" % (path, n, len(c)))
            if c[0] not in SECTION_KINDS or c[2] not in SECTION_KINDS[c[0]]:
                raise ScanError("%s:%d: section/kind %r/%r is not one of %r (unscanned)" % (path, n, c[0], c[2], SECTION_KINDS))
            rows.append(Row(c[0], c[1], c[2], c[3], c[4], n))
    return rows


def diff_findings(section, hits, rows):
    out = []
    live = collections.defaultdict(list)
    for h in hits:
        live[(h.kind, h.path, h.text)].append(h)
    allow = collections.defaultdict(list)
    for r in rows:
        if r.section == section:
            allow[(r.kind, r.path, r.text)].append(r)
    for key in sorted(set(live) | set(allow)):
        l, a = live.get(key, []), allow.get(key, [])
        for h in l[len(a):]:
            out.append("%s:%d: new `%s` match in section `%s` (%s) with no allowlist row; the allowlist only shrinks, see %s: %s" % (
                h.path, h.line, h.kind, section, key[2], RULING, "move the write out of the render phase"))
        for r in a[len(l):]:
            out.append("stale row %s (%s %s %s:%d of the allowlist): delete it in this commit" % (r.id, section, r.kind, r.path, r.lineno))
    return out


def frozen_findings(rows):
    out = []
    by_id = collections.defaultdict(list)
    for r in rows:
        by_id[r.id].append(r)
    for i, rs in sorted(by_id.items()):
        if i not in FROZEN:
            out.append("row %s: `%s` is not in the frozen set (W1-W15, E1-E5, K1-K8); the allowlist cannot grow" % (rs[0].lineno, i))
            continue
        have = collections.Counter((r.section, r.kind, r.text) for r in rs)
        want = collections.Counter(FROZEN[i][1])
        if have != want:
            out.append("ID %s is not whole: its rows are %d, FROZEN has %d for it (compare (section, kind, text)); an ID is deleted whole or not at all" % (
                i, sum(have.values()), sum(want.values())))
    return out


def landed(rows):
    """The set of slices that have landed, derived from the allowlist file and FROZEN."""
    if rows is None:
        return {"BX-1", "BX-2", "BX-3", "BX-4", "BX-5"}
    ids = {r.id for r in rows}
    done = {s for s in ("BX-3", "BX-4") if not any(i in FROZEN and FROZEN[i][0] == s for i in ids)}
    if done:
        done |= {"BX-1", "BX-2"}
    return done


# ---------------------------------------------------------------------------------------------------------------
# The cell lint (L1-L3).

def cell_table(text, umbrella):
    lines = text.split("\n")
    heads = [i for i, l in enumerate(lines) if l.strip() == CELL_TABLE_HEADER]
    if len(heads) != 1:
        raise ScanError("%s: found %d tables with the header `%s`, expected 1 (unscanned)" % (umbrella, len(heads), CELL_TABLE_HEADER))
    cells = collections.OrderedDict()
    rows = 0
    for l in lines[heads[0] + 2:]:
        if not l.startswith("|"):
            break
        first = l.split("|")[1].strip()
        m = re.match(r"C-[a-z0-9-]+", first)
        if not m:
            raise ScanError("%s: a cell row whose first column does not start with `C-name`: %r (unscanned)" % (umbrella, first))
        rows += 1
        cells.setdefault(m.group(0), []).append(l)
    return cells, rows


REASON_RE = re.compile(r"#11-render-constructs-in-dom-tree (C-[a-z0-9-]+): passes once (\S+) lands")


def in_scope(path, reason):
    """Which `#[ignore]` attributes the lint reads: any in the cells' home, and elsewhere those whose reason has the stem."""
    if path.startswith(CELLS_DIR):
        return True
    return reason is not None and re.search(r"render[-_]construct", reason, re.I) is not None


def l1_parse(reason):
    """L1, the form: (cell, receiver) or None."""
    fm = REASON_RE.fullmatch(reason) if reason is not None else None
    return (fm.group(1), fm.group(2)) if fm else None


def l1_cell_known(cell, cells):
    return cell in cells


def l2_plan_binds(short, row):
    """The plan's short name occurs as a word in the cell's row."""
    return re.search(r"(?<![A-Za-z0-9_])%s(?![A-Za-z0-9_])" % re.escape(short), row) is not None


def l2_receiver(recv, cell, row, tracked):
    """L2, the receiver's kind: an error text, or None."""
    if re.fullmatch(r"BX-[1-5]", recv):
        if not re.search(r"(?<![A-Za-z0-9_-])%s(?![0-9A-Za-z_-])" % re.escape(recv), row):
            return "`%s` is not named in the row of `%s`" % (recv, cell)
    elif recv.startswith("#11-"):
        if not re.search(r"%s(?![0-9A-Za-z_-])" % re.escape(recv), row):
            return "slot `%s` does not occur in the row of `%s`" % (recv, cell)
    elif recv.startswith("plan:"):
        stem = recv[5:]
        short = PLAN_NAMES.get(stem)
        if short is None:
            return "`%s` is not a key of PLAN_NAMES" % recv
        if "docs/plans/%s.md" % stem not in tracked:
            return "docs/plans/%s.md is not a tracked file" % stem
        if not l2_plan_binds(short, row):
            return "the row of `%s` does not name the plan `%s`" % (cell, short)
    else:
        return "receiver `%s` is not BX-1..BX-5, a `#11-` slot or `plan:<stem>`" % recv
    return None


def l3_has_landed(recv, done):
    return recv in done


def cell_lint(an, root, umbrella_rel, alist_rows):
    try:
        with open(os.path.join(root, umbrella_rel), encoding="utf-8") as f:
            utext = f.read()
    except OSError as e:
        raise ScanError("%s: cannot read the umbrella (%s)" % (umbrella_rel, e))
    cells, _ = cell_table(utext, umbrella_rel)
    done = landed(alist_rows)
    out = []
    for p in sorted(an.srcs):
        src = an.srcs[p]
        if not p.startswith("crates/"):
            continue
        for a in src.attrs:
            if a["inner"] or not re.match(r"ignore\b", a["body"]):
                continue
            om = re.fullmatch(r'\s*ignore\s*(?:=\s*"((?:[^"\\]|\\.)*)")?\s*', a["orig"], re.S)
            reason = om.group(1) if om else None
            if not in_scope(p, reason):
                continue
            where = "%s:%d" % (p, src.line_of(a["start"]))
            parsed = l1_parse(reason)
            if parsed is None:
                out.append("%s: L1: the `#[ignore]` form is `#[ignore = \"#11-render-constructs-in-dom-tree <cell>: passes once <receiver> lands\"]`" % where)
                continue
            cell, recv = parsed
            if not l1_cell_known(cell, cells):
                out.append("%s: L1: `%s` is not a cell of umbrella section 6" % (where, cell))
                continue
            err = l2_receiver(recv, cell, " ".join(cells.get(cell, [])), an.tracked_set)
            if err:
                out.append("%s: L2: %s" % (where, err))
            elif re.fullmatch(r"BX-[1-5]", recv) and l3_has_landed(recv, done):
                out.append("%s: L3: %s has landed: run the cell and remove the `#[ignore]`" % (where, recv))
    return out


# ---------------------------------------------------------------------------------------------------------------

def run(root, allowlist, umbrella=UMBRELLA, an=None):
    """(findings, info, status): status 0 clean, 1 findings. Raises ScanError for exit 2."""
    an = an or Analysis(root)
    rows = load_allowlist(allowlist)
    live_rows = rows or []
    findings = []
    for p in PATHS:
        if not any(t.startswith(p + "/") for t in an.tracked):
            findings.append("population path %s has no tracked file" % p)
    findings += diff_findings("produce", produce_hits(an), live_rows)
    findings += diff_findings("read", read_hits(an), live_rows)
    if rows is not None:
        findings += frozen_findings(rows)
    findings += cell_lint(an, root, umbrella, rows)
    findings += n1_findings(an)
    findings += ["%s:%d: N2: an alias of a marker type hides its reads" % (p, n) for p, n in n2_findings(an)]
    findings += n3_findings(an)
    info = ["info: %d production lines of the five paths name TreeRelation" % tree_relation_lines(an)]
    return findings, info, (1 if findings else 0)


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    opts = {"--root": DEFAULT_ROOT, "--allowlist": DEFAULT_ALLOWLIST, "--umbrella": UMBRELLA, "--census-out": None}
    census = False
    usage = ("usage: render_constructs_ratchet.py [--root DIR] [--allowlist FILE] [--umbrella FILE]\n"
             "       render_constructs_ratchet.py --reader-census [--root DIR] [--census-out FILE]")
    while argv:
        a = argv.pop(0)
        if a == "--reader-census":
            census = True
            continue
        if a not in opts or not argv:
            print(usage, file=sys.stderr)
            return 2
        opts[a] = argv.pop(0)
    try:
        if census:
            out = opts["--census-out"] or os.path.join(opts["--root"], CENSUS_DEFAULT_OUT)
            rows = run_reader_census(opts["--root"], out)
            print("render_constructs_ratchet: reader census, %d production lines in %d files -> %s" % (
                len(rows), len({r[0] for r in rows}), out))
            return 0
        findings, info, status = run(opts["--root"], opts["--allowlist"], opts["--umbrella"])
    except ScanError as e:
        print("render_constructs_ratchet: %s" % e, file=sys.stderr)
        return 2
    for l in info:
        print(l)
    for f in findings:
        print("FINDING: " + f)
    if findings:
        print("render_constructs_ratchet: %d finding(s)" % len(findings), file=sys.stderr)
    else:
        print("render_constructs_ratchet: ok")
    return status


if __name__ == "__main__":
    sys.exit(main())
