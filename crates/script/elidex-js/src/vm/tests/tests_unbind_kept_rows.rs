//! The rows behind held collections, `TreeWalker`s and 2D contexts across
//! `unbind`, the document release and GC. What a bind, a release or a GC does to
//! them comes from no specification (VM-defined).

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use std::fmt::Write as _;

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_script_session::SessionCore;
use elidex_web_canvas::Canvas2dContext;

use super::super::test_helpers::{bind_vm, count_wrapper_kind, eval_str};
use super::super::value::{JsValue, ObjectKind};
use super::super::wrapper_intern::WrapperKind;
use super::super::Vm;

/// Name, JS expression, expected value. An expected value that starts with `!`
/// names the thrown error and matches by prefix.
pub(super) type Rows<'a> = &'a [(&'a str, &'a str, &'a str)];

/// Evaluate every row, also after one throws; the values joined by U+0001.
pub(super) fn eval_rows(vm: &mut Vm, rows: Rows<'_>) -> String {
    let mut js = String::from(
        "(() => { const out = []; const row = (f) => { try { out.push(String(f())); } \
         catch (e) { out.push('!' + e.name + ': ' + e.message); } };",
    );
    for (_, expr, _) in rows {
        let _ = write!(js, " row(() => ({expr}));");
    }
    js.push_str(" return out.join('\\u0001'); })()");
    eval_str(vm, &js)
}

/// Compare every row and report them all.
#[track_caller]
pub(super) fn compare(what: &str, rows: Rows<'_>, out: &str) {
    let actual: Vec<&str> = out.split('\u{1}').collect();
    assert_eq!(actual.len(), rows.len(), "{what}: row count in {actual:?}");
    let mut table = String::new();
    let mut failed = false;
    for ((name, _, expected), got) in rows.iter().zip(&actual) {
        let ok = if expected.starts_with('!') {
            got.starts_with(expected)
                && (expected.contains("Cannot define") || !got.contains("Cannot define"))
        } else {
            got == expected
        };
        failed |= !ok;
        let mark = if ok { "ok  " } else { "FAIL" };
        let _ = write!(
            table,
            "\n  {mark} {name}: expected `{expected}`, got `{got}`"
        );
    }
    assert!(!failed, "{what}:{table}");
}

/// [`eval_rows`], then [`compare`].
#[track_caller]
pub(super) fn check_rows(vm: &mut Vm, what: &str, rows: Rows<'_>) {
    let out = eval_rows(vm, rows);
    compare(what, rows, &out);
}

/// The pixel at (`x`, 0) of the bitmap component behind the canvas in the global
/// `name`, on a bound `vm`. `OffscreenCanvasRenderingContext2D` has no
/// `getImageData` here.
pub(super) fn bitmap_pixel(vm: &mut Vm, name: &str, x: usize) -> String {
    let Ok(JsValue::Object(id)) = vm.eval(name) else {
        panic!("setup: {name} is not an object");
    };
    let ObjectKind::HostObject { entity_bits } = vm.inner.get_object(id).kind else {
        panic!("setup: {name} is not a canvas");
    };
    let entity = Entity::from_bits(entity_bits).expect("setup: entity bits");
    // The World is borrowed from the bound VM, after the `eval`.
    let host = vm.inner.host_data.as_deref().expect("setup: host data");
    let canvas = host
        .dom_shared()
        .world()
        .get::<&Canvas2dContext>(entity)
        .expect("setup: a bitmap");
    let pixels = canvas.to_rgba8_straight();
    let channels: Vec<String> = pixels[4 * x..4 * x + 4].iter().map(u8::to_string).collect();
    channels.join(",")
}

/// A Vm over a document with a `<body>`, bound. `vm` is declared first so that it
/// drops before the session and the World it points into.
pub(super) struct Page {
    pub(super) vm: Vm,
    session: Box<SessionCore>,
    dom: Box<EcsDom>,
    pub(super) doc: Entity,
}

impl Page {
    pub(super) fn new() -> Self {
        let mut dom = Box::new(EcsDom::new());
        let doc = dom.create_document_root();
        let html = dom.create_element_ownerless_fixture("html", Attributes::default());
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(doc, html));
        assert!(dom.append_child(html, body));
        let mut page = Self {
            vm: Vm::new(),
            session: Box::new(SessionCore::new()),
            dom,
            doc,
        };
        page.bind();
        page
    }

    pub(super) fn bind(&mut self) {
        // SAFETY: the session and the World are boxed, outlive `vm`, and are not
        // touched while it is bound.
        unsafe { bind_vm(&mut self.vm, &mut self.session, &mut self.dom, self.doc) };
    }

    pub(super) fn setup(&mut self, source: &str) {
        if let Err(error) = self.vm.eval(source) {
            panic!("setup: {error:?}");
        }
    }
}

// ---------------------------------------------------------------------------
// The held objects
// ---------------------------------------------------------------------------

const HELD: &str = "document.body.innerHTML = \
    '<div id=h><span id=s1></span><span id=s2></span></div>' + \
    '<form id=f><input id=i1></form>' + \
    '<select id=sel><option id=o1></option><option id=o2></option></select>' + \
    '<table id=t><tbody id=tb><tr id=r1><td></td></tr></tbody></table>' + \
    '<map id=m><area></map><datalist id=d><option></option></datalist>' + \
    '<canvas id=c width=4 height=4></canvas>'; \
  var h = document.getElementById('h'), sel = document.getElementById('sel'); \
  var t = document.getElementById('t'); \
  var nl = h.childNodes, ql = h.querySelectorAll('span'); \
  var hc = h.getElementsByTagName('span'); \
  var fe = document.getElementById('f').elements, opts = sel.options, rows = t.rows; \
  var o = document.createElement('option'); o.id = 'n'; \
  var w = document.createTreeWalker(h, NodeFilter.SHOW_ELEMENT); \
  var c = document.getElementById('c'), ctx = c.getContext('2d'); \
  var oc = new OffscreenCanvas(4, 4), octx = oc.getContext('2d'); \
  if (nl.length !== 2 || ql.length !== 2 || hc.length !== 2 || fe.length !== 1 \
      || opts.length !== 2 || rows.length !== 1) throw new Error('lengths'); \
  if (w.nextNode().id !== 's1') throw new Error('walker'); \
  ctx.fillRect(0, 0, 1, 1); octx.fillRect(0, 0, 1, 1);";

const RELEASED_COLLECTIONS: Rows<'static> = &[
    ("childNodes length", "nl.length", "!TypeError"),
    ("childNodes [0]", "nl[0]", "!TypeError"),
    ("querySelectorAll length", "ql.length", "!TypeError"),
    ("querySelectorAll item", "ql.item(0)", "!TypeError"),
    (
        "querySelectorAll for-of",
        "Array.from(ql).length",
        "!TypeError",
    ),
    (
        "querySelectorAll forEach",
        "(ql.forEach(() => {}), 'ran')",
        "!TypeError",
    ),
    ("HTMLCollection length", "hc.length", "!TypeError"),
    ("HTMLCollection item", "hc.item(0)", "!TypeError"),
    (
        "HTMLCollection namedItem",
        "hc.namedItem('s1')",
        "!TypeError",
    ),
    ("HTMLCollection [0]", "hc[0]", "!TypeError"),
    ("HTMLCollection in", "'0' in hc", "!TypeError"),
    (
        "HTMLCollection keys",
        "Object.keys(hc).length",
        "!TypeError",
    ),
    ("form.elements length", "fe.length", "!TypeError"),
    (
        "form.elements namedItem",
        "fe.namedItem('i1')",
        "!TypeError",
    ),
    ("select.options length", "opts.length", "!TypeError"),
    ("select.options [0]", "opts[0]", "!TypeError"),
    ("table.rows length", "rows.length", "!TypeError"),
    ("table.rows item", "rows.item(0)", "!TypeError"),
];

const RELEASED_OPTIONS_WRITES: Rows<'static> = &[
    ("opts[0] = o", "(opts[0] = o, 'ok')", "!TypeError"),
    (
        "defineProperty(opts, 0)",
        "(Object.defineProperty(opts, 0, { value: o }), 'ok')",
        "!TypeError",
    ),
    ("add", "(opts.add(o), 'ok')", "!TypeError"),
    ("remove", "(opts.remove(0), 'ok')", "!TypeError"),
    ("length =", "(opts.length = 0, 'ok')", "!TypeError"),
    ("selectedIndex", "opts.selectedIndex", "!TypeError"),
    (
        "selectedIndex =",
        "(opts.selectedIndex = 0, 'ok')",
        "!TypeError",
    ),
];

const RELEASED_LIST_PROPERTY: Rows<'static> = &[
    ("childNodes.foo", "nl.foo", "undefined"),
    ("querySelectorAll list.foo", "ql.foo", "undefined"),
];

/// After a rebind: the select is looked up again.
const FRESH_OPTIONS: Rows<'static> = &[
    (
        "a new object",
        "document.getElementById('sel').options !== opts",
        "true",
    ),
    (
        "it works",
        "document.getElementById('sel').options.length",
        "2",
    ),
];

const RELEASED_WALKER: Rows<'static> = &[
    ("root", "w.root", "!TypeError"),
    ("whatToShow", "w.whatToShow", "!TypeError"),
    ("filter", "w.filter", "!TypeError"),
    ("currentNode", "w.currentNode", "!TypeError"),
    ("nextNode", "w.nextNode()", "!TypeError"),
];

const RELEASED_2D: Rows<'static> = &[
    ("fillRect", "(ctx.fillRect(0, 0, 1, 1), 'ok')", "!TypeError"),
    ("fillStyle", "ctx.fillStyle", "!TypeError"),
    ("getImageData", "ctx.getImageData(0, 0, 1, 1)", "!TypeError"),
    (
        "offscreen fillRect",
        "(octx.fillRect(0, 0, 1, 1), 'ok')",
        "!TypeError",
    ),
];

// ---------------------------------------------------------------------------
// T8 — unbound outcomes of the collections
// ---------------------------------------------------------------------------

#[test]
fn t8_unbound_collection_members_keep_their_outcomes() {
    let mut page = Page::new();
    page.setup(HELD);
    page.vm.unbind();
    check_rows(
        &mut page.vm,
        "T8 reads",
        &[
            ("childNodes length", "nl.length", "0"),
            ("childNodes [0]", "nl[0]", "undefined"),
            (
                "childNodes forEach",
                "(() => { let n = 0; nl.forEach(() => n++); return n; })()",
                "0",
            ),
            ("querySelectorAll length", "ql.length", "0"),
            ("querySelectorAll item", "ql.item(0)", "null"),
            ("querySelectorAll for-of", "Array.from(ql).length", "0"),
            ("HTMLCollection length", "hc.length", "0"),
            ("HTMLCollection item", "hc.item(0)", "null"),
            ("HTMLCollection namedItem", "hc.namedItem('s1')", "null"),
            ("HTMLCollection [0]", "hc[0]", "undefined"),
            ("HTMLCollection in", "'0' in hc", "false"),
            ("HTMLCollection keys", "Object.keys(hc).length", "0"),
            ("form.elements length", "fe.length", "0"),
            ("form.elements item", "fe.item(0)", "null"),
            ("form.elements namedItem", "fe.namedItem('i1')", "null"),
            ("select.options length", "opts.length", "0"),
            ("select.options item", "opts.item(0)", "null"),
            ("select.options namedItem", "opts.namedItem('o1')", "null"),
            ("select.options [0]", "opts[0]", "undefined"),
            ("select.options keys", "Object.keys(opts).length", "0"),
            ("table.rows length", "rows.length", "0"),
        ],
    );
}

#[test]
fn t8_unbound_option_writes_keep_their_outcomes() {
    let mut page = Page::new();
    page.setup(HELD);
    page.vm.unbind();
    check_rows(
        &mut page.vm,
        "T8 writes",
        &[
            (
                "opts[0] = o",
                "(opts[0] = o, 'ok')",
                "!TypeError: Cannot define",
            ),
            (
                "defineProperty(opts, 0)",
                "(Object.defineProperty(opts, 0, { value: o }), 'ok')",
                "!TypeError: Cannot define",
            ),
            ("add", "String(opts.add(o))", "undefined"),
            ("remove", "String(opts.remove(0))", "undefined"),
            ("length = 0", "(opts.length = 0, 'ok')", "ok"),
            ("selectedIndex", "opts.selectedIndex", "-1"),
            ("selectedIndex =", "(opts.selectedIndex = 1, 'ok')", "ok"),
        ],
    );
    page.bind();
    check_rows(
        &mut page.vm,
        "T8 the select afterwards",
        &[(
            "options and selection",
            "Array.from(document.querySelectorAll('#sel option'), (e) => e.id).join() \
             + ' ' + document.getElementById('sel').selectedIndex",
            "o1,o2 0",
        )],
    );
}

// ---------------------------------------------------------------------------
// T9 — unbound calls change nothing
// ---------------------------------------------------------------------------

const FILTER_WALKER: &str = "document.body.innerHTML = \
    '<div id=r><p id=p1></p><p id=p2></p><p id=p3></p></div>'; \
  var r = document.getElementById('r'), alt = document.getElementById('p3'); \
  var f = () => NodeFilter.FILTER_ACCEPT; \
  var w = document.createTreeWalker(r, NodeFilter.SHOW_ELEMENT, f); \
  if (w.nextNode().id !== 'p1') throw new Error('walker moved to p1');";

const UNBOUND_WALKER: Rows<'static> = &[
    ("root", "w.root", "!TypeError"),
    ("whatToShow", "w.whatToShow", "!TypeError"),
    ("filter", "w.filter", "!TypeError"),
    ("currentNode", "w.currentNode", "!TypeError"),
    ("currentNode =", "(w.currentNode = alt, 'ok')", "!TypeError"),
    ("parentNode", "w.parentNode()", "!TypeError"),
    ("firstChild", "w.firstChild()", "!TypeError"),
    ("lastChild", "w.lastChild()", "!TypeError"),
    ("previousSibling", "w.previousSibling()", "!TypeError"),
    ("nextSibling", "w.nextSibling()", "!TypeError"),
    ("previousNode", "w.previousNode()", "!TypeError"),
    ("nextNode", "w.nextNode()", "!TypeError"),
];

#[test]
fn t9_unbound_walker_members_throw() {
    let mut page = Page::new();
    page.setup(FILTER_WALKER);
    page.vm.unbind();
    check_rows(&mut page.vm, "T9 unbound walker", UNBOUND_WALKER);
}

#[test]
fn t9_walker_steps_on_after_unbound_calls_and_a_new_bind() {
    let mut page = Page::new();
    page.setup(FILTER_WALKER);
    page.vm.unbind();
    page.setup(
        "for (const step of ['nextNode', 'firstChild']) { try { w[step](); } catch (e) {} }",
    );
    page.bind();
    check_rows(
        &mut page.vm,
        "T9 rebound walker",
        &[
            ("currentNode", "w.currentNode.id", "p1"),
            ("nextNode", "w.nextNode().id", "p2"),
            ("nextNode again", "w.nextNode().id", "p3"),
        ],
    );
}

#[test]
fn t9_unbound_2d_calls_throw_and_draw_nothing() {
    let mut page = Page::new();
    page.setup(
        "var c = document.createElement('canvas'); c.width = 4; c.height = 4; \
         var ctx = c.getContext('2d'); \
         var oc = new OffscreenCanvas(4, 4), octx = oc.getContext('2d'); \
         if (ctx.getImageData(0, 0, 1, 1).data[3] !== 0) throw new Error('blank');",
    );
    page.vm.unbind();
    check_rows(
        &mut page.vm,
        "T9 unbound 2D",
        &[
            ("fillRect", "(ctx.fillRect(0, 0, 4, 4), 'ok')", "!TypeError"),
            ("fillStyle", "ctx.fillStyle", "!TypeError"),
            ("getImageData", "ctx.getImageData(0, 0, 1, 1)", "!TypeError"),
            (
                "offscreen fillRect",
                "(octx.fillRect(0, 0, 4, 4), 'ok')",
                "!TypeError",
            ),
        ],
    );
    page.bind();
    check_rows(
        &mut page.vm,
        "T9 nothing drawn",
        &[(
            "canvas pixel",
            "c.getContext('2d').getImageData(0, 0, 1, 1).data.join()",
            "0,0,0,0",
        )],
    );
    assert_eq!(
        bitmap_pixel(&mut page.vm, "oc", 0),
        "0,0,0,0",
        "T9 offscreen pixel"
    );
}

#[test]
fn t9_bound_read_after_an_unbound_length_is_right() {
    let mut page = Page::new();
    page.setup(
        "document.body.appendChild(document.createElement('p')); \
         document.body.appendChild(document.createElement('p')); \
         var hc = document.getElementsByTagName('p');",
    );
    page.vm.unbind();
    check_rows(&mut page.vm, "T9 unbound", &[("length", "hc.length", "0")]);
    page.bind();
    check_rows(&mut page.vm, "T9 bound", &[("length", "hc.length", "2")]);
}

#[test]
fn t9_unbound_read_charges_nothing() {
    let mut page = Page::new();
    page.setup(
        "document.body.appendChild(document.createElement('p')); \
         var hc = document.getElementsByTagName('p'); \
         globalThis.len = function () { return hc.length; };",
    );
    let (Ok(JsValue::Object(hc)), Ok(JsValue::Object(len))) =
        (page.vm.eval("hc"), page.vm.eval("len"))
    else {
        panic!("setup: hc and len");
    };
    page.vm.unbind();
    let state = |vm: &Vm| {
        (
            vm.inner.live_collection_states[&hc].retained_bytes(),
            vm.inner.gc_bytes_since_last,
        )
    };
    let before = state(&page.vm);
    let length = page.vm.call(len, JsValue::Undefined, &[]);
    assert_eq!(length.expect("unbound length"), JsValue::Number(0.0));
    assert_eq!(state(&page.vm), before, "T9 retained bytes and counter");
}

// ---------------------------------------------------------------------------
// T11 — the document release
// ---------------------------------------------------------------------------

/// Bound, with the held objects, then `release_document_state` in that bracket.
fn released_in_bracket() -> Page {
    let mut page = Page::new();
    page.setup(HELD);
    page.vm.release_document_state();
    page
}

/// Held objects, `teardown_document`, and a new bind to the same World.
fn torn_down_and_rebound() -> Page {
    let mut page = Page::new();
    page.setup(HELD);
    page.vm.teardown_document();
    page.bind();
    page
}

#[test]
fn t11a_released_collections_throw() {
    let mut page = released_in_bracket();
    check_rows(&mut page.vm, "T11a", RELEASED_COLLECTIONS);
}

#[test]
fn t11a_released_option_writes_throw() {
    let mut page = released_in_bracket();
    check_rows(&mut page.vm, "T11a", RELEASED_OPTIONS_WRITES);
}

#[test]
fn t11a_released_node_list_has_no_named_property() {
    let mut page = released_in_bracket();
    check_rows(&mut page.vm, "T11a", RELEASED_LIST_PROPERTY);
}

#[test]
fn t11a_fresh_options_after_a_release_are_a_new_object() {
    let mut page = Page::new();
    page.setup(HELD);
    let Ok(JsValue::Object(held)) = page.vm.eval("sel") else {
        panic!("setup: sel");
    };
    let ObjectKind::HostObject { entity_bits } = page.vm.inner.get_object(held).kind else {
        panic!("setup: sel is not a node");
    };
    let select = Entity::from_bits(entity_bits).expect("setup: entity bits");
    page.vm.release_document_state();
    // The release drops the node wrappers' registrations too, so `sel` and
    // `document` fail their receiver checks. The host makes a new wrapper.
    let fresh = page.vm.create_element_wrapper(select);
    page.vm.set_global("sel2", JsValue::Object(fresh));
    check_rows(
        &mut page.vm,
        "T11a",
        &[
            ("a new object", "sel2.options !== opts", "true"),
            ("it works", "sel2.options.length", "2"),
        ],
    );
}

#[test]
fn t11a_released_walker_throws() {
    let mut page = released_in_bracket();
    check_rows(&mut page.vm, "T11a", RELEASED_WALKER);
}

#[test]
fn t11a_released_2d_contexts_throw() {
    let mut page = released_in_bracket();
    check_rows(&mut page.vm, "T11a", RELEASED_2D);
}

#[test]
fn t11b_collections_throw_after_a_teardown() {
    let mut page = torn_down_and_rebound();
    check_rows(&mut page.vm, "T11b", RELEASED_COLLECTIONS);
}

#[test]
fn t11b_option_writes_throw_after_a_teardown() {
    let mut page = torn_down_and_rebound();
    check_rows(&mut page.vm, "T11b", RELEASED_OPTIONS_WRITES);
}

#[test]
fn t11b_node_list_has_no_named_property_after_a_teardown() {
    let mut page = torn_down_and_rebound();
    check_rows(&mut page.vm, "T11b", RELEASED_LIST_PROPERTY);
}

#[test]
fn t11b_fresh_options_after_a_teardown_are_a_new_object() {
    let mut page = torn_down_and_rebound();
    check_rows(&mut page.vm, "T11b", FRESH_OPTIONS);
}

#[test]
fn t11b_walker_throws_after_a_teardown() {
    let mut page = torn_down_and_rebound();
    check_rows(&mut page.vm, "T11b", RELEASED_WALKER);
}

#[test]
fn t11b_2d_contexts_throw_after_a_teardown() {
    let mut page = torn_down_and_rebound();
    check_rows(&mut page.vm, "T11b", RELEASED_2D);
}

#[test]
fn t11b_gc_after_a_teardown_does_not_panic() {
    let mut page = torn_down_and_rebound();
    page.vm.inner.collect_garbage();
    page.setup("if (typeof nl !== 'object') throw new Error('held list gone');");
}

/// The kinds whose registration the release drops besides the CSSOM two.
const RELEASED_KINDS: [WrapperKind; 11] = [
    WrapperKind::Canvas2dContext,
    WrapperKind::OffscreenCanvas2dContext,
    WrapperKind::OptionsCollection,
    WrapperKind::FormControlsCollection,
    WrapperKind::Labels,
    WrapperKind::MapAreas,
    WrapperKind::TableRows,
    WrapperKind::TableBodies,
    WrapperKind::TableSectionRows,
    WrapperKind::TableRowCells,
    WrapperKind::DatalistOptions,
];

fn table_lengths(vm: &Vm) -> [(&'static str, usize); 3] {
    let host = vm.inner.host_data.as_deref().expect("host data");
    [
        (
            "live_collection_states",
            vm.inner.live_collection_states.len(),
        ),
        ("tree_walker_states", host.tree_walker_states.len()),
        ("tree_walker_instances", host.tree_walker_instances.len()),
    ]
}

#[test]
fn t11c_release_on_an_unbound_vm_empties_tables_and_registrations() {
    let mut page = Page::new();
    page.setup(HELD);
    page.setup(
        "var more = [sel.labels, document.getElementById('m').areas, t.tBodies, \
         document.getElementById('tb').rows, document.getElementById('r1').cells, \
         document.getElementById('d').options];",
    );
    for kind in RELEASED_KINDS {
        assert!(count_wrapper_kind(&page.vm, kind) > 0, "setup: {kind:?}");
    }
    for (name, len) in table_lengths(&page.vm) {
        assert!(len > 0, "setup: {name}");
    }
    page.vm.unbind();
    page.vm.release_document_state();
    let mut left = Vec::new();
    for kind in RELEASED_KINDS {
        let count = count_wrapper_kind(&page.vm, kind);
        if count != 0 {
            left.push(format!("{kind:?}: {count}"));
        }
    }
    for (name, len) in table_lengths(&page.vm) {
        if len != 0 {
            left.push(format!("{name}: {len}"));
        }
    }
    assert!(left.is_empty(), "T11c left: {left:?}");
}

// ---------------------------------------------------------------------------
// T13 — GC
// ---------------------------------------------------------------------------

#[test]
fn t13_walker_and_filter_that_refer_to_each_other_are_collected() {
    let mut page = Page::new();
    page.setup(
        "(function () { \
           var f = function () { return f.walker ? NodeFilter.FILTER_ACCEPT : 2; }; \
           f.walker = document.createTreeWalker(document, NodeFilter.SHOW_ELEMENT, f); \
         })(); undefined;",
    );
    let [_, states, instances] = table_lengths(&page.vm);
    assert_eq!((states.1, instances.1), (1, 1), "setup: one walker");
    page.vm.inner.collect_garbage();
    let [_, states, instances] = table_lengths(&page.vm);
    assert_eq!((states.1, instances.1), (0, 0), "T13 both tables empty");
}

#[test]
fn t13_held_walker_keeps_its_filter_through_a_gc_between_turns() {
    let mut page = Page::new();
    page.setup(
        "document.body.innerHTML = '<p id=a></p><p id=b></p>'; var calls = 0; \
         var w = (function () { \
           return document.createTreeWalker(document.body, NodeFilter.SHOW_ELEMENT, \
             function (n) { calls++; return n.id === 'b' ? 1 : 3; }); \
         })(); undefined;",
    );
    page.vm.unbind();
    page.vm.inner.collect_garbage();
    page.bind();
    check_rows(
        &mut page.vm,
        "T13 held walker, filter held by nothing else",
        &[
            ("nextNode", "w.nextNode().id", "b"),
            ("filter calls", "calls", "2"),
        ],
    );
}

#[test]
fn t13_held_2d_context_survives_a_gc_between_turns() {
    let mut page = Page::new();
    page.setup(
        "var c = document.createElement('canvas'); c.width = 4; c.height = 4; \
         var ctx = c.getContext('2d'); ctx.fillStyle = '#ff0000'; \
         ctx.fillRect(0, 0, 4, 4); \
         if (ctx.getImageData(0, 0, 1, 1).data[0] !== 255) throw new Error('draws'); \
         ctx.clearRect(0, 0, 4, 4);",
    );
    page.vm.unbind();
    page.vm.inner.collect_garbage();
    page.bind();
    check_rows(
        &mut page.vm,
        "T13 held context",
        &[
            ("fillRect", "(ctx.fillRect(0, 0, 4, 4), 'ok')", "ok"),
            (
                "getImageData",
                "ctx.getImageData(0, 0, 1, 1).data.join()",
                "255,0,0,255",
            ),
        ],
    );
}

// ---------------------------------------------------------------------------
// T14 — Attr held across turns
// ---------------------------------------------------------------------------

/// One `<div x="1">` with its `Attr` held, then `next` in the next turn.
fn attr_arm(arm: &str, next: Rows<'_>) -> Result<(), String> {
    let mut page = Page::new();
    page.setup(
        "var el = document.createElement('div'); el.setAttribute('x', '1'); \
         document.body.appendChild(el); \
         var a = el.getAttributeNode('x'); \
         if (a.value !== '1' || el.getAttributeNode('x') !== a) throw new Error('attr');",
    );
    page.vm.unbind();
    page.vm.inner.collect_garbage();
    page.bind();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        check_rows(&mut page.vm, arm, next);
    }))
    .map_err(|panic| {
        panic
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_else(|| format!("{arm}: panic"))
    })
}

#[test]
fn t14_attr_held_across_turns() {
    let arms = [
        attr_arm(
            "same object",
            &[("getAttributeNode", "el.getAttributeNode('x') === a", "true")],
        ),
        attr_arm(
            "setAttributeNode of itself",
            &[(
                "returns a and records nothing",
                "(() => { const m = new MutationObserver(() => {}); \
                 m.observe(el, { attributes: true }); \
                 const r = el.setAttributeNode(a); \
                 return (r === a) + ' ' + m.takeRecords().length; })()",
                "true 0",
            )],
        ),
        attr_arm(
            "removed and set again",
            &[(
                "held value is the old one",
                "(el.removeAttribute('x'), el.setAttribute('x', '2'), a.value)",
                "1",
            )],
        ),
        attr_arm(
            "replaced by another Attr",
            &[(
                "held one unchanged by later writes",
                "(() => { const d = document.createElement('div'); d.setAttribute('x', '3'); \
                 const b = d.getAttributeNode('x'); d.removeAttribute('x'); \
                 el.setAttributeNode(b); el.setAttribute('x', '4'); return a.value; })()",
                "1",
            )],
        ),
    ];
    let failed: Vec<String> = arms.into_iter().filter_map(Result::err).collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn labels_release_drops_the_registration_while_bound() {
    let mut page = Page::new();
    page.setup("var i=document.createElement('input'), held=i.labels;");
    assert_eq!(count_wrapper_kind(&page.vm, WrapperKind::Labels), 1);
    page.vm.release_document_state();
    assert_eq!(count_wrapper_kind(&page.vm, WrapperKind::Labels), 0);
}

#[test]
fn labels_held_across_brackets_follow_the_control() {
    let mut page = Page::new();
    page.setup(
        "var i=document.createElement('input'), held=i.labels; if(held.length) throw Error();",
    );
    page.vm.unbind();
    page.bind();
    page.setup("var l=document.createElement('label'); l.append(i); if(held.length!==1 || held[0]!==l) throw Error();");
}

#[test]
fn attr_registration_ends_when_owner_is_despawned() {
    let mut page = Page::new();
    page.setup("var el = document.createElement('div'); el.setAttribute('x','1'); var a = el.getAttributeNode('x');");
    let JsValue::Object(id) = page.vm.eval("a").unwrap() else {
        panic!()
    };
    let owner = page.vm.inner.attr_states[&id].owner().unwrap();
    page.vm.unbind();
    assert_eq!(count_wrapper_kind(&page.vm, WrapperKind::Attr), 1);
    assert!(page.dom.destroy_entity(owner));
    page.bind();
    page.vm.unbind();
    assert_eq!(count_wrapper_kind(&page.vm, WrapperKind::Attr), 0);
    page.vm.inner.collect_garbage();
    page.bind();
    page.setup(
        "if(a.name !== 'x' || a.value !== '' || a.ownerElement !== null) throw Error(); \
        var dst = document.createElement('div'); \
        if(dst.setAttributeNode(a) !== null || dst.getAttributeNode('x') !== a) throw Error();",
    );
    page.vm.unbind();
}

#[test]
fn attr_gc_drops_unreachable_state_with_its_weak_registration() {
    let mut page = Page::new();
    page.setup("var el = document.createElement('div'); el.setAttribute('x','1'); el.getAttributeNode('x');");
    let JsValue::Object(id) = page.vm.eval("el.getAttributeNode('x')").unwrap() else {
        panic!()
    };
    let owner = page.vm.inner.attr_states[&id].owner().unwrap();
    page.setup("el = null;");
    assert!(page.vm.host_data().unwrap().remove_wrapper(owner).is_some());
    page.vm.inner.collect_garbage();
    assert_eq!(count_wrapper_kind(&page.vm, WrapperKind::Attr), 0);
    assert!(!page.vm.inner.attr_states.contains_key(&id));
    page.vm.unbind();
}

#[test]
fn attr_removed_outside_vm_can_be_attached_again() {
    for dst in ["el", "document.createElement('div')"] {
        let mut page = Page::new();
        page.setup("var el = document.createElement('dialog'); el.setAttribute('open','1'); var a=el.getAttributeNode('open');");
        let JsValue::Object(id) = page.vm.eval("a").unwrap() else {
            panic!()
        };
        let owner = page.vm.inner.attr_states[&id].owner().unwrap();
        page.vm.unbind();
        assert!(page.dom.remove_attribute(owner, "open").is_some());
        page.bind();
        page.setup(&format!("var dst={dst}; if(dst.setAttributeNode(a)!==null || dst.getAttributeNode('open')!==a || a.value!=='' || a.ownerElement!==dst || (dst!==el && el.getAttributeNode('open')!==null)) throw Error();"));
        page.vm.unbind();
    }
}

#[test]
fn attr_held_after_owner_registration_gc() {
    let mut page = Page::new();
    page.setup("var el=document.createElement('div'); el.setAttribute('x','old'); var a=el.getAttributeNode('x'); el=null;");
    let JsValue::Object(id) = page.vm.eval("a").unwrap() else {
        panic!()
    };
    let owner = page.vm.inner.attr_states[&id].owner().unwrap();
    assert!(page.vm.host_data().unwrap().remove_wrapper(owner).is_some());
    page.vm.inner.collect_garbage();
    page.setup("if(a.ownerElement.getAttributeNode('x')!==a || a.value!=='old') throw Error();");
    page.vm.unbind();
}

#[test]
fn removed_attributes_of_options_freeze_only_their_registrations() {
    let mut page = Page::new();
    page.setup(
        r"
        var s=document.createElement('select'); s.multiple=true;
        var g=s.appendChild(document.createElement('optgroup'));
        function opt(v) {
            var o=g.appendChild(document.createElement('option'));
            o.setAttribute('value',v); o.setAttribute('selected',v); return o;
        }
        var first=opt('a'), second=opt('b'), third=opt('c');
        var a=first.getAttributeNode('selected'), b=second.getAttributeNode('selected');
        second.removeAttribute('selected'); third.removeAttribute('selected');
        if(first.getAttributeNode('selected')!==a || b.value!=='b' || b.ownerElement!==null ||
           third.hasAttribute('selected')) throw Error();
    ",
    );
    assert_eq!(count_wrapper_kind(&page.vm, WrapperKind::Attr), 1);
    page.setup("first.removeAttribute('selected'); if(a.ownerElement!==null || first.hasAttribute('selected')) throw Error();");
    assert_eq!(count_wrapper_kind(&page.vm, WrapperKind::Attr), 0);
    page.vm.unbind();
}
