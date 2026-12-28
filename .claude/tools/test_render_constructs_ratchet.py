"""Tests for render_constructs_ratchet.py (runs in the `tools` job): the controls and mutants of
docs/plans/2026-12-render-constructs-bx0-census-ratchet.md, section 4.2.

The fixtures are scratch git repositories in a tempfile directory (no fixed path, no network). A control is a
function `c_*(m)` that raises AssertionError when the module `m` classifies a fixture wrongly; the control test
runs it on the real module, and each mutant test patches the module and requires the named control to fail. No skips.
"""
import collections
import contextlib
import importlib.util
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


mod = load(os.path.join(HERE, "render_constructs_ratchet.py"), "render_constructs_ratchet_under_test")
lexmod = load(os.path.join(REPO, "scripts", "rust_lex.py"), "rust_lex_under_test")
ALLOWLIST = mod.DEFAULT_ALLOWLIST
UMBRELLA = mod.UMBRELLA
LX = "crates/layout/x/src/lib.rs"  # one of the five paths
CZ = "crates/core/z/src/lib.rs"  # outside the five paths
CELLS = mod.CELLS_DIR + "bx3.rs"


def chk(cond, msg=""):
    if not cond:
        raise AssertionError(msg)


# --------------------------------------------------------------------------------------------- scratch repositories

UMB = """# fixture umbrella

| Cell | Setup | Required observable | Owner | Slice |
|---|---|---|---|---|
| C-gen | s | o; receivers BX-1 BX-3 BX-4 BX-5 | L3 | BX-3 |
| C-roots | s | the removed-element sub-case `#11-layout-box-retained-after-display-none` | L3 | BX-1 |
| C-ibp | s | IBP's plan as receiver | L3 | BX-4 |
"""
PLAN = "2026-12-fixture-plan"


def skeleton(extra=None, umbrella=UMB):
    files = {}
    for d in ("crates/layout/x", "crates/css/y", "crates/core/elidex-render", "crates/shell/elidex-shell", "crates/dom/elidex-a11y", "crates/core/z"):
        files[d + "/Cargo.toml"] = '[package]\nname = "p"\n'
        files[d + "/src/lib.rs"] = "//! fixture\n"
    files[UMBRELLA] = umbrella
    files["docs/plans/%s.md" % PLAN] = "# plan\n"
    files.update(extra or {})
    return files


def git_env():
    return {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}


class Scratch(unittest.TestCase):
    def repo(self, files):
        d = tempfile.mkdtemp(prefix="rcr-")
        self.addCleanup(shutil.rmtree, d, True)
        for p, text in files.items():
            os.makedirs(os.path.dirname(os.path.join(d, p)), exist_ok=True)
            with open(os.path.join(d, p), "w", encoding="utf-8") as f:
                f.write(text)
        for args in (["init", "-q"], ["add", "-A"]):
            subprocess.run(["git", "-C", d] + args, check=True, env=git_env(), capture_output=True)
        return d

    def allow(self, rows):
        d = tempfile.mkdtemp(prefix="rcr-al-")
        self.addCleanup(shutil.rmtree, d, True)
        p = os.path.join(d, "allow.tsv")
        if rows is not None:
            with open(p, "w", encoding="utf-8") as f:
                f.write("# header\n" + "".join("\t".join(r[:5]) + "\n" for r in rows))
        return p

    def exit_code(self, root, alist, umbrella=UMBRELLA):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = mod.main(["--root", root, "--allowlist", alist, "--umbrella", umbrella])
        return code, out.getvalue() + err.getvalue()


_REPO_AN = []


def repo_analysis():
    if not _REPO_AN:
        _REPO_AN.append(mod.Analysis(REPO))
    return _REPO_AN[0]


# --------------------------------------------------------------------------------------------------- the controls

def fx_hits(case, files, m=mod):
    d = case.repo(skeleton(files))
    an = m.Analysis(d)
    return m.produce_hits(an), m.read_hits(an), an


WRITE = "fn f(dom: &mut D) {\n    dom.append_child(a, b);\n}\n"


def c_prod(case, m=mod):
    p, _, _ = fx_hits(case, {LX: WRITE}, m)
    chk(len(p) == 1 and p[0].kind == "write" and p[0].text == "dom.append_child(a, b);", p)


def c_inline(case, m=mod):
    p, _, _ = fx_hits(case, {LX: "#[cfg(test)]\nmod t {\n    fn f(dom: &mut D) { dom.append_child(a, b); }\n}\n"}, m)
    chk(p == [], p)


def c_outline(case, m=mod):
    files = {LX: "#[cfg(test)]\nmod t;\n#[cfg(test)]\nmod nest;\nmod prod;\n",
             "crates/layout/x/src/t.rs": WRITE + "mod u;\n", "crates/layout/x/src/t/u.rs": WRITE,
             "crates/layout/x/src/nest.rs": "mod w;\n", "crates/layout/x/src/nest/w.rs": WRITE,
             "crates/layout/x/src/prod.rs": WRITE}
    p, _, _ = fx_hits(case, files, m)
    chk([h.path for h in p] == ["crates/layout/x/src/prod.rs"], p)


def c_path(case, m=mod):
    files = {LX: '#[cfg(test)]\n#[path = "../t_tests.rs"]\nmod t;\n', "crates/layout/x/t_tests.rs": WRITE}
    p, _, _ = fx_hits(case, files, m)
    chk(p == [], p)


def c_dir(case, m=mod):
    files = {"crates/layout/x/tests/a.rs": WRITE, "crates/layout/x/src/orphan.rs": WRITE}
    p, _, _ = fx_hits(case, files, m)
    chk([h.path for h in p] == ["crates/layout/x/src/orphan.rs"], p)


def c_name(case, m=mod):
    files = {LX: "mod hit_test;\n", "crates/layout/x/src/hit_test.rs": WRITE, "crates/layout/x/src/a_tests.rs": WRITE}
    p, _, _ = fx_hits(case, files, m)
    chk(sorted(h.path for h in p) == ["crates/layout/x/src/a_tests.rs", "crates/layout/x/src/hit_test.rs"], p)


def c_any(case, m=mod):
    code = ('#[cfg(any(test, feature = "x"))]\nmod a {\n    fn f() { dom.append_child(1, 2); }\n}\n'
            '#[cfg(not(test))]\nmod b {\n    fn f() { dom.append_child(3, 4); }\n}\n'
            '#[cfg(all(test, feature = "x"))]\nmod c {\n    fn f() { dom.append_child(5, 6); }\n}\n')
    p, _, _ = fx_hits(case, {LX: code}, m)
    chk(sorted(h.text for h in p) == ["fn f() { dom.append_child(1, 2); }", "fn f() { dom.append_child(3, 4); }"], p)


def c_fixtures(case, m=mod):
    code = ('#[cfg(feature = "fixtures")]\nmod fixture { fn f() { dom.append_child(1, 2); } }\n'
            '#[cfg(any(test, feature="fixtures",))]\nmod both { fn f() { dom.append_child(3, 4); } }\n'
            '#[cfg(any(feature = "fixtures", feature = "engine"))]\n'
            'fn live() { dom.append_child(5, 6); }\n')
    hits, _, _ = fx_hits(case, {LX: code}, m)
    chk([h.text for h in hits] == ["fn live() { dom.append_child(5, 6); }"], hits)


def c_item_extents(case, m=mod):
    """A `#[cfg(test)]` on a non-block item ends at its own `,` or its arm's block; a production write after it is live."""
    cases = {
        "arm with a block body": "    match x {\n        #[cfg(test)]\n        0 => { dom.append_child(t0, t0); }\n        _ => { let _ = dom.append_child(a, b); }\n    }\n",
        "arm with an expression body": "    match x {\n        #[cfg(test)]\n        0 => dom.append_child(t0, t0),\n        _ => { let _ = dom.append_child(a, b); }\n    }\n",
        "arm with a guard and a block body": "    match x {\n        #[cfg(test)]\n        Some(n) if n > 0 => { dom.append_child(t0, t0); }\n        _ => { let _ = dom.append_child(a, b); }\n    }\n",
        "struct field": "    let _ = S {\n        #[cfg(test)]\n        t: f(a, b),\n        p: { dom.append_child(a, b) },\n    };\n",
        "if statement": "    #[cfg(test)]\n    if x == 1 { dom.append_child(t0, t0); } else if x == 2 { dom.append_child(t1, t1); } else { dom.append_child(t2, t2); }\n    let _ = dom.append_child(a, b);\n",
        "match statement": "    #[cfg(test)]\n    match x { 0 => dom.append_child(t0, t0), _ => dom.append_child(t1, t1) }\n    let _ = dom.append_child(a, b);\n",
        "unsafe block statement": "    #[cfg(test)]\n    unsafe { dom.append_child(t0, t0); }\n    let _ = dom.append_child(a, b);\n",
        "array element": "    let _ = [\n        #[cfg(test)]\n        g(a, b),\n        { dom.append_child(a, b) },\n    ];\n",
        "brace macro statement": "    #[cfg(test)]\n    foo::bar! { dom.append_child(t0, t0); }\n    let _ = dom.append_child(a, b);\n",
        "labelled loop": "    #[cfg(test)]\n    'l: loop { dom.append_child(t0, t0); break 'l; }\n    let _ = dom.append_child(a, b);\n",
        "const block": "    #[cfg(test)]\n    const { dom.append_child(t0, t0); }\n    let _ = dom.append_child(a, b);\n",
    }
    for name, body in cases.items():
        p, _, _ = fx_hits(case, {LX: "fn f(x: u8, dom: &mut D) {\n" + body + "}\n"}, m)
        chk(len(p) == 1 and "append_child(a, b)" in p[0].text, "%s: %r" % (name, p))
    decls = {
        "struct field": "struct S {\n    #[cfg(test)]\n    t: u8,\n    p: u8,\n}\nfn g(dom: &mut D) { dom.append_child(a, b); }\n",
        "enum variant": "enum E {\n    #[cfg(test)]\n    T(u8, u8),\n    P,\n}\nfn g(dom: &mut D) { dom.append_child(a, b); }\n",
        "enum struct variant": "enum E {\n    #[cfg(test)]\n    T { a: u8 },\n    P,\n}\nfn g(dom: &mut D) { dom.append_child(a, b); }\n",
    }
    for name, code in decls.items():
        p, _, _ = fx_hits(case, {LX: code}, m)
        chk(len(p) == 1 and "append_child(a, b)" in p[0].text, "%s: %r" % (name, p))
    # a production write on the next line of the same scope, not only a later item
    code = "enum E {\n    #[cfg(test)]\n    T,\n    P = { dom.append_child(a, b); 1 },\n}\n"
    p, _, _ = fx_hits(case, {LX: code}, m)
    chk(len(p) == 1, p)
    # the test item itself stays test, including an arm's own block
    p, _, _ = fx_hits(case, {LX: "fn f(x: u8, dom: &mut D) {\n    match x {\n        #[cfg(test)]\n        0 | 1 => {\n            dom.append_child(t0, t0);\n            dom.remove_child(t0, t1);\n        }\n        _ => {}\n    }\n}\n"}, m)
    chk(p == [], p)


def c_lex(case, m=mod):
    code = ('#[cfg(test)]\nmod t {\n'
            '    fn a() { let _ = "{"; let _ = r#"}"#; let _ = \'{\'; /* { /* nested { */ } */ let _l: &\'a str = x; dom.append_child(t0, t0); }\n'
            '    fn b() { let _ = "}"; let _ = \'}\'; dom.append_child(t1, t1); }\n'
            '    fn c<\'a>(x: &\'a str) { dom.append_child(t2, t2); }\n}\n'
            'fn prod() {\n    dom.append_child(c, d);\n}\n')
    p, _, _ = fx_hits(case, {LX: code}, m)
    chk([h.text for h in p] == ["dom.append_child(c, d);"], p)


VERB_CASES = ("append_child insert_before insert_children_before insert_fragment_children insert_fragment_phases remove_child "
              "remove_children_reversed replace_child replace_child_phases adopt destroy_entity despawn_subtree begin_detached_fragment "
              "finish_detached_fragment attach_shadow attach_shadow_with_init clone_subtree clone_node_shallow attach_template_contents").split()


def c_verb(case, m=mod, verb=None):
    for v in ([verb] if verb else VERB_CASES):
        p, _, _ = fx_hits(case, {LX: "fn f() {\n    dom.%s(a, b);\n}\n" % v}, m)
        chk(len(p) == 1 and p[0].kind == "write", "verb %s: %r" % (v, p))


FORM_CASES = (
    ("create", "dom.create_element_with_owner(t, a, o);"), ("create", "dom.create_text_with_owner(s, o);"),
    ("create", "dom.create_comment(s);"), ("create", "dom.create_document_root();"), ("create", "dom.spawn_node(k);"),
    ("create", "world.spawn((a, b));"), ("mark", "w.insert(e, (AnonymousTableMarker, s));"),
    ("mark", "w.insert_one(e, PseudoElementMarker);"), ("content", "w.insert_one(e, TextContent(t));"),
    ("content", "dom.set_text_data(e, t);"), ("content", "dom.replace_text_data(e, 0, 1, t);"))


def c_forms(case, m=mod):
    for kind, line in FORM_CASES:
        p, _, _ = fx_hits(case, {LX: "fn f() {\n    %s\n}\n" % line}, m)
        chk([h.kind for h in p] == [kind], "%s: %r" % (line, p))


def c_read(case, m=mod):
    code = "fn f(dom: &D) {\n    let _ = dom.world().get::<&PseudoElementMarker>(c);\n    let _ = dom.world().get::<&crate::AnonymousTableMarker>(c);\n}\n"
    p, r, _ = fx_hits(case, {CZ: code}, m)
    chk(p == [] and len(r) == 2 and all(h.section == "read" for h in r), (p, r))


def c_query(case, m=mod):
    code = ("fn f(dom: &D) {\n    let _ = w.query::<(\n        Entity,\n        &PseudoElementMarker,\n    )>();\n"
            "    let _ = w.query_one::<&PseudoElementMarker>(e);\n    let _ = w.query::<&X>().with::<&PseudoElementMarker>();\n"
            "    type Q = Without<&PseudoElementMarker>;\n    let _ = w.get::<(&A, &PseudoElementMarker)>(e);\n}\n"
            "use crate::PseudoElementMarker;\npub struct PseudoElementMarker;\n")
    _, r, _ = fx_hits(case, {CZ: code}, m)
    chk(len(r) == 5 and len({h.line for h in r}) == 5, r)


def c_stmt(case, m=mod):
    code = "fn f() {\n    dom.world_mut()\n        .insert_one(\n            e,\n            PseudoElementMarker,\n        );\n    dom\n        .\nappend_child(a, b);\n}\n"
    p, _, _ = fx_hits(case, {LX: code}, m)
    kinds = sorted(h.kind for h in p)
    chk(kinds == ["mark", "write"], p)
    mark = [h for h in p if h.kind == "mark"][0]
    chk(mark.text == ".insert_one( e, PseudoElementMarker, );" and mark.line == 3, mark)
    chk([h for h in p if h.kind == "write"][0].text.startswith("append_child("), p)


def c_texture(case, m=mod):
    p, _, _ = fx_hits(case, {LX: "fn f() {\n    device.create_texture(&d);\n    dom.create_text_with_owner(s, o);\n}\n"}, m)
    chk([h.kind for h in p] == ["create"] and "create_text_with_owner" in p[0].text, p)


def c_ban(case, m=mod, which=None):
    d = case.repo(skeleton({
        LX: ('use elidex_ecs::EcsDom as D;\nuse x::append_child as w;\nfn f() {\n    let f = EcsDom::append_child;\n    EcsDom::append_child(&mut d, a, b);\n'
             '    let _ = "append_child";\n    paste::paste! { fn g() {} }\n}\n'),
        CZ: "use elidex_ecs::PseudoElementMarker as P;\ntype A = elidex_ecs::AnonymousTableMarker;\n"}))
    an = m.Analysis(d)
    if which in (None, "N1"):
        n1 = m.n1_findings(an)
        chk(len(n1) == 3 and not any(":6:" in x for x in n1), n1)
    if which in (None, "N3"):
        chk(len(m.n3_findings(an)) == 1, m.n3_findings(an))
    if which in (None, "N2"):
        chk(sorted(m.n2_findings(an)) == [(CZ, 1), (CZ, 2)], m.n2_findings(an))


def c_ban_string(case, m=mod):
    d = case.repo(skeleton({LX: 'fn f() {\n    let _ = "dom.append_child(a, b) paste!";\n    let _ = "create_element_x";\n}\n'}))
    an = m.Analysis(d)
    chk(m.n1_findings(an) == [] and m.n3_findings(an) == [] and m.produce_hits(an) == [], "a string is not code")


def c_ban_repo_n2(case, m=mod):
    chk(m.n2_findings(repo_analysis(), {"SubstitutionWriter"}) == [("crates/css/elidex-style/src/resolve/var_resolution/substitute.rs", 4)])
    chk(m.n2_findings(repo_analysis()) == [])


LBX_RE = re.compile(r"(/tests?/|/tests\.rs$|/tests_[^/:]*\.rs$|_tests\.rs$)")


def c_lbx(case, m=mod, an=None):
    an = an or repo_analysis()
    named = [p for p, s in an.srcs.items() if LBX_RE.search(p) and re.search(r"(?<![A-Za-z0-9_])(?:LayoutBox|BoxModel)(?![A-Za-z0-9_])", s.text)]
    chk(len(named) > 0, "the control population is empty")
    chk([p for p in named if p not in an.test_files] == [], [p for p in named if p not in an.test_files])


def c_repo(case, m=mod, an=None):
    an = an or repo_analysis()
    findings, info, status = m.run(REPO, ALLOWLIST, an=an)
    chk(status == 0 and findings == [], findings[:5])
    rows = m.load_allowlist(ALLOWLIST)
    if rows is None or not rows:
        chk(m.produce_hits(an) == [] and m.read_hits(an) == [], "no allowlist rows, yet live matches")
        return
    live = {(h.section, h.kind, h.path, h.text) for h in m.produce_hits(an) + m.read_hits(an)}
    for i in {r.id for r in rows}:
        chk(any((r.section, r.kind, r.path, r.text) in live for r in rows if r.id == i), "ID %s matches no live line" % i)


# ------------------------------------------------------------------------------------------------ run() fixtures

LX_TEXT = "dom.append_child(a, b);"
Z_TEXT = "let _ = d.world().get::<&PseudoElementMarker>(c);"
RUN_FILES = {LX: "fn f() {\n    %s\n}\n" % LX_TEXT, CZ: "fn g() {\n    %s\n}\n" % Z_TEXT}
RUN_FROZEN = {"W1": ("BX-4", (("produce", "write", LX_TEXT),)), "K1": ("BX-3", (("read", "read", Z_TEXT),))}
BASE_ROWS = [("produce", "W1", "write", LX, LX_TEXT), ("read", "K1", "read", CZ, Z_TEXT)]


def run_fx(case, files=None, rows=BASE_ROWS, frozen=RUN_FROZEN, m=mod, umbrella=UMB):
    d = case.repo(skeleton(files if files is not None else RUN_FILES, umbrella))
    al = case.allow(rows)
    with mock.patch.object(m, "FROZEN", frozen):
        findings, info, status = m.run(d, al)
    return findings, status


def c_run_clean(case, m=mod):
    f, st = run_fx(case, m=m)
    chk(st == 0 and f == [], f)


def c_stale(case, m=mod):
    f, st = run_fx(case, rows=BASE_ROWS + [("produce", "W1", "write", LX, LX_TEXT)], m=m)
    chk(st == 1 and any("stale row W1 (produce" in x and "delete it in this commit" in x for x in f), f)
    f, st = run_fx(case, rows=BASE_ROWS + [("read", "K1", "read", CZ, Z_TEXT)], m=m)
    chk(st == 1 and any("stale row K1 (read" in x for x in f), f)


def c_new(case, m=mod):
    f, st = run_fx(case, rows=BASE_ROWS[1:], m=m)
    chk(st == 1 and any(x.startswith("%s:2: new `write` match in section `produce`" % LX) and "Exit criterion (ruling, adopted)" in x for x in f), f)
    f, st = run_fx(case, rows=BASE_ROWS[:1], m=m)
    chk(st == 1 and any(x.startswith("%s:2: new `read` match in section `read`" % CZ) for x in f), f)


def c_section(case, m=mod):
    f, st = run_fx(case, rows=[BASE_ROWS[0], ("produce", "K1", "write", CZ, Z_TEXT)], m=m)
    chk(any("new `read` match in section `read`" in x for x in f) and any("stale row K1 (produce" in x for x in f), f)


def c_frozen_ids(case, m=mod):
    for new in ("W16", "K9"):
        f, st = run_fx(case, rows=BASE_ROWS + [("produce", new, "write", "p", "t")], m=m)
        chk(any("`%s` is not in the frozen set" % new in x for x in f), f)


K2_FILE = "fn g() {\n    let _ = a.get::<&PseudoElementMarker>(1);\n    let _ = b.get::<&PseudoElementMarker>(2);\n    let _ = b.get::<&PseudoElementMarker>(2);\n}\n"
K2_A, K2_B = "let _ = a.get::<&PseudoElementMarker>(1);", "let _ = b.get::<&PseudoElementMarker>(2);"
K2_FROZEN = {"K2": ("BX-3", (("read", "read", K2_A), ("read", "read", K2_B), ("read", "read", K2_B)))}
K2_ROWS = [("read", "K2", "read", CZ, t) for t in (K2_A, K2_B, K2_B)]


def c_count(case, m=mod):
    f, st = run_fx(case, files={CZ: K2_FILE}, rows=K2_ROWS, frozen=K2_FROZEN, m=m)
    chk(st == 0, f)  # the base itself: equal texts under one ID are legal
    f, st = run_fx(case, files={CZ: K2_FILE}, rows=K2_ROWS + [K2_ROWS[1]], frozen=K2_FROZEN, m=m)
    chk(any("stale row K2" in x for x in f), f)
    chk(any("ID K2 is not whole" in x for x in f), f)


def c_readd(case, m=mod):
    other = "let _ = c.get::<&PseudoElementMarker>(3);"
    files = {CZ: "fn g() {\n    %s\n    %s\n}\n" % (K2_B, other)}
    rows = [("read", "K2", "read", CZ, t) for t in (K2_B, other)]
    frozen = {"K2": ("BX-3", (("read", "read", K2_A), ("read", "read", K2_B)))}
    f, st = run_fx(case, files=files, rows=rows, frozen=frozen, m=m)
    chk(st == 1 and any("ID K2 is not whole" in x for x in f), f)


def c_move(case, m=mod):
    moved = "crates/layout/x/src/moved.rs"
    files = {LX: "mod moved;\n", moved: RUN_FILES[LX], CZ: RUN_FILES[CZ], "crates/core/z/src/zz.rs": ""}
    f, st = run_fx(case, files=files, rows=[("produce", "W1", "write", moved, LX_TEXT), BASE_ROWS[1]], m=m)
    chk(st == 0, f)
    zz = "crates/core/z/src/zz.rs"
    files = {LX: RUN_FILES[LX], CZ: "mod zz;\n", zz: RUN_FILES[CZ]}
    f, st = run_fx(case, files=files, rows=[BASE_ROWS[0], ("read", "K1", "read", zz, Z_TEXT)], m=m)
    chk(st == 0, f)
    f, st = run_fx(case, rows=[("produce", "W1", "write", LX, "dom.append_child(a, c);"), BASE_ROWS[1]], m=m)
    chk(st == 1, f)


# --------------------------------------------------------------------------------------------- cell lint fixtures

LINT_FROZEN = {"W1": ("BX-4", (("produce", "write", "t1"),)), "W12": ("BX-3", (("produce", "write", "t3"),))}
LINT_ROWS = [("produce", "W1", "write", "p", "t1", 1), ("produce", "W12", "write", "p", "t3", 2)]


def lint(case, attrs_in_cells=(), outside=(), rows=LINT_ROWS, m=mod):
    cells = "".join("%s\n#[test]\nfn t%d() {}\n" % (a, i) for i, a in enumerate(attrs_in_cells))
    out = "".join("%s\n#[test]\nfn o%d() {}\n" % (a, i) for i, a in enumerate(outside))
    files = {CELLS: cells, "crates/core/z/src/lib.rs": out, "crates/shell/elidex-shell/src/lib.rs": "mod render_constructs_cells;\n",
             mod.CELLS_DIR + "mod.rs": "mod bx3;\n"}
    d = case.repo(skeleton(files))
    an = m.Analysis(d)
    arows = None if rows is None else [mod.Row(*r) for r in rows]
    with mock.patch.object(m, "FROZEN", LINT_FROZEN), mock.patch.object(m, "PLAN_NAMES", {PLAN: "FXP"}):
        return m.cell_lint(an, d, UMBRELLA, arows), d


def ign(reason):
    return '#[ignore = "%s"]' % reason


def good(cell, recv):
    return ign("#11-render-constructs-in-dom-tree %s: passes once %s lands" % (cell, recv))


def c_cell(case, m=mod):
    umb = UMB.replace("IBP's plan as receiver", "FXP is the receiver")
    d_files = {CELLS: ""}
    cells = [good("C-gen", "BX-3"), good("C-roots", "#11-layout-box-retained-after-display-none"), good("C-ibp", "plan:" + PLAN)]
    body = "".join("%s\n#[test]\nfn t%d() {}\n" % (a, i) for i, a in enumerate(cells))
    d = case.repo(skeleton({CELLS: body, mod.CELLS_DIR + "mod.rs": "mod bx3;\n", "crates/shell/elidex-shell/src/lib.rs": "mod render_constructs_cells;\n",
                            "crates/core/z/src/lib.rs": '#[test]\n#[ignore = "measure"]\nfn m() {}\n'}, umbrella=umb))
    an = m.Analysis(d)
    with mock.patch.object(m, "FROZEN", LINT_FROZEN), mock.patch.object(m, "PLAN_NAMES", {PLAN: "FXP"}):
        f = m.cell_lint(an, d, UMBRELLA, [mod.Row(*r) for r in LINT_ROWS])
    chk(f == [], f)


def c_cell_unknown(case, m=mod):
    f, _ = lint(case, [good("C-nope", "BX-3")], m=m)
    chk(len(f) == 1 and "`C-nope` is not a cell" in f[0], f)
    f, _ = lint(case, [good("C-gen", "BX-6")], m=m)
    chk(len(f) == 1 and "L2" in f[0] and "BX-6" in f[0], f)
    f, _ = lint(case, [ign("#11-render-constructs-in-dom-tree C-gen")], m=m)
    chk(len(f) == 1 and "L1" in f[0], f)


def c_recv(case, m=mod, which=None):
    cases = {
        "slot": good("C-gen", "#11-nope"), "plan_missing": good("C-gen", "plan:2026-99-missing"),
        "slice": good("C-gen", "BX-2"), "plan_row": good("C-gen", "plan:" + PLAN)}
    for name, attr in cases.items():
        if which and name != which:
            continue
        f, _ = lint(case, [attr], m=m)
        chk(len(f) == 1 and "L2" in f[0], "%s: %r" % (name, f))


def c_scope(case, m=mod):
    typo = ign("#11-render-construct-in-dom-tree C-gen: passes once BX-3 lands")
    f, _ = lint(case, ["#[ignore]"], m=m)
    chk(len(f) == 1 and "L1" in f[0], ("bare in the cells directory", f))
    f, _ = lint(case, [typo], m=m)
    chk(len(f) == 1 and "L1" in f[0], ("typo in the cells directory", f))
    f, _ = lint(case, [], outside=[typo], m=m)
    chk(len(f) == 1 and "L1" in f[0], ("typo outside", f))
    f, _ = lint(case, [], outside=[ign("#11-rendr-constructs-in-dom-tree C-gen: passes once BX-3 lands"), ign("measure"), "#[ignore]"], m=m)
    chk(f == [], ("outside the lint", f))


def c_landed(case, m=mod):
    only_bx4 = [LINT_ROWS[0]]  # BX-3's rows are gone
    only_bx3 = [LINT_ROWS[1]]  # BX-4's rows are gone
    f, _ = lint(case, [good("C-gen", "BX-3")], rows=only_bx4, m=m)
    chk(len(f) == 1 and "L3: BX-3 has landed" in f[0], f)
    f, _ = lint(case, [good("C-gen", "BX-1")], rows=only_bx4, m=m)
    chk(len(f) == 1 and "L3: BX-1 has landed" in f[0], ("derived", f))
    f, _ = lint(case, [good("C-gen", "BX-4")], rows=only_bx3, m=m)
    chk(len(f) == 1 and "L3: BX-4 has landed" in f[0], f)
    f, _ = lint(case, [good("C-gen", "BX-5")], rows=[], m=m)
    chk(f == [], ("present and empty: BX-5 not landed", f))
    f, _ = lint(case, [good("C-gen", "BX-3")], rows=[], m=m)
    chk(len(f) == 1 and "L3" in f[0], f)
    f, _ = lint(case, [good("C-gen", "BX-5")], rows=None, m=m)
    chk(len(f) == 1 and "L3: BX-5 has landed" in f[0], ("file absent", f))
    f, _ = lint(case, [good("C-gen", "BX-3")], rows=LINT_ROWS, m=m)
    chk(f == [], ("nothing landed", f))


def c_landed_absent_rule1(case, m=mod):
    d = case.repo(skeleton({LX: WRITE}))
    with mock.patch.object(m, "FROZEN", {}):
        f, _, st = m.run(d, case.allow(None))
    chk(st == 1 and any("new `write` match" in x for x in f), f)


def c_exit2_mod(case, m=mod):
    d = case.repo(skeleton({LX: "mod missing;\n"}))
    code, out = case.exit_code(d, case.allow([]))
    chk(code == 2 and "missing" in out, (code, out))
    d = case.repo(skeleton())
    code, out = case.exit_code(d, case.allow([]))
    chk(code == 0, (code, out))


def c_exit2_umbrella(case, m=mod):
    for umb in ("# none\n", UMB + "\n" + UMB):
        d = case.repo(skeleton(umbrella=umb))
        code, out = case.exit_code(d, case.allow([]))
        chk(code == 2, (code, out))


def c_lex_eof(case, m=mod):
    for text in ('const S: &str = "open', 'const S: &str = r#"open', "const N: u8 = 1; /* open"):
        d = case.repo(skeleton({LX: text}))
        code, out = case.exit_code(d, case.allow([]))
        chk(code == 2 and LX in out, (code, out))


# ------------------------------------------------------------------------------------------------ the tests

# ---------------------------------------------------------------------------------- the reader census (memo 4.5)

TSV = os.path.join(REPO, mod.CENSUS_DEFAULT_OUT)
HIT_TEST = "crates/layout/elidex-layout/src/hit_test.rs"
# K1b and K6 removed three physical tree reads. Keep them out of both consumers.
RETIRED_POSITIONED_READS = (
    ("crates/layout/elidex-layout-block/src/paint_order.rs", "for child in dom.children_iter(entity) {"),
    ("crates/core/elidex-render/src/builder/walk.rs", "layer6.sort_by(|&a, &b| ctx.dom.tree_order_cmp(a, b));"),
    (HIT_TEST, "layer6.sort_by(|&a, &b| dom.tree_order_cmp(a, b));"),
)
# The eight remaining lines added in section 1.4, keyed by path and masked text so they can move.
WIDENING = (
    ("crates/css/elidex-style/src/walk.rs", "match dom.slot_expansion(entity) {"),
    ("crates/css/elidex-style/src/walk.rs", "let Some(root) = dom.get_shadow_root(host) else {"),
    ("crates/shell/elidex-shell/src/animation.rs", "if let Some(slot) = dom.current_assigned_slot(entity, false) {"),
    ("crates/shell/elidex-shell/src/animation.rs", "Some(dom.shadow_host(parent).unwrap_or(parent))"),
    ("crates/shell/elidex-shell/src/animation/frame.rs", "1 + dom.index_in_parent(entity).unwrap_or_default()"),
    ("crates/shell/elidex-shell/src/animation/frame.rs", "if dom.node_document(record.target) == Some(document) && dom.is_connected(record.target) {"),
    ("crates/shell/elidex-shell/src/content/iframe/lifecycle.rs", "pipeline.dom.for_each_uncapped_shadow_inclusive("),
    ("crates/shell/elidex-shell/src/content/scroll.rs", "if let Some(entity) = dom.find_by_id(root, fragment) {"),
)
CENSUS_FX = "crates/layout/x/src/hit_test.rs"


def census_fx(case, files, m=mod):
    d = case.repo(skeleton(files))
    rows, known = m.census_rows(m.Analysis(d))
    return rows, known


def c_census_fixture(case, m=mod):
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
    chk(got == [(2, "get_parent", "parent", "x", "hit", "-"),
                (5, "composed_children", "child", "x", "hit", "five-helper"),
                (8, "tree_order_cmp", "order", "x", "hit", "-"),
                (10, "composed_children_flat,composed_children", "child", "x", "hit", "five-helper"),
                (15, "get_first_child", "child", "x", "hit", "-"),
                (16, "parent_of_reached_child", "parent", "x", "hit", "-")], got)
    # a fn definition alone is a row with class `-`
    rows, _ = census_fx(case, {LX: "pub fn composed_children_flat(dom: &D) {}\nfn g(dom: &D) { dom.get_parent(e); }\n"}, m)
    chk([(r[1], r[6]) for r in rows] == [(1, "-"), (2, "-")], rows)
    # the families and crates
    files = {"crates/css/y/src/lib.rs": "fn f() { dom.get_parent(e); }\n", "crates/dom/elidex-a11y/src/lib.rs": "fn f() { dom.get_parent(e); }\n",
             "crates/core/elidex-render/src/lib.rs": "fn f() { dom.get_parent(e); }\n", "crates/shell/elidex-shell/src/lib.rs": "fn f() { dom.get_parent(e); }\n",
             LX: "fn f() { dom.get_parent(e); }\n"}
    rows, _ = census_fx(case, files, m)
    # the css fixture crate is not `elidex-style`: crates/css/y is outside the census paths
    chk(sorted((r[0], r[5]) for r in rows) == sorted([("crates/dom/elidex-a11y/src/lib.rs", "a11y"), ("crates/core/elidex-render/src/lib.rs", "paint"),
                                                      ("crates/shell/elidex-shell/src/lib.rs", "shell"), (LX, "layout")]), rows)


def c_census_repo(case, m=mod, an=None):
    an = an or repo_analysis()
    rows, known = m.census_rows(an)
    by_key = {}
    for path, line, names, text, _ in m.reader_census_lines(an):
        by_key.setdefault((path, text), []).append(line)
    chk(len(rows) > 0 and len({(r[0], r[1]) for r in rows}) == len(rows), "rows are one per line")
    # the 13 remaining known members (#1062 took some; the painter takes the columns' axis from their container, not
    # from a walk up the tree), the 3 accessibility lines and the 5 hit-result consumers: each once
    for cls, path, text in m.KNOWN_MEMBERS:
        chk(len(by_key.get((path, text), [])) == 1, "known member %s %s %r: %r" % (cls, path, text, by_key.get((path, text))))
    classes = collections.Counter(c for c, _, _ in m.KNOWN_MEMBERS)
    chk([classes[c] for c in ("raw-child", "is-root", "membership-walk")] == [3, 6, 4], classes)
    chk(classes["accessibility"] == 3 and classes["hit-result-consumer"] == 5, classes)
    chk(sum(known.values()) == len(m.KNOWN_MEMBERS), known)
    for path, text in RETIRED_POSITIONED_READS:
        chk((path, text) not in by_key, "retired positioned read %s %r" % (path, text))
    # the eight remaining widening lines of section 1.4
    for path, text in WIDENING:
        chk(len(by_key.get((path, text), [])) == 1, "widening line %s %r: %r" % (path, text, by_key.get((path, text))))
    # no line of a `#[cfg(test)]` item: hit_test.rs's test module is the named case
    ht = an.srcs[HIT_TEST]
    opens = [ht.line_of(a["start"]) for a in ht.attrs if ht.cfg_is_test(a["body"])]
    chk(opens, "hit_test.rs has no #[cfg(test)] item")
    chk([r for r in rows if r[0] == HIT_TEST and r[1] >= min(opens)] == [], "a line of hit_test.rs's test module is in the census")
    for r in rows:
        s = an.srcs[r[0]]
        chk(r[0] not in an.test_files and not s.in_test(s.nl[r[1] - 2] + 1 if r[1] > 1 else 0), r)
    chk({r[3] for r in rows} <= {"child", "parent", "order"}, {r[3] for r in rows})
    chk({r[5] for r in rows} <= set(m.CENSUS_FAMILIES), {r[5] for r in rows})


def c_census_tsv(case):
    with open(TSV, encoding="utf-8") as f:
        lines = f.read().splitlines()
    head = [l for l in lines if l.startswith("#")]
    body = [l for l in lines if not l.startswith("#")]
    chk(any(re.fullmatch(r"# measured at: [0-9a-f]{40}( .*)?", l) for l in head), "the header carries no head sha")
    chk(body[0].split("\t") == list(mod.CENSUS_COLUMNS), body[0])
    rows = [l.split("\t") for l in body[1:]]
    chk(rows and all(len(r) == 7 for r in rows), "a row has not seven columns")
    n = int(re.search(r"# counts: (\d+) production lines in (\d+) files", "\n".join(head)).group(1))
    chk(n == len(rows), (n, len(rows)))
    chk(len({(r[0], r[1]) for r in rows}) == len(rows), "a (path, line) repeats")
    chk({r[3] for r in rows} <= {"child", "parent", "order"} and {r[5] for r in rows} <= set(mod.CENSUS_FAMILIES), "an unknown direction or family")
    # The pinned TSV predates #1062. Only the live census loses the block root check.
    known = collections.Counter(r[6] for r in rows)
    chk(known["raw-child"] == 6 and known["is-root"] == 7 and known["membership-walk"] == 5 and known["accessibility"] == 3
        and known["hit-result-consumer"] == 5, known)
    chk(not [r for r in rows if r[0] == HIT_TEST and int(r[1]) >= 277], "a line of hit_test.rs's test module is in the TSV")
    tracked = set(mod.git_tracked(REPO))
    # BF-1 removed this file after the pinned measurement. Check the exact
    # retired rows even in a shallow checkout without the measurement commit.
    retired = "crates/layout/elidex-layout/src/layout/anonymous_table.rs"
    missing = [tuple(r) for r in rows if r[0] not in tracked]
    expected = [(retired, line, accessor, "child", "elidex-layout", "layout", "five-helper")
                for line, accessor in (("44", "composed_children_flat"), ("62", "composed_children_flat"),
                                       ("84", "composed_children_flat"), ("104", "composed_children"),
                                       ("113", "composed_children_flat"))]
    chk(missing == expected, ("unexpected untracked census rows", missing))


def c_census_cli(case):
    d = case.repo(skeleton({LX: "fn f(dom: &D) { dom.get_parent(e); }\n"}))
    out = os.path.join(tempfile.mkdtemp(prefix="rcr-out-"), "c.tsv")
    case.addCleanup(shutil.rmtree, os.path.dirname(out), True)
    o, e = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(o), contextlib.redirect_stderr(e):
        code = mod.main(["--reader-census", "--root", d, "--census-out", out])
    chk(code == 0, (code, e.getvalue()))
    with open(out, encoding="utf-8") as f:
        text = f.read()
    chk("\t".join(mod.CENSUS_COLUMNS) in text and "%s\t2\tget_parent" % LX not in text and "%s\t1\tget_parent\tparent\tx\tlayout\t-" % LX in text, text)
    # the default output is under the root
    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
        chk(mod.main(["--reader-census", "--root", d]) == 0, "default output")
    chk(os.path.exists(os.path.join(d, mod.CENSUS_DEFAULT_OUT)), "the default output is not under the root")
    # an unresolved `mod x;` is exit 2, here as in the ratchet
    d2 = case.repo(skeleton({LX: "mod missing;\n"}))
    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
        chk(mod.main(["--reader-census", "--root", d2, "--census-out", out]) == 2, "unresolved mod")


class Controls(Scratch):
    def test_C_prod(self): c_prod(self)
    def test_C_inline(self): c_inline(self)
    def test_C_outline(self): c_outline(self)
    def test_C_path(self): c_path(self)
    def test_C_dir(self): c_dir(self)
    def test_C_name(self): c_name(self)
    def test_C_any(self): c_any(self)
    def test_C_fixtures(self): c_fixtures(self)
    def test_C_lex(self): c_lex(self)
    def test_C_item_extents(self): c_item_extents(self)

    def test_production_arm_after_test_control_expression(self):
        code = """fn f(b: bool) {
            match b {
                #[cfg(test)]
                true => if check(b) { dom.remove_child(t, t); } else { dbg!(b); }
                _ => {
                    let _ = dom.append_child(p, c);
                    let _ = dom.world().get::<&PseudoElementMarker>(c);
                }
            }
        }"""
        p, r, _ = fx_hits(self, {LX: code})
        self.assertEqual([h.text for h in p], ["let _ = dom.append_child(p, c);"])
        self.assertEqual(len(r), 1)

    def test_content_binding_and_mutation(self):
        for code in ("fn f(t: TextContent) { w.insert_one(e, t); }",
                     "fn f() { let t: TextContent = value; w.insert(e, (t, x)); }",
                     "fn f() { w.get::<&mut elidex_ecs::TextContent>(e); }"):
            p, _, _ = fx_hits(self, {LX: code})
            self.assertEqual([h.kind for h in p], ["content"], code)
    def test_style_output_of_text_is_a_content_write(self):
        for code in ("dom.put_style_output(e, TextContent(t));", "dom.put_style_output::<TextContent>(e, t);",
                     "dom.edit_style_output(e, |t: &mut TextContent| *t = v);",
                     "dom.edit_style_output(e, |t| *t = TextContent(v));",
                     "dom.edit_style_output::<elidex_ecs::TextContent>(e, f);", "dom.take_style_output::<TextContent>(e);"):
            p, _, _ = fx_hits(self, {LX: "fn f() {\n    %s\n}\n" % code})
            self.assertEqual([h.kind for h in p], ["content"], code)

    def test_other_style_outputs_are_not_counted(self):
        for code in ("dom.put_style_output(e, style.clone());", "dom.put_style_output::<ComputedStyle>(e, s);",
                     "dom.put_style_output(e, ListItemMarker(t));", "dom.take_style_output::<ListItemMarker>(e);",
                     "dom.edit_style_output(e, |s: &mut ComputedStyle| s.overflow_x = v);"):
            p, _, _ = fx_hits(self, {LX: "fn f() {\n    %s\n}\n" % code})
            self.assertEqual(p, [], code)

    def test_C_verb(self): c_verb(self)
    def test_C_forms(self): c_forms(self)
    def test_enum_value_is_a_read_but_declaration_is_not(self):
        code = "pub enum PseudoElementMarker { Before, After }\nfn f() { let _ = PseudoElementMarker::After; }\n"
        _, reads, _ = fx_hits(self, {CZ: code}, mod)
        self.assertEqual([h.line for h in reads], [2])

    def test_C_read(self): c_read(self)
    def test_C_query(self): c_query(self)
    def test_C_stmt(self): c_stmt(self)
    def test_C_texture(self): c_texture(self)
    def test_C_ban(self): c_ban(self)
    def test_C_ban_string(self): c_ban_string(self)
    def test_C_ban_repo_n2(self): c_ban_repo_n2(self)
    def test_C_lbx(self): c_lbx(self)
    def test_C_repo(self): c_repo(self)
    def test_C_census_fixture(self): c_census_fixture(self)
    def test_C_census_repo(self): c_census_repo(self)
    def test_C_census_tsv(self): c_census_tsv(self)
    def test_C_census_cli(self): c_census_cli(self)
    def test_C_cell(self): c_cell(self)
    def test_C_cell_findings(self): c_cell_unknown(self); c_recv(self); c_scope(self); c_landed(self)
    def test_C_run(self): c_run_clean(self); c_stale(self); c_new(self); c_section(self); c_frozen_ids(self)
    def test_C_count_readd_move(self): c_count(self); c_readd(self); c_move(self)
    def test_rule1_with_the_file_absent(self): c_landed_absent_rule1(self)
    def test_M_exit2(self): c_exit2_mod(self); c_exit2_umbrella(self)

    def test_T_plan_names(self):
        with open(os.path.join(REPO, mod.UMBRELLA), encoding="utf-8") as f:
            lines = f.read().split("\n")
        tracked = mod.git_tracked(REPO)
        for stem, short in mod.PLAN_NAMES.items():
            self.assertIn("docs/plans/%s.md" % stem, tracked)
            self.assertTrue(any(stem in l and re.search(r"(?<![A-Za-z0-9_])%s(?![A-Za-z0-9_])" % re.escape(short), l) for l in lines), stem)

    def test_T_lex_eof(self):
        for text, kind in (('let a = "x"; let s = "open', "string"), ('let a = "x"; let s = r#"open', "raw_string"), ('let a = "x"; /* open', "block_comment")):
            with self.assertRaises(lexmod.UnterminatedSpan) as cm:
                lexmod.rust_spans(text)
            self.assertEqual((cm.exception.kind, cm.exception.line), (kind, 1))
            self.assertEqual([k for k, _, _ in cm.exception.spans], ["string"])
        c_lex_eof(self)

    def test_T_lex_rust_literals_same_as_before(self):
        sys.path.insert(0, os.path.join(REPO, "scripts"))
        try:
            import test_ci_paths_complement as t  # noqa: PLC0415
        finally:
            sys.path.pop(0)
        for text in ('f("a");\nlet s = "open', 'f("a");\nlet s = r#"open', 'f("a");\n/* open'):
            self.assertEqual([lit for lit, _, _ in t.rust_literals(text)], ["a"])

    def test_C_cell_repo(self):
        with open(os.path.join(REPO, mod.UMBRELLA), encoding="utf-8") as f:
            cells, rows = mod.cell_table(f.read(), mod.UMBRELLA)
        self.assertEqual((len(cells), rows), (49, 50))
        self.assertIn("C-title", cells)
        self.assertEqual(len(cells["C-anim-sample-none"]), 2)
        self.assertEqual(len(cells["C-title"]), 1)

    def test_cell_table_header_is_found_by_its_row_not_a_heading(self):
        cells, _ = mod.cell_table("## anything\n\n" + UMB, "u")
        self.assertEqual(list(cells), ["C-gen", "C-roots", "C-ibp"])

    def test_the_allowlist_shape(self):
        base = [entry for _, entries in FROZEN_LITERAL.values() for entry in entries]
        self.assertEqual((len(base), sum(s == "produce" for s, _, _ in base),
                          sum(s == "read" for s, _, _ in base)), (29, 12, 17))
        rows = mod.load_allowlist(ALLOWLIST) or []
        for key in {row.id for row in rows}:
            self.assertCountEqual([(r.section, r.kind, r.text) for r in rows if r.id == key],
                                  FROZEN_LITERAL[key][1])


# T-frozen: the base map as a literal, held apart from the checker's: id -> (deleting slice, [(section, kind, text)]).
FROZEN_LITERAL = {
    "W1": ("BX-4", [
        ('produce', 'write', 'let inserted = dom.insert_children_before(wrapper, &members, reference);'),
    ]),
    "W2": ("BX-4", [
        ('produce', 'write', 'if !dom.insert_children_before(home, &[wrapper], reference) {'),
    ]),
    "W3": ("BX-4", [
        ('produce', 'write', 'let _ = dom.destroy_entity(wrapper);'),
    ]),
    "W12": ("BX-3", [
        ('produce', 'write', 'if dom.world().get::<&PseudoElementMarker>(child).is_ok() && !dom.destroy_entity(child) {'),
        ('read', 'read', 'if dom.world().get::<&PseudoElementMarker>(child).is_ok() && !dom.destroy_entity(child) {'),
    ]),
    "W13": ("BX-3", [
        ('produce', 'write', 'let _ = dom.insert_before(entity, pe_entity, fc);'),
    ]),
    "W14": ("BX-3", [
        ('produce', 'write', 'let _ = dom.append_child(entity, pe_entity);'),
    ]),
    "W15": ("BX-3", [
        ('produce', 'write', 'let _ = dom.append_child(entity, pe_entity);'),
    ]),
    "E1": ("BX-4", [
        ('produce', 'create', 'let wrapper = dom.create_element_with_owner(tag, Attributes::default(), owner);'),
        ('produce', 'mark', '.insert(wrapper, (AnonymousTableMarker, style));'),
        ('read', 'read', 'dom.world().get::<&AnonymousTableMarker>(node).is_ok()'),
    ]),
    "E4": ("BX-3", [
        ('produce', 'create', 'let pe_entity = dom.create_text_with_owner(String::new(), owner);'),
        ('produce', 'mark', 'let _ = dom.world_mut().insert_one( pe_entity, match pseudo { PseudoElement::Before => PseudoElementMarker::Before, PseudoElement::After => PseudoElementMarker::After, }, );'),
    ]),
    "E5": ("BX-3", [
        ('produce', 'content', 'dom.put_style_output(entity, TextContent(text.into()));'),
        ('read', 'read', 'if dom.world().get::<&PseudoElementMarker>(entity).is_ok() {'),
    ]),
    "K1": ("BX-3", [
        ('read', 'read', '.get::<&crate::PseudoElementMarker>(child)'),
    ]),
    "K2": ("BX-3", [
        ('read', 'read', '&& self.world.get::<&PseudoElementMarker>(child).is_err()'),
        ('read', 'read', '&& self.world.get::<&PseudoElementMarker>(child).is_err()'),
        ('read', 'read', ') && self.world.get::<&PseudoElementMarker>(node).is_err()'),
    ]),
    "K3": ("BX-3", [
        ('read', 'read', 'if self.world.get::<&PseudoElementMarker>(child).is_ok() || self.is_shadow_root(child) {'),
        ('read', 'read', 'if self.world.get::<&PseudoElementMarker>(child).is_ok() || self.is_shadow_root(child) {'),
    ]),
    "K4": ("BX-3", [
        ('read', 'read', 'if self.world.get::<&crate::PseudoElementMarker>(child).is_ok() {'),
    ]),
    "K5": ("BX-3", [
        ('read', 'read', 'dom.world().get::<&PseudoElementMarker>(entity).is_ok()'),
    ]),
    "K6": ("BX-3", [
        ('read', 'read', 'let generated = dom.world().get::<&PseudoElementMarker>(child).is_ok();'),
        ('read', 'read', '} else if dom.world().get::<&PseudoElementMarker>(child).is_ok() {'),
        ('read', 'read', 'if dom.world().get::<&PseudoElementMarker>(entity).is_ok() {'),
    ]),
    "K7": ("BX-3", [
        ('read', 'read', 'self.world.get::<&crate::PseudoElementMarker>(node).is_ok()'),
    ]),
    "K8": ("BX-3", [
        ('read', 'read', '.get::<&elidex_ecs::PseudoElementMarker>(node)'),
    ]),
    "P1": ("BX-3", [
        ('read', 'read', 'if let Ok(marker) = dom.world().get::<&PseudoElementMarker>(child) {'),
    ]),
}


def frozen_norm(frozen):
    return {i: (sl, sorted(rows)) for i, (sl, rows) in frozen.items()}


def c_frozen_literal(frozen):
    chk(frozen_norm(frozen) == frozen_norm(FROZEN_LITERAL), "FROZEN differs from the base literal")


class Frozen(unittest.TestCase):
    def test_T_frozen(self):
        c_frozen_literal(mod.FROZEN)

    def test_T_frozen_mutants(self):
        import copy
        for what in ("add an ID", "add a row", "drop a row", "edit a text"):
            f = copy.deepcopy(mod.FROZEN)
            if what == "add an ID":
                f["W16"] = ("BX-4", (("produce", "write", "x"),))
            elif what == "add a row":
                f["K1"] = ("BX-3", f["K1"][1] + (("read", "read", "x"),))
            elif what == "drop a row":
                f["K2"] = ("BX-3", f["K2"][1][:-1])
            else:
                f["W1"] = ("BX-4", (("produce", "write", "let _ = dom.append_child(wrapper, kid);"),))
            with self.assertRaises(AssertionError, msg=what):
                c_frozen_literal(f)


# --------------------------------------------------------------------------------------------------- the mutants

def regex_without(verb):
    return re.compile(r"\.\s*(%s)\s*\(" % "|".join(v for v in mod.WRITER_VERBS if v != verb))


class Mutants(Scratch):
    def red(self, control, *a, **kw):
        """The control fails: a wrong classification, or a scan that stops (ScanError)."""
        with self.assertRaises((AssertionError, mod.ScanError)):
            control(self, *a, **kw)

    def test_M_extent(self):
        with mock.patch.object(mod.Src, "cfg_is_test", lambda self, body: False):
            self.red(c_inline)
            self.red(c_outline)
            with self.assertRaises((AssertionError, mod.ScanError)):
                c_repo(self, an=mod.Analysis(REPO))

    def test_M_item_extent(self):
        """The old rule: a non-block item runs to the next `;` or the enclosing closer, past its own `,` and arm."""
        def old_skip(self, pos, block):
            while True:
                m = re.compile(r"[;{(\[})\]]").search(self.masked, pos)
                if m is None:
                    return len(self.masked)
                i = m.start()
                c = self.masked[i]
                if c in "([" or (c == "{" and not block):
                    pos = self.pairs[i] + 1
                elif c == "{":
                    return self.pairs[i] + 1
                elif c == ";":
                    return i + 1
                else:
                    return i

        c_item_extents(self)
        with mock.patch.object(mod.Src, "_skip_item", old_skip), \
                mock.patch.object(mod.Src, "_skip_control", lambda self, pos: old_skip(self, pos, False)):
            self.red(c_item_extents)
            for body in ("    match x {\n        #[cfg(test)]\n        0 => { f(); }\n        _ => { dom.append_child(a, b); }\n    }\n",
                         "    match x {\n        #[cfg(test)]\n        0 => f(),\n        _ => { dom.append_child(a, b); }\n    }\n"):
                p, _, _ = fx_hits(self, {LX: "fn f(x: u8, dom: &mut D) {\n" + body + "}\n"})
                chk(p == [], "the old rule hides the later write: %r" % p)

    def test_M_census(self):
        """Mutants of the census: each turns its control red."""
        c_census_fixture(self)
        with mock.patch.object(mod.Src, "cfg_is_test", lambda self, body: False):
            self.red(c_census_fixture)
        with mock.patch.object(mod.Src, "cfg_is_test", lambda self, body: False):
            self.red(c_census_repo, an=mod.Analysis(REPO))
        # a census over the unmasked text counts the comment and the string
        with mock.patch.object(mod.lex, "mask", lambda text, spans: text):
            self.red(c_census_fixture)
        # dropping one accessor from the expression
        names = [n for n in mod._PREFIXED if n != "get_parent"]
        with mock.patch.object(mod, "READER_RE", re.compile(r"[.:]\s*(%s)\s*\(|(?<![A-Za-z0-9_])(%s)\s*\(" % ("|".join(names), "|".join(mod._BARE_HELPERS)))):
            self.red(c_census_fixture)
            self.red(c_census_repo)
        # a known member whose text no longer matches is a red control, not a silent `-`
        moved = tuple((c, p, t + " ") for c, p, t in mod.KNOWN_MEMBERS[:1]) + mod.KNOWN_MEMBERS[1:]
        with mock.patch.object(mod, "KNOWN_MEMBERS", moved):
            self.red(c_census_repo)
        # every direction by name: a different direction map is a red control
        with mock.patch.dict(mod.READER_ACCESSORS, {"get_parent": "child"}):
            self.red(c_census_fixture)
        # the census paths: the `crates/css` of the ratchet instead of `elidex-style` adds rows
        with mock.patch.object(mod, "CENSUS_PATHS", ("crates/css",) + mod.CENSUS_PATHS[1:]):
            self.red(c_census_fixture)

    def test_M_path(self):
        orig = mod.Src._mods

        def no_path(self):
            out = orig(self)
            for m in out:
                m["path"] = None
            return out

        with mock.patch.object(mod.Src, "_mods", no_path):
            self.red(c_path)

    def test_M_name(self):
        orig = mod.Analysis.prod_files
        with mock.patch.object(mod.Analysis, "prod_files", lambda self, prefixes=None, pattern=None: (s for s in orig(self, prefixes, pattern) if "test" not in s.path)):
            self.red(c_name)

    def test_M_fixtures(self):
        original = mod._pred_is_test
        with mock.patch.object(mod, "_pred_is_test", lambda p: '"fixtures"' in p or original(p)):
            self.red(c_fixtures)

    def test_M_any(self):
        orig = mod._pred_is_test
        with mock.patch.object(mod, "_pred_is_test", lambda p: p.strip().startswith("any(") or orig(p)):
            self.red(c_any)

    def test_M_verb(self):
        for v in mod.WRITER_VERBS:
            with mock.patch.object(mod, "WRITER_RE", regex_without(v)):
                self.red(c_verb, verb=v)
                c_verb(self, verb=next(x for x in mod.WRITER_VERBS if x != v))  # the others still match

    def test_M_stale_M_new_M_section_M_frozen(self):
        with mock.patch.object(mod, "diff_findings", lambda section, hits, rows: []):
            self.red(c_stale)
            self.red(c_new)
            self.red(c_section)
        with mock.patch.object(mod, "frozen_findings", lambda rows: []):
            self.red(c_frozen_ids)

    def test_M_count_and_M_readd(self):
        with mock.patch.object(mod, "frozen_findings", lambda rows: []):
            self.red(c_count)  # with rule 3 removed only the stale finding remains
            self.red(c_readd)

        def count_rule(rows):  # rev 3: an ID is whole when its row count equals FROZEN's
            import collections
            n = collections.Counter(r.id for r in rows)
            return ["ID %s is not whole" % i for i in n if i in mod.FROZEN and n[i] != len(mod.FROZEN[i][1])]

        with mock.patch.object(mod, "frozen_findings", count_rule):
            self.red(c_readd)

    def test_M_read_scope(self):
        five = re.compile(r"crates/(?:layout|css|core/elidex-render|shell|dom/elidex-a11y)/(?:.*/)?src/.+\.rs$")
        with mock.patch.object(mod, "SRC_RE", five):
            self.red(c_read)
            with self.assertRaises((AssertionError, mod.ScanError)):
                c_repo(self, an=mod.Analysis(REPO))

    def test_M_cell(self):
        with mock.patch.object(mod, "l1_cell_known", lambda cell, cells: True):
            self.red(c_cell_unknown)
        with mock.patch.object(mod, "l1_parse", lambda reason: ("C-gen", "BX-3")):
            self.red(c_cell_unknown)

    def test_M_recv(self):
        with mock.patch.object(mod, "l2_receiver", lambda *a: None):
            for which in ("slot", "plan_missing", "slice", "plan_row"):
                self.red(c_recv, which=which)
        with mock.patch.object(mod, "l2_plan_binds", lambda short, row: True):
            self.red(c_recv, which="plan_row")

    def test_M_scope(self):
        exact = lambda path, reason: reason is not None and reason.startswith("#11-render-constructs-in-dom-tree")  # noqa: E731
        plural = lambda path, reason: path.startswith(mod.CELLS_DIR) or (reason is not None and "render-constructs" in reason)  # noqa: E731
        with mock.patch.object(mod, "in_scope", exact):
            self.red(c_scope)
        with mock.patch.object(mod, "in_scope", plural):
            self.red(c_scope)

    def test_M_landed(self):
        with mock.patch.object(mod, "l3_has_landed", lambda recv, done: False):
            self.red(c_landed)
        orig = mod.landed

        def rev3(rows):  # "no row means BX-5"
            d = orig(rows)
            return d | ({"BX-5"} if rows is not None and not rows else set())

        with mock.patch.object(mod, "landed", rev3):
            self.red(c_landed)

    def test_M_query(self):
        orig = mod.read_hits
        with mock.patch.object(mod, "read_hits", lambda an: [h for h in orig(an) if re.search(r"get|satisfies|has|With", h.text)]):
            self.red(c_query)

    def test_M_stmt(self):
        verbs = "|".join(mod.WRITER_VERBS)
        with mock.patch.object(mod, "WRITER_RE", re.compile(r"\.[ \t]*(%s)[ \t]*\(" % verbs)):
            self.red(c_stmt)
        with mock.patch.object(mod.Src, "key_text", lambda self, a, b: mod.collapse(self.text.split("\n")[self.line_of(a) - 1])):
            self.red(c_stmt)

    def test_M_texture(self):
        rev = re.compile(r"create_(?:element|text|comment|document)[_a-z]*\(|spawn_node[_a-z]*\(|\.spawn\(")
        with mock.patch.object(mod, "CREATOR_RE", rev):
            self.red(c_texture)

    def test_M_ban(self):
        for which, fn in (("N1", "n1_findings"), ("N3", "n3_findings")):
            with mock.patch.object(mod, fn, lambda an: []):
                self.red(c_ban, which=which)
        with mock.patch.object(mod, "n2_findings", lambda an, names=mod.MARKERS: []):
            self.red(c_ban, which="N2")
            self.red(c_ban_repo_n2)
        # without string masking N1 reads the strings
        orig = lexmod.mask

        def comments_only(text, spans):
            return orig(text, [s for s in spans if "comment" in s[0]])

        with mock.patch.object(mod.lex, "mask", comments_only):
            self.red(c_ban_string)
            with self.assertRaises((AssertionError, mod.ScanError)):
                c_repo(self, an=mod.Analysis(REPO))

    def test_M_exit2(self):
        orig = mod.Analysis._resolve

        def skip_unresolved(self, f, owning, m):
            try:
                return orig(self, f, owning, m)
            except mod.ScanError:
                return "unresolved.txt", False

        with mock.patch.object(mod.Analysis, "_resolve", skip_unresolved):
            self.red(c_exit2_mod)
        orig_table = mod.cell_table

        def lenient(text, umbrella):
            try:
                return orig_table(text, umbrella)
            except mod.ScanError:
                return {}, 0

        with mock.patch.object(mod, "cell_table", lenient):
            self.red(c_exit2_umbrella)

    def test_T_lex_eof_mutant(self):
        def silent(text):
            try:
                return lexmod.rust_spans(text)
            except lexmod.UnterminatedSpan as e:
                return e.spans

        with mock.patch.object(mod.lex, "rust_spans", silent):
            self.red(c_lex_eof)


if __name__ == "__main__":
    unittest.main()
