//! PR5b §C3 — Live `HTMLCollection` + `NodeList` class tests.
//!
//! Covers:
//! - prototype identity + instance-of surfaces (`children` is
//!   `HTMLCollection`, `childNodes` is `NodeList`).
//! - live semantics for HTMLCollection (every read re-traverses).
//! - static semantics for `querySelectorAll` (snapshot at call
//!   time).
//! - `length` / `item` / `namedItem` / `forEach` / indexed property access /
//!   `[Symbol.iterator]`.
//! - `document.getElementsByName` (new — live NodeList, WHATWG
//!   §3.1.5).

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

fn build_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

fn run(script: &str) -> String {
    run_with_setup(script, |_, _| {})
}

fn run_with_setup(script: &str, setup: impl FnOnce(&mut EcsDom, elidex_ecs::Entity)) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    setup(&mut dom, doc);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(script).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

// --- HTMLCollection live semantics --------------------------------

#[test]
fn children_is_live() {
    let out = run("var p = document.createElement('div'); \
         document.body.appendChild(p); \
         var coll = p.children; \
         var beforeLen = coll.length; \
         p.appendChild(document.createElement('span')); \
         var afterLen = coll.length; \
         (beforeLen === 0 && afterLen === 1) ? 'ok' : 'fail:' + beforeLen + '/' + afterLen;");
    assert_eq!(out, "ok");
}

#[test]
fn get_elements_by_tag_name_is_live() {
    let out = run("var p = document.createElement('div'); \
         document.body.appendChild(p); \
         var coll = document.getElementsByTagName('span'); \
         var before = coll.length; \
         p.appendChild(document.createElement('span')); \
         p.appendChild(document.createElement('span')); \
         var after = coll.length; \
         (before === 0 && after === 2) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn get_elements_by_class_name_is_live() {
    let out = run("var p = document.createElement('div'); \
         document.body.appendChild(p); \
         var coll = p.getElementsByClassName('foo'); \
         var before = coll.length; \
         var s = document.createElement('span'); s.setAttribute('class', 'foo bar'); \
         p.appendChild(s); \
         var after = coll.length; \
         (before === 0 && after === 1) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn forms_images_links_are_live_html_collections() {
    let out = run(
        "var formsBefore = document.forms.length; \
         var imagesBefore = document.images.length; \
         var linksBefore = document.links.length; \
         var f = document.createElement('form'); \
         var i = document.createElement('img'); \
         var a = document.createElement('a'); a.setAttribute('href', '#'); \
         document.body.appendChild(f); \
         document.body.appendChild(i); \
         document.body.appendChild(a); \
         var after = document.forms.length + document.images.length + document.links.length; \
         (formsBefore + imagesBefore + linksBefore === 0 && after === 3) ? 'ok' : 'fail:' + after;",
    );
    assert_eq!(out, "ok");
}

// --- Indexed + named property access ------------------------------

#[test]
fn html_collection_indexed_access() {
    // Indexed access semantics (§4.2.10): `coll[i]` returns the
    // item or `undefined` for out-of-range — contrasting with
    // `coll.item(i)` which returns `null`.
    let out = run("var p = document.createElement('div'); \
         var a = document.createElement('span'); \
         var b = document.createElement('span'); \
         p.appendChild(a); p.appendChild(b); \
         document.body.appendChild(p); \
         var c = p.children; \
         (c[0] === a && c[1] === b && c[2] === undefined) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn html_collection_named_item_returns_first_match_in_collection_order() {
    let out = run(r"
        var parent = document.createElement('div');
        var first = document.createElement('form');
        first.setAttribute('name', 'shared');
        var later = document.createElement('div');
        later.id = 'shared';
        parent.appendChild(first);
        parent.appendChild(later);
        var children = parent.children;
        [children.namedItem('shared') === first, children['shared'] === first].join(',');
    ");
    assert_eq!(out, "true,true");
}

#[test]
fn html_collection_named_item_accepts_html_names_and_foreign_ids() {
    let out = run_with_setup(
        r"
        var parent = document.createElement('div');
        var html = document.createElement('div');
        html.setAttribute('name', 'htmlName');
        html.setAttribute('id', '');
        var svg = document.body.children.item(0);
        svg.setAttribute('name', 'svgName');
        svg.setAttribute('id', 'svgId');
        parent.appendChild(html);
        parent.appendChild(svg);
        var children = parent.children;
        [children.namedItem('htmlName') === html, children['htmlName'] === html,
         children.namedItem('svgName') === null, children['svgName'] === undefined,
         children.namedItem('svgId') === svg, children['svgId'] === svg,
         children.namedItem('') === null].join(',');
    ",
        |dom, doc| {
            let html = dom.first_child_with_tag(doc, "html").unwrap();
            let body = dom.first_child_with_tag(html, "body").unwrap();
            let svg = dom.create_element_ns(
                "a",
                elidex_ecs::Namespace::Svg,
                Attributes::default(),
                elidex_ecs::NewNodeOwner::ownerless_fixture(),
            );
            assert!(dom.append_child(body, svg));
        },
    );
    assert_eq!(out, "true,true,true,true,true,true,true");
}

#[test]
fn named_item_computed_visibility_respects_ordinary_properties() {
    let out = run(r"
        var p = document.createElement('div');
        var child = document.createElement('div');
        p.appendChild(child);
        var c = p.children;
        child.setAttribute('name', 'item');
        var nameHidden = c['item'] === Object.getPrototypeOf(c).item;
        child.setAttribute('name', 'visible');
        child.id = 'item';
        var idHidden = c['item'] === Object.getPrototypeOf(c).item;
        var visible = c['visible'] === child;
        [nameHidden, idHidden, visible, c.namedItem('item') === child].join(',');
    ");
    assert_eq!(out, "true,true,true,true");
}

#[test]
fn named_item_distinguishes_surrogate_and_replacement_character() {
    let out = run(r"
        var s = document.createElement('select');
        var o = document.createElement('option');
        o.id = '\uFFFD';
        s.appendChild(o);
        var c = s.options;
        [c.namedItem('\uD800') === null, c['\uD800'] === undefined,
         s.namedItem('\uD800') === null, c.namedItem('\uFFFD') === o].join(',');
    ");
    assert_eq!(out, "true,true,true,true");
}

#[test]
fn named_item_detached_select_refreshes_after_nested_insert() {
    let out = run(r"
        var select = document.createElement('select');
        var group = document.createElement('optgroup');
        var option = document.createElement('option');
        select.appendChild(group);
        option.id = 'new';
        var options = select.options;
        var empty = select.namedItem('new') === null && options.length === 0;
        group.appendChild(option);
        [empty, select.namedItem('new') === option, options.namedItem('new') === option].join(',');
    ");
    assert_eq!(out, "true,true,true");
}

#[test]
fn named_item_option_index_matches_filtered_list() {
    let out = run(r"
        var select = document.createElement('select');
        var outer = document.createElement('optgroup');
        var inner = document.createElement('optgroup');
        inner.appendChild(document.createElement('option'));
        outer.appendChild(inner);
        select.appendChild(outer);
        var option = document.createElement('option');
        option.id = 'x';
        select.appendChild(option);
        [select.namedItem('x') === option, select.options.item(0) === option, option.index].join(',');
    ");
    assert_eq!(out, "true,true,0");
}

#[test]
fn named_item_filters_foreign_options_but_descends_foreign_select() {
    let out = run_with_setup(
        r"
        var select = document.body.firstChild;
        var expected = select.lastChild.firstChild;
        [select.options.length, select.options.namedItem('x') === expected,
         select.namedItem('x') === expected].join(',');
    ",
        |dom, doc| {
            use elidex_ecs::{Namespace, NewNodeOwner};
            let html = dom.first_child_with_tag(doc, "html").unwrap();
            let body = dom.first_child_with_tag(html, "body").unwrap();
            let select = dom.create_element_ownerless_fixture("select", Attributes::default());
            assert!(dom.append_child(body, select));
            let foreign = dom.create_element_ns(
                "option",
                Namespace::Svg,
                Attributes::default(),
                NewNodeOwner::ownerless_fixture(),
            );
            let wrapper = dom.create_element_ns(
                "select",
                Namespace::Svg,
                Attributes::default(),
                NewNodeOwner::ownerless_fixture(),
            );
            let option = dom.create_element_ownerless_fixture("option", Attributes::default());
            dom.set_attribute(foreign, "id", "x");
            dom.set_attribute(option, "id", "x");
            assert!(dom.append_child(select, foreign));
            assert!(dom.append_child(select, wrapper));
            assert!(dom.append_child(wrapper, option));
        },
    );
    assert_eq!(out, "1,true,true");
}

#[test]
fn named_item_select_requires_argument_and_prunes_option_list() {
    let out = run(r"
        var s = document.createElement('select');
        var o = document.createElement('option');
        o.id = 'undefined';
        s.appendChild(o);
        var threw = false;
        try { s.namedItem(); } catch (e) { threw = e.name === 'TypeError'; }
        var tags = ['select','hr','option','datalist','selectedcontent','optgroup'];
        for (var i = 0; i < tags.length; i++) {
            var parent = document.createElement(tags[i]);
            s.appendChild(parent);
            if (tags[i] === 'optgroup') {
                var nested = document.createElement('optgroup');
                parent.appendChild(nested);
                parent = nested;
            }
            var hidden = document.createElement('option');
            hidden.id = 'hidden';
            parent.appendChild(hidden);
        }
        [threw, s.namedItem(undefined) === o, s.namedItem('hidden') === null,
         s.options.length === 2].join(',');
    ");
    assert_eq!(out, "true,true,true,true");
}

#[test]
fn html_collection_named_access_via_indexed_string() {
    let out = run("var p = document.createElement('div'); \
         var a = document.createElement('div'); a.setAttribute('id', 'foo'); \
         p.appendChild(a); \
         document.body.appendChild(p); \
         (p.children['foo'] === a) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// --- NodeList --------------------------------------------------

#[test]
fn child_nodes_is_live_node_list_not_array() {
    // Before PR5b, `childNodes` returned a plain Array (not
    // an instance of any collection class).  Now it must be a
    // NodeList wrapper.
    let out = run("var p = document.createElement('div'); \
         p.appendChild(document.createTextNode('a')); \
         document.body.appendChild(p); \
         var nl = p.childNodes; \
         var nlIsNotArray = !Array.isArray(nl); \
         var lenBefore = nl.length; \
         p.appendChild(document.createTextNode('b')); \
         var lenAfter = nl.length; \
         (nlIsNotArray && lenBefore === 1 && lenAfter === 2) \
           ? 'ok' : 'fail:' + nlIsNotArray + '/' + lenBefore + '/' + lenAfter;");
    assert_eq!(out, "ok");
}

#[test]
fn query_selector_all_is_static_node_list() {
    // `querySelectorAll` returns a static NodeList (WHATWG §4.2.6).
    // Mutations after the call do NOT alter the returned list.
    let out = run("var p = document.createElement('div'); \
         var a = document.createElement('span'); \
         p.appendChild(a); \
         document.body.appendChild(p); \
         var snapshot = p.querySelectorAll('span'); \
         var before = snapshot.length; \
         p.appendChild(document.createElement('span')); \
         var after = snapshot.length; \
         (before === 1 && after === 1) ? 'ok' : 'fail:' + before + '/' + after;");
    assert_eq!(out, "ok");
}

#[test]
fn node_list_for_each() {
    // `p.childNodes` allocates a fresh wrapper per access (identity
    // is not preserved across reads — per the per-access re-
    // traversal design), so cache the wrapper in a local before
    // comparing `list === nl` inside the callback.
    let out = run("var p = document.createElement('div'); \
         var a = document.createElement('span'); \
         var b = document.createElement('span'); \
         p.appendChild(a); p.appendChild(b); \
         document.body.appendChild(p); \
         var nl = p.childNodes; \
         var count = 0; var lastIndex = -1; var listOk = true; \
         nl.forEach(function(n, i, list) { \
             count++; lastIndex = i; \
             if (list !== nl) listOk = false; \
         }); \
         (count === 2 && lastIndex === 1 && listOk) \
           ? 'ok' : 'fail:' + count + '/' + lastIndex + '/' + listOk;");
    assert_eq!(out, "ok");
}

#[test]
fn node_list_for_each_throws_on_non_callable() {
    let out = run(
        "try { document.createElement('div').childNodes.forEach(null); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'ok' : 'bad:' + e; }",
    );
    assert_eq!(out, "ok");
}

// --- document.getElementsByName ----------------------------------

#[test]
fn get_elements_by_name_is_live_node_list() {
    let out = run(
        "var a = document.createElement('input'); a.setAttribute('name', 'x'); \
         document.body.appendChild(a); \
         var nl = document.getElementsByName('x'); \
         var before = nl.length; \
         var b = document.createElement('input'); b.setAttribute('name', 'x'); \
         document.body.appendChild(b); \
         var after = nl.length; \
         (before === 1 && after === 2 && nl[0] === a && nl[1] === b) \
           ? 'ok' : 'fail:' + before + '/' + after;",
    );
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R5 #1 regression — `document.getElementsByName` MUST
// return Element nodes only, even when non-Element entities carry a
// matching `name` attribute (WHATWG HTML §3.1.5 step 1 "list of
// elements").  The only way to attach a `name` attribute to a
// non-Element from VM-accessible APIs is via direct `EcsDom`
// manipulation (test setup), which the fix must still filter out.
// ---------------------------------------------------------------------------

#[test]
fn get_elements_by_name_filters_non_element_nodes() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);

    // Attach `name="x"` directly to the Document root (non-Element).
    // `EcsDom::set_attribute` (and now `remove_attribute`) refuse
    // non-Element entities at the chokepoint, so this defence-in-
    // depth test bypasses the chokepoint by raw-inserting the
    // `Attributes` component — mirrors the corrupted state a future
    // parser-fixture bug could produce.  See the `tests_element_
    // subtree_collection` precedent (~line 267).
    //
    // Without R5 #1's filter, `traverse_descendants` + attribute
    // check would leak the Document into the result.  With the
    // filter (`node_kind == Element` + `e != doc`), only
    // the real `<input>` element is returned.
    let mut bogus_attrs = elidex_ecs::Attributes::default();
    bogus_attrs.set("name", "x");
    dom.world_mut()
        .insert_one(doc, bogus_attrs)
        .expect("insert Attributes on Document entity (chokepoint bypass)");

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm
        .eval(
            "var el = document.createElement('input'); \
             el.setAttribute('name', 'x'); \
             document.body.appendChild(el); \
             var nl = document.getElementsByName('x'); \
             (nl.length === 1 && nl[0] === el) ? 'ok' : 'fail:' + nl.length;",
        )
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}");
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    assert_eq!(out, "ok");
}

// --- Iterator protocol -------------------------------------------

#[test]
fn html_collection_iteration_via_spread() {
    let out = run("var p = document.createElement('div'); \
         var a = document.createElement('span'); \
         var b = document.createElement('span'); \
         p.appendChild(a); p.appendChild(b); \
         document.body.appendChild(p); \
         var arr = [...p.children]; \
         (arr.length === 2 && arr[0] === a && arr[1] === b) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn array_from_on_node_list() {
    let out = run("var p = document.createElement('div'); \
         p.appendChild(document.createElement('span')); \
         p.appendChild(document.createTextNode('t')); \
         document.body.appendChild(p); \
         var arr = Array.from(p.childNodes); \
         (arr.length === 2) ? 'ok' : 'fail:' + arr.length;");
    assert_eq!(out, "ok");
}

// --- Prototype identity ------------------------------------------

#[test]
fn html_collection_and_node_list_share_no_prototype() {
    // HTMLCollection exposes `namedItem` but not `forEach`; NodeList
    // is the reverse.  Confirm the two prototypes are distinct and
    // neither leaks the other's methods.
    let out = run("var p = document.createElement('div'); \
         p.appendChild(document.createElement('span')); \
         document.body.appendChild(p); \
         var hc = p.children; \
         var nl = p.childNodes; \
         var differentProtos = Object.getPrototypeOf(hc) !== Object.getPrototypeOf(nl); \
         var hcHasNamedItem = typeof hc.namedItem === 'function'; \
         var nlHasForEach = typeof nl.forEach === 'function'; \
         var nlHasNoNamedItem = typeof nl.namedItem !== 'function'; \
         (differentProtos && hcHasNamedItem && nlHasForEach && nlHasNoNamedItem) \
           ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// --- Brand check -------------------------------------------------

#[test]
fn collection_method_brand_check_rejects_plain_object() {
    let out = run("var p = document.createElement('div'); \
         document.body.appendChild(p); \
         var proto = Object.getPrototypeOf(p.children); \
         try { proto.item.call({}, 0); 'no-throw'; } \
         catch (e) { (e && e.message && e.message.indexOf('Illegal') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }");
    assert_eq!(out, "ok");
}

// --- item() out-of-range ----------------------------------------

#[test]
fn item_out_of_range_returns_null() {
    let out = run("var p = document.createElement('div'); \
         var c = document.createElement('span'); \
         p.appendChild(c); \
         document.body.appendChild(p); \
         var ok = p.children.item(0) === c \
               && p.children.item(1) === null \
               && p.children.item(-1) === null; \
         ok ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// --- item() / namedItem() arity (required argument) --------------
// WebIDL declares `item(unsigned long index)` and
// `namedItem(DOMString name)` with REQUIRED arguments, so a zero-arg
// call throws `TypeError` (not null) — matching the VM-wide canonical
// arity message.

#[test]
fn html_collection_item_without_argument_throws_type_error() {
    let out = run("var hc = document.body.children; \
         try { hc.item(); 'no-throw'; } \
         catch (e) { (e instanceof TypeError \
                       && e.message.indexOf('1 argument required') >= 0 \
                       && e.message.indexOf('HTMLCollection') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }");
    assert_eq!(out, "ok");
}

#[test]
fn node_list_item_without_argument_throws_type_error() {
    let out = run("var nl = document.body.childNodes; \
         try { nl.item(); 'no-throw'; } \
         catch (e) { (e instanceof TypeError \
                       && e.message.indexOf('1 argument required') >= 0 \
                       && e.message.indexOf('NodeList') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }");
    assert_eq!(out, "ok");
}

#[test]
fn html_collection_named_item_without_argument_throws_type_error() {
    let out = run("var hc = document.body.children; \
         try { hc.namedItem(); 'no-throw'; } \
         catch (e) { (e instanceof TypeError \
                       && e.message.indexOf('1 argument required') >= 0 \
                       && e.message.indexOf('HTMLCollection') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Cross-interface brand checks (Copilot R1 #3 regression guard).
// HTMLCollection-only methods (`namedItem`) must reject NodeList
// receivers; NodeList-only methods (`forEach`) must reject
// HTMLCollection receivers.  Shared methods (`length` / `item`)
// remain accepted on both.
// ---------------------------------------------------------------------------

#[test]
fn named_item_rejects_node_list_receiver_with_illegal_invocation() {
    let out = run("var nl = document.body.childNodes; \
         var hcProto = Object.getPrototypeOf(document.body.children); \
         var named = hcProto.namedItem; \
         try { named.call(nl, 'x'); 'no-throw'; } \
         catch (e) { (e && e.message && e.message.indexOf('Illegal') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }");
    assert_eq!(out, "ok");
}

#[test]
fn for_each_rejects_html_collection_receiver_with_illegal_invocation() {
    let out = run("var hc = document.body.children; \
         var nlProto = Object.getPrototypeOf(document.body.childNodes); \
         var forEach = nlProto.forEach; \
         try { forEach.call(hc, function(){}); 'no-throw'; } \
         catch (e) { (e && e.message && e.message.indexOf('Illegal') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R2 #4 regression — `coll['0']` (numeric-string key) must
// route through the indexed-get path for BOTH HTMLCollection and
// NodeList, not just HTMLCollection.  Previously NodeList fell
// through to prototype lookup and returned `undefined`.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Copilot R2 #1 regression — accessing an HTMLCollection / NodeList /
// NamedNodeMap after `Vm::unbind()` must NOT panic.  Previously
// `ops_property.rs::get_element` invoked `HostData::dom_shared()`
// unconditionally, which asserts `is_bound()`.  Retained wrappers
// must fall through to the prototype-chain path and return
// `undefined` for indexed access after unbind.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Copilot R16 #1 regression — HTMLCollection / NodeList METHOD
// and accessor natives (`.length`, `.item(i)`, `.forEach`,
// `@@iterator`, `namedItem`) must not panic when invoked on a
// wrapper retained across `Vm::unbind()`.  Earlier R2 fixed the
// indexed-property `ops_property::get_element` path; R16 extends
// the same guarantee to prototype-method paths via
// `resolve_receiver_entities`'s
// `dom_and_collection_states_if_bound()` check.
// ---------------------------------------------------------------------------

#[test]
fn collection_methods_after_unbind_return_safe_defaults() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "var p = document.createElement('div'); \
         p.appendChild(document.createElement('span')); \
         document.body.appendChild(p); \
         globalThis.hc = p.children; \
         globalThis.nl = p.childNodes;",
    )
    .unwrap();
    vm.unbind();

    // `.length` getter returns 0 instead of panicking.
    let result = vm.eval("globalThis.hc.length;").unwrap();
    assert!(
        matches!(result, JsValue::Number(n) if n == 0.0),
        "{result:?}"
    );
    let result = vm.eval("globalThis.nl.length;").unwrap();
    assert!(
        matches!(result, JsValue::Number(n) if n == 0.0),
        "{result:?}"
    );
    // `.item(0)` returns null.
    let result = vm.eval("globalThis.hc.item(0);").unwrap();
    assert!(matches!(result, JsValue::Null), "{result:?}");
    // `.forEach(cb)` is a no-op — no callback invocations.
    vm.eval(
        "globalThis.forEachCalls = 0;
         globalThis.nl.forEach(function(){ globalThis.forEachCalls += 1; });",
    )
    .unwrap();
    let result = vm.eval("globalThis.forEachCalls;").unwrap();
    assert!(
        matches!(result, JsValue::Number(n) if n == 0.0),
        "{result:?}"
    );
    // `@@iterator` yields no elements.
    let result = vm.eval("Array.from(globalThis.nl).length;").unwrap();
    assert!(
        matches!(result, JsValue::Number(n) if n == 0.0),
        "{result:?}"
    );
}

#[test]
fn indexed_access_after_unbind_does_not_panic() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // Create a live HTMLCollection / NodeList / NamedNodeMap and
    // stash each on globalThis so the wrappers survive unbind.
    vm.eval(
        "var p = document.createElement('div'); \
         var s = document.createElement('span'); \
         s.setAttribute('id', 'x'); \
         p.appendChild(s); \
         document.body.appendChild(p); \
         globalThis.hc = p.children; \
         globalThis.nl = p.childNodes; \
         globalThis.nnm = s.attributes;",
    )
    .unwrap();
    vm.unbind();

    // Post-unbind indexed access must return `undefined` (falls
    // through to prototype lookup) rather than panic.
    let result = vm.eval("globalThis.hc[0];").unwrap();
    assert!(matches!(result, JsValue::Undefined), "{result:?}");
    let result = vm.eval("globalThis.nl[0];").unwrap();
    assert!(matches!(result, JsValue::Undefined), "{result:?}");
    let result = vm.eval("globalThis.nnm[0];").unwrap();
    assert!(matches!(result, JsValue::Undefined), "{result:?}");
}

#[test]
fn node_list_numeric_string_index_returns_element() {
    let out = run("var p = document.createElement('div'); \
         var a = document.createElement('span'); \
         p.appendChild(a); \
         document.body.appendChild(p); \
         var nl = p.childNodes; \
         var byNumber = nl[0]; \
         var byString = nl['0']; \
         (byNumber === a && byString === a) \
           ? 'ok' : 'fail:' + (byNumber === a) + '/' + (byString === a);");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R3 #3 regression — non-canonical numeric strings ("01" /
// "+1" / "1.0") MUST NOT route through the indexed path.  ECMA-262 §7.1.22
// only treats canonical array-index strings as indices; others fall
// through to the named / prototype lookup.
// ---------------------------------------------------------------------------

#[test]
fn html_collection_non_canonical_numeric_string_falls_through_to_named() {
    // "01" is not a canonical array index.  HTMLCollection must
    // attempt the `id` / `name` named-lookup with that literal
    // string (which finds nothing here) → null.  If the old
    // `parse::<usize>()` code path were still in effect, "01" would
    // alias index 1 and return the `<b>` element.
    let out = run("var p = document.createElement('div'); \
         var a = document.createElement('span'); \
         var b = document.createElement('span'); \
         p.appendChild(a); p.appendChild(b); \
         document.body.appendChild(p); \
         var hit = p.children['01']; \
         (hit === undefined) ? 'ok' : 'fail:' + (hit === b);");
    assert_eq!(out, "ok");
}

#[test]
fn node_list_non_canonical_numeric_string_does_not_alias_index() {
    // Same invariant on NodeList — "01" MUST NOT alias `[1]`.
    let out = run("var p = document.createElement('div'); \
         p.appendChild(document.createElement('span')); \
         p.appendChild(document.createElement('span')); \
         document.body.appendChild(p); \
         var nl = p.childNodes; \
         (nl['01'] === undefined) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn html_collection_numeric_string_index_still_works() {
    // Regression — #4 fix must not break HTMLCollection's
    // pre-existing numeric-string behaviour.
    let out = run("var p = document.createElement('div'); \
         var a = document.createElement('span'); \
         p.appendChild(a); \
         document.body.appendChild(p); \
         (p.children['0'] === a) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R8 #1 — shared methods (`length` / `item` / `@@iterator`)
// live on BOTH prototypes but per WebIDL they are separate
// operations on separate interfaces; cross-interface `.call` must
// throw "Illegal invocation" with the interface name reflecting
// the prototype the method was fetched from.
// ---------------------------------------------------------------------------

#[test]
fn shared_length_getter_rejects_cross_interface_receiver() {
    // `HTMLCollection.prototype.length.call(nodeList)` must throw
    // "Illegal invocation on HTMLCollection" — NodeList receivers
    // don't pass the HTMLCollection brand check.
    let out = run(
        "var hcProto = Object.getPrototypeOf(document.body.children); \
         var hcLenDesc = Object.getOwnPropertyDescriptor(hcProto, 'length'); \
         try { hcLenDesc.get.call(document.body.childNodes); 'no-throw'; } \
         catch (e) { (e && e.message && e.message.indexOf('HTMLCollection') >= 0 \
                       && e.message.indexOf('Illegal') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }",
    );
    assert_eq!(out, "ok");
}

#[test]
fn shared_length_getter_error_message_reflects_node_list_prototype() {
    // Conversely: `NodeList.prototype.length.call(htmlCollection)`
    // must throw "Illegal invocation on NodeList" — the message
    // reflects the prototype the method was fetched from.  Pre-R8
    // the shared native returned "HTMLCollection" for both cases.
    let out = run(
        "var nlProto = Object.getPrototypeOf(document.body.childNodes); \
         var nlLenDesc = Object.getOwnPropertyDescriptor(nlProto, 'length'); \
         try { nlLenDesc.get.call(document.body.children); 'no-throw'; } \
         catch (e) { (e && e.message && e.message.indexOf('NodeList') >= 0 \
                       && e.message.indexOf('Illegal') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }",
    );
    assert_eq!(out, "ok");
}

#[test]
fn shared_item_method_rejects_cross_interface_receiver() {
    let out = run(
        "var hcProto = Object.getPrototypeOf(document.body.children); \
         try { hcProto.item.call(document.body.childNodes, 0); 'no-throw'; } \
         catch (e) { (e && e.message && e.message.indexOf('HTMLCollection') >= 0 \
                       && e.message.indexOf('Illegal') >= 0) \
                        ? 'ok' : 'bad:' + (e && e.message); }",
    );
    assert_eq!(out, "ok");
}

// --- SP2 entity-list cache regression -----------------------------
//
// These tests target the per-wrapper cache embedded in
// `elidex_dom_api::LiveCollection`: cache hits short-circuit the
// descendant walk to a slice borrow of the previously walked entity
// list.
// The visible JS semantics are unchanged (every read still reflects
// the live tree), but the tests below pin down the invalidation
// surface so a future regression that, say, forgets to bump
// `rev_version` from `EcsDom::set_attribute` would fail loudly here
// rather than silently degrading to stale results.

#[test]
fn cache_hit_then_tree_mutation_invalidates() {
    // Repeated `length` reads on an unchanged subtree must return the
    // same value (cache hit path).  A subsequent appendChild must be
    // observed (cache miss + refresh path) — this is the behaviour the
    // existing liveness tests cover, and the cache layer is required
    // not to break it.
    let out = run("var coll = document.body.getElementsByTagName('span'); \
         var a = coll.length; \
         var b = coll.length; \
         var c = coll.length; \
         document.body.appendChild(document.createElement('span')); \
         var d = coll.length; \
         (a === 0 && b === 0 && c === 0 && d === 1) ? 'ok' : \
           'fail:' + a + '/' + b + '/' + c + '/' + d;");
    assert_eq!(out, "ok");
}

#[test]
fn cache_invalidates_on_set_attribute() {
    // `getElementsByClassName` filters on attribute state — any
    // `setAttribute` under the root must invalidate the cache so the
    // next read sees the new match.  Pre-SP2-impl this would either
    // need separate attr-version tracking or an attr-mutation hook;
    // SP2-impl threads `rev_version` through `EcsDom::set_attribute`
    // so the same single counter handles both tree topology and
    // attribute state.
    let out = run("var p = document.createElement('div'); \
         var s = document.createElement('span'); \
         p.appendChild(s); \
         document.body.appendChild(p); \
         var coll = p.getElementsByClassName('target'); \
         var before = coll.length; \
         s.setAttribute('class', 'target'); \
         var after = coll.length; \
         (before === 0 && after === 1) ? 'ok' : 'fail:' + before + '/' + after;");
    assert_eq!(out, "ok");
}

#[test]
fn cache_invalidates_on_remove_attribute() {
    // The mirror of the set_attribute case: removing the filter
    // attribute must drop the element from a previously cached match.
    let out = run("var p = document.createElement('div'); \
         var s = document.createElement('span'); s.setAttribute('class', 'target'); \
         p.appendChild(s); \
         document.body.appendChild(p); \
         var coll = p.getElementsByClassName('target'); \
         var before = coll.length; \
         s.removeAttribute('class'); \
         var after = coll.length; \
         (before === 1 && after === 0) ? 'ok' : 'fail:' + before + '/' + after;");
    assert_eq!(out, "ok");
}

#[test]
fn cache_persists_across_iter_constructions() {
    // Each `for/of` iteration constructs a fresh Array snapshot
    // through `collection_iterator_impl` — the entity list cache is
    // consulted on each construction.  Two consecutive iters over an
    // unchanged collection must yield the same elements (cache-hit
    // bypass on the second iter).
    //
    // Pin the expected length explicitly: an empty result would let
    // the per-index identity comparisons pass vacuously
    // (`undefined === undefined`), masking a regression that
    // collapsed the iter to zero elements.
    let out = run("var p = document.createElement('div'); \
         p.appendChild(document.createElement('a')); \
         p.appendChild(document.createElement('b')); \
         document.body.appendChild(p); \
         var coll = p.children; \
         var seen1 = []; for (var e of coll) seen1.push(e); \
         var seen2 = []; for (var e of coll) seen2.push(e); \
         (seen1.length === 2 \
           && seen2.length === 2 \
           && seen1[0] === seen2[0] \
           && seen1[1] === seen2[1]) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

mod cross_layer;

#[test]
fn borrowed_array_dom_lists_and_dataset() {
    assert_eq!(
        run(r"
    var p=document.body;
    p.appendChild(document.createElement('a'));
    p.appendChild(document.createElement('b'));
    var list=document.querySelectorAll('body > *'), log='';
    [].forEach.call(list,function(n){log+=n.tagName;});
    var copy=[].slice.call(list);
    var pos=[].indexOf.call(p.children,copy[1]);
    p.setAttribute('data-length','1');
    p.setAttribute('data-0','ok');
    log+':'+pos+':'+[].join.call(p.dataset);
 "),
        "AB:1:ok"
    );
}

#[test]
fn borrowed_array_token_list_miss_reaches_prototype() {
    assert_eq!(
        run(r"
    var e=document.createElement('div');
    e.className='a b';
    var tokens=e.classList;
    Object.getPrototypeOf(tokens)[1]='inherited';
    [].map.call(tokens,function(v,i){if(!i)e.className='a';return v;}).join();
 "),
        "a,inherited"
    );
}

#[test]
fn borrowed_array_live_list_skips_deleted_tail() {
    let result = run("
       var p=document.body;
       p.appendChild(document.createElement('a'));
       p.appendChild(document.createElement('b'));
       var log='';
       [].forEach.call(p.childNodes, function(node,i,list){
          log+=node.tagName;
          if(!i)p.removeChild(p.lastChild);
       });
       log;
    ");
    assert_eq!(result, "A");
}

#[test]
fn borrowed_array_select_and_attributes() {
    let value = run("
       var select=document.createElement('select');
       var option=document.createElement('option');
       option.id='selected';
       select.appendChild(option);
       var attrs=[].slice.call(option.attributes);
       [].map.call(select.options, n=>n.id).join()+':'+attrs[0].name;
    ");
    assert_eq!(value, "selected:id");
}

#[test]
fn borrowed_array_named_property_visibility() {
    let out = run(r"
        var e=document.createElement('div');
        e.setAttribute('length','a');
        var attrs=[].slice.call(e.attributes);
        e.setAttribute('data-length','1');
        e.setAttribute('data-0','own');
        e.setAttribute('data-to-locale-string','x');
        e.setAttribute('data-join','x');
        var d=e.dataset, proto=Object.getPrototypeOf(d), error='';
        proto[0]='inherited';
        proto.join=function(){return 42;};
        try { [].toLocaleString.call({0:d,length:1}); } catch(e){error=e.name;}
        [attrs.length,attrs[0].value,[].at.call(d,0),error,
         [].toString.call(d)===Object.prototype.toString.call(d)].join(':');
    ");
    assert_eq!(out, "1:a:own:TypeError:true");
}

#[test]
fn borrowed_array_reads_inherited_host_indices() {
    assert_eq!(
        run(r"
            var p=document.createElement('div');
            p.className='first second';
            p.appendChild(document.createElement('a'));
            p.appendChild(document.createElement('b'));
            p.setAttribute('data-0','data');
            function borrow(proto, length) {
                var a=Object.create(proto);
                Object.defineProperty(a,'length',{value:length});
                return a;
            }
            var list=borrow(p.childNodes,2);
            var names=[].map.call(list,n=>n.tagName).join();
            var items=[].slice.call(borrow(p.children,2));
            var tokens=[].join.call(borrow(p.classList,2));
            var attr=[].map.call(borrow(p.attributes,1),a=>a.name).join();
            var data=[].join.call(borrow(p.dataset,1));
            [names,items[1]===p.lastChild,tokens,attr,data].join(':');
        "),
        "A,B:true:first,second:class:data"
    );
}

#[test]
fn borrowed_array_rechecks_inherited_indices_between_callbacks() {
    assert_eq!(
        run(r"
            var p=document.createElement('div');
            p.className='first second third';
            var a=Object.create(p.classList);
            Object.defineProperty(a,'length',{value:3});
            Object.defineProperty(a,'0',{value:'own'});
            Object.defineProperty(Object.getPrototypeOf(p.classList),'2',{
                get(){return this===a?'fallback':'wrong'}
            });
            [].map.call(a,(v,i)=>{if(i===1)p.className='changed';return v}).join();
        "),
        "own,second,fallback"
    );
}

#[test]
fn legacy_own_options_descriptor_flags() {
    let out = run(r"
        const select=document.createElement('select');
        const opt=document.createElement('option');
        opt.id='first';select.appendChild(opt);
        const c=select.options;
        const i=Object.getOwnPropertyDescriptor(c,'0');
        const n=Object.getOwnPropertyDescriptor(c,'first');
        [i.writable,i.enumerable,n.writable,n.enumerable,n.value===opt].join();
    ");
    assert_eq!(out, "true,true,false,false,true");
}

#[test]
fn legacy_own_numeric_names_deduplicate_only_supported_indices() {
    let out = run(r"
        const p=document.createElement('div'),e=document.createElement('i');
        e.id='9';p.appendChild(e);
        const c=p.children;
        const names=Object.getOwnPropertyNames(c).join();
        const missing=Object.getOwnPropertyDescriptor(c,'9')===undefined; e.id='0';
        [names,missing,Object.getOwnPropertyNames(c).join(),Object.keys(c).join()].join('|')
    ");
    assert_eq!(out, "0,9|true|0|0");
}

#[test]
fn legacy_own_options_index_mutations() {
    let out = run(r"
        const s=document.createElement('select'), c=s.options;
        const a=document.createElement('option'), b=document.createElement('option');
        Object.assign(c,{0:a});
        const added=c.length===1 && c[0]===a;
        Object.defineProperty(c,'2',{value:b});
        const gap=c.length===3 && c[2]===b;
        c[1]=null;
        c[4294967294]=undefined;
        const removed=c.length===2 && c[1]===b;
        const g=document.createElement('optgroup');
        s.appendChild(g); g.appendChild(a);
        c[1]=document.createElement('option');
        const replaced=c[1]!==a && c[1].parentNode===g;
        let invalid=false;
        try{c[3]=g;}catch(e){invalid=e instanceof TypeError;}
        [added,gap,removed,replaced,invalid,c.length].join()
    ");
    assert_eq!(out, "true,true,true,true,true,2");
}

#[test]
fn legacy_own_readonly_definitions() {
    let out = run(r"
        const p=document.createElement('div'),e=document.createElement('i');
        e.id='x';p.appendChild(e);
        const c=p.children;
        let errors=0;
        try{Object.defineProperty(p.classList,'0',{value:7});}catch(e){if(e instanceof TypeError) errors++;}
        try{c[0]=7;}catch(e){if(e instanceof TypeError) errors++;}
        try{Object.defineProperty(c,'x',{value:7});}catch(e){if(e instanceof TypeError) errors++;}
        try{e.attributes.id=7;}catch(e){if(e instanceof TypeError) errors++;}
        c['01']=42;
        [errors,c[0]===e,c.x===e,c['01']].join()
    ");
    assert_eq!(out, "4,true,true,42");
}

#[test]
fn legacy_own_datalist_indices_are_readonly() {
    let out = run(r"
        const d=document.createElement('datalist'), c=d.options;
        const a=document.createElement('option');
        let errors=0;
        try{Object.defineProperty(c,'0',{value:a});}catch(e){if(e instanceof TypeError) errors++;}
        try{Object.assign(c,{0:a});}catch(e){if(e instanceof TypeError) errors++;}
        const before=c.length;
        d.appendChild(a);
        [errors,before,c[0]===a,Object.getOwnPropertyDescriptor(c,'0').writable,typeof c.add].join()
    ");
    assert_eq!(out, "2,0,true,false,undefined");
}

#[test]
fn legacy_own_options_sparse_guard_before_mutation() {
    let out = run(r"
        const c=document.createElement('select').options;
        let rejected=false;
        try{c[100001]=document.createElement('option');}catch(e){rejected=e instanceof TypeError;}
        [rejected,c.length].join()
    ");
    assert_eq!(out, "true,0");
}

#[test]
fn legacy_own_options_self_replacement() {
    let out = run(r"
        const s=document.createElement('select'), a=document.createElement('option'), b=document.createElement('option');
        s.appendChild(a); s.appendChild(b);
        const m=new MutationObserver(()=>{});
        m.observe(s,{childList:true});
        s.options[0]=a;
        const r=m.takeRecords();
        [r.length,r[0].removedNodes[0]===a,r[1].addedNodes[0]===a,r[1].nextSibling===b,s.options[0]===a].join()
    ");
    assert_eq!(out, "2,true,true,true,true");
}
