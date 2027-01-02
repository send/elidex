//! PR5b §C4 + §C4.5 — `NamedNodeMap` + `Attr.prototype` tests.
//!
//! Covers:
//! - `element.attributes` returns a `NamedNodeMap` wrapper.
//! - live semantics (length / item / namedItem reflect concurrent
//!   mutations).
//! - indexed + named property access (`attrs[0]`, `attrs['id']`).
//! - `getAttributeNode` / `setAttributeNode` / `removeAttributeNode`.
//! - `Attr.prototype`: `name` / `value` / `ownerElement` /
//!   `namespaceURI` / `prefix` / `localName` / `specified`.
//! - brand check (non-NamedNodeMap / non-Attr receivers throw).
//! - `removeNamedItem` on absent key throws `NotFoundError`
//!   `DOMException`.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::{bind_vm, count_wrapper_kind};
use super::super::value::JsValue;
use super::super::wrapper_intern::WrapperKind;
use super::super::Vm;

fn build_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

fn run(script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);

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

// --- NamedNodeMap liveness ---------------------------------------

#[test]
fn attributes_reflects_live_mutations() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.attributes; \
         var before = a.length; \
         d.setAttribute('class', 'y'); \
         var after = a.length; \
         (before === 1 && after === 2) ? 'ok' : 'fail:' + before + '/' + after;");
    assert_eq!(out, "ok");
}

#[test]
fn attributes_allocates_fresh_wrapper_per_access() {
    let out = run("var d = document.createElement('div'); \
         (d.attributes === d.attributes) ? 'same' : 'fresh';");
    assert_eq!(out, "fresh");
}

// --- item / getNamedItem / indexed access ------------------------

#[test]
fn named_node_map_item_and_indexed() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); d.setAttribute('class', 'y'); \
         var a = d.attributes; \
         var first = a.item(0).name; \
         var second = a[1].name; \
         var oob = a.item(2); \
         (first === 'id' && second === 'class' && oob === null) \
           ? 'ok' : 'fail:' + first + '/' + second + '/' + oob;");
    assert_eq!(out, "ok");
}

#[test]
fn named_node_map_get_named_item_and_named_access() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-foo', 'bar'); \
         var a = d.attributes; \
         var byGet = a.getNamedItem('data-foo').value; \
         var byKey = a['data-foo'].value; \
         var missing = a.getNamedItem('nope'); \
         (byGet === 'bar' && byKey === 'bar' && missing === null) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// --- §4.9.1 NS-method local-name verbatim matching ---------------

#[test]
fn get_named_item_ns_matches_local_name_verbatim() {
    // DOM §4.9.1 "get an attribute by namespace and local name": the NS method
    // matches the local name VERBATIM — unlike the by-qualified-name
    // `getNamedItem`, it does NOT perform HTML-namespace lowercasing. On an
    // HTML element whose attribute is stored lowercase (`id`),
    // `getNamedItemNS(null, 'ID')` MISSES while `getNamedItem('ID')` lowercases
    // and HITS (Codex R2 F3 regression).
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.attributes; \
         var nsUpper = a.getNamedItemNS(null, 'ID'); \
         var nsLower = a.getNamedItemNS(null, 'id'); \
         var byName = a.getNamedItem('ID'); \
         (nsUpper === null \
            && nsLower !== null && nsLower.value === 'x' \
            && byName !== null && byName.name === 'id' && byName.value === 'x') \
           ? 'ok' \
           : 'fail:' + nsUpper + '/' + (nsLower && nsLower.value) \
               + '/' + (byName && byName.name);");
    assert_eq!(out, "ok");
}

#[test]
fn remove_named_item_ns_matches_local_name_verbatim() {
    // §4.9.1 by-namespace+local-name removal matches the local name VERBATIM:
    // on an HTML element with a stored lowercase `id`, `removeNamedItemNS(null,
    // 'ID')` throws `NotFoundError` (leaving the attribute intact), while
    // `removeNamedItem('ID')` lowercases and succeeds (Codex R2 F3 regression).
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.attributes; \
         var threw = false; \
         try { a.removeNamedItemNS(null, 'ID'); } \
         catch (e) { threw = (e.name === 'NotFoundError' && e instanceof DOMException); } \
         var stillThere = d.getAttribute('id'); \
         var removed = a.removeNamedItem('ID'); \
         var gone = d.getAttribute('id'); \
         (threw && stillThere === 'x' && removed !== null && gone === null) \
           ? 'ok' \
           : 'fail:' + threw + '/' + stillThere + '/' + removed + '/' + gone;");
    assert_eq!(out, "ok");
}

// --- setNamedItem / removeNamedItem ------------------------------

#[test]
fn attached_attribute_cannot_move_between_elements() {
    // DOM §4.9 set an attribute step 2 precedes replacement.
    for call in [
        "dst.setAttributeNode(a)",
        "dst.setAttributeNodeNS(a)",
        "dst.attributes.setNamedItem(a)",
        "dst.attributes.setNamedItemNS(a)",
    ] {
        let out = run(&format!(
            r"
            var src = document.createElement('div'), dst = document.createElement('div');
            src.setAttribute('x', 'src'); dst.setAttribute('x','dst');
            var a = src.getAttributeNode('x'), old = dst.getAttributeNode('x');
            var mo = new MutationObserver(function(){{}});
            mo.observe(src, {{attributes:true}}); mo.observe(dst, {{attributes:true}});
            var error = 'missing';
            try {{ {call}; }} catch(e) {{ if (e instanceof DOMException) error = e.name; }}
            [error, mo.takeRecords().length, a.ownerElement === src, a.value,
             dst.getAttributeNode('x') === old, old.value].join('|')
        "
        ));
        assert_eq!(out, "InUseAttributeError|0|true|src|true|dst", "{call}");
    }
}

#[test]
fn set_named_item_returns_previous_attr_when_replacing() {
    let out = run("var source = document.createElement('div'); \
         source.setAttribute('id', 'new'); \
         var target = document.createElement('div'); \
         target.setAttribute('id', 'old'); \
         var newAttr = source.attributes.removeNamedItem('id'); \
         var prev = target.attributes.setNamedItem(newAttr); \
         (target.getAttribute('id') === 'new' && prev !== null && prev.name === 'id') \
           ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn remove_named_item_throws_not_found_when_absent() {
    let out = run("var d = document.createElement('div'); \
         try { d.attributes.removeNamedItem('missing'); 'no-throw'; } \
         catch (e) { (e && e.name === 'NotFoundError' && e instanceof DOMException) \
             ? 'ok' : 'bad:' + (e && e.name); }");
    assert_eq!(out, "ok");
}

#[test]
fn remove_named_item_detaches_attribute() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var removed = d.attributes.removeNamedItem('id'); \
         (d.hasAttribute('id') === false && removed.name === 'id') ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// --- iteration --------------------------------------------------

#[test]
fn named_node_map_is_iterable_via_spread() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('a', '1'); d.setAttribute('b', '2'); d.setAttribute('c', '3'); \
         var names = [...d.attributes].map(function(a) { return a.name; }).join(','); \
         (names === 'a,b,c') ? 'ok' : 'fail:' + names;");
    assert_eq!(out, "ok");
}

// --- Attr accessors ---------------------------------------------

#[test]
fn attr_name_and_value_round_trip() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-x', 'hi'); \
         var a = d.getAttributeNode('data-x'); \
         var before = a.value; \
         a.value = 'bye'; \
         (a.name === 'data-x' && before === 'hi' && d.getAttribute('data-x') === 'bye' \
           && a.value === 'bye') ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn attr_owner_element_reflects_attachment() {
    // After `removeAttribute`, the JS-held wrapper observes the
    // detachment via `ownerElement === null` and reports the
    // removal-time value through `value` (DOM: the Attr owns its value;
    // the cached Attr is frozen with a snapshot of `'x'` rather
    // than collapsing to `''` via a live re-read of the now-absent
    // attribute).
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         var ownerBefore = a.ownerElement; \
         d.removeAttribute('id'); \
         var ownerAfter = a.ownerElement; \
         var valueAfter = a.value; \
         (ownerBefore === d && ownerAfter === null && valueAfter === 'x') \
           ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn attr_namespace_uri_prefix_and_local_name_phase2_defaults() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-foo', 'bar'); \
         var a = d.getAttributeNode('data-foo'); \
         (a.namespaceURI === null && a.prefix === null && a.localName === 'data-foo' \
           && a.specified === true) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn attr_value_setter_on_detached_attr_does_not_reattach() {
    // Once the Attr is detached (attribute removed), assigning to
    // `.value` mutates the wrapper's snapshot in place
    // (WHATWG §4.9.2 "change an attribute" on a detached Attr)
    // but never re-attaches to the former owner — the element
    // remains free of the attribute: a detached Attr (element null, DOM
    // remove an attribute step 3) stays free-standing until reinserted
    // via `setAttributeNode` / `setNamedItem`.
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.removeAttribute('id'); \
         a.value = 'z'; \
         (d.hasAttribute('id') === false \
          && a.value === 'z' \
          && a.ownerElement === null) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// --- getAttributeNode / setAttributeNode / removeAttributeNode ---

#[test]
fn element_get_attribute_node_returns_null_when_absent() {
    let out = run("var d = document.createElement('div'); \
         (d.getAttributeNode('id') === null) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn element_remove_attribute_node_detaches_and_returns_wrapper() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('title', 't'); \
         var a = d.getAttributeNode('title'); \
         var returned = d.removeAttributeNode(a); \
         (d.hasAttribute('title') === false && returned.name === 'title') ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// --- Attr identity (WHATWG DOM §4.9.2 — SP5) ---------------------

#[test]
fn get_attribute_node_preserves_identity_across_calls() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         (d.getAttributeNode('id') === d.getAttributeNode('id')) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn get_attribute_node_identity_matches_named_node_map_paths() {
    // `getAttributeNode`, `attributes.getNamedItem`, `attributes.item`,
    // and the indexed/named property accesses on the NamedNodeMap all
    // resolve to the same Attr wrapper for a given (element, name).
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var via_get = d.getAttributeNode('id'); \
         var via_named = d.attributes.getNamedItem('id'); \
         var via_item = d.attributes.item(0); \
         var via_indexed = d.attributes[0]; \
         var via_keyed = d.attributes['id']; \
         (via_get === via_named && via_named === via_item \
          && via_item === via_indexed && via_indexed === via_keyed) \
             ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn get_attribute_node_identity_survives_set_attribute_value_mutation() {
    // `setAttribute` only mutates the attribute's value; the cached
    // wrapper observes the new value transparently and identity is
    // preserved.
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.setAttribute('id', 'y'); \
         (a === d.getAttributeNode('id') && a.value === 'y') ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn remove_attribute_invalidates_identity() {
    // After `removeAttribute` + `setAttribute` (re-adding the same
    // name), `getAttributeNode` returns a fresh wrapper distinct
    // from any caller-held handle to the prior incarnation.  The
    // prior wrapper's `.value` re-reads through to the current
    // owner attribute (Phase 2 detachment-on-remove is out of
    // scope for SP5), so identity is the only invariant under test
    // here.
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.removeAttribute('id'); \
         d.setAttribute('id', 'y'); \
         var b = d.getAttributeNode('id'); \
         (a !== b && b.value === 'y') ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn remove_attribute_node_invalidates_identity() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.removeAttributeNode(a); \
         d.setAttribute('id', 'y'); \
         (a !== d.getAttributeNode('id')) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn remove_named_item_invalidates_identity() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.attributes.removeNamedItem('id'); \
         d.setAttribute('id', 'y'); \
         (a !== d.getAttributeNode('id')) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn toggle_attribute_off_invalidates_identity() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('hidden', ''); \
         var a = d.getAttributeNode('hidden'); \
         d.toggleAttribute('hidden', false); \
         d.toggleAttribute('hidden', true); \
         (a !== d.getAttributeNode('hidden')) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn set_attribute_node_self_preserves_identity() {
    // `el.setAttributeNode(el.getAttributeNode(name))` — passing
    // the live wrapper for the same `(element, name)` back in
    // must not invalidate the cache, since its backing state is
    // already canonical.
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.setAttributeNode(a); \
         (d.getAttributeNode('id') === a) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn set_named_item_self_preserves_identity() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.attributes.setNamedItem(a); \
         (d.getAttributeNode('id') === a) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn set_attribute_node_reattach_after_remove_preserves_identity() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.removeAttribute('id'); \
         d.setAttributeNode(a); \
         (d.getAttributeNode('id') === a) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn set_named_item_reattach_after_remove_preserves_identity() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var a = d.getAttributeNode('id'); \
         d.attributes.removeNamedItem('id'); \
         d.attributes.setNamedItem(a); \
         (d.getAttributeNode('id') === a) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn detached_attribute_moves_and_replaces_by_identity() {
    for call in [
        "dst.setAttributeNode(a)",
        "dst.setAttributeNodeNS(a)",
        "dst.attributes.setNamedItem(a)",
        "dst.attributes.setNamedItemNS(a)",
    ] {
        let out = run(&format!(
            r"
            var src = document.createElement('div'), dst = document.createElement('div');
            src.setAttribute('x','new'); dst.setAttribute('x','old');
            var a = src.getAttributeNode('x'), old = dst.getAttributeNode('x');
            var removed = src.attributes.removeNamedItem('x');
            var mo = new MutationObserver(function(){{}});
            mo.observe(dst, {{attributeOldValue:true}});
            var prev = {call}, same = {call};
            dst.setAttribute('x','later');
            var q = mo.takeRecords();
            var ok = removed === a && prev === old && same === a &&
                old.ownerElement === null && old.value === 'old' &&
                dst.getAttributeNode('x') === a && a.ownerElement === dst && a.value === 'later' &&
                q.length === 2 && q[0].oldValue === 'old' && q[1].oldValue === 'new';
            ok = ok && src.setAttributeNode(old) === null;
            String(ok && src.getAttributeNode('x') === old && old.ownerElement === src)
        "
        ));
        assert_eq!(out, "true", "{call}");
    }
}

#[test]
fn remove_attribute_node_rejects_detached_namesake() {
    let out = run(r"
        var el = document.createElement('div'); el.setAttribute('x','one');
        var old = el.removeAttributeNode(el.getAttributeNode('x'));
        el.setAttribute('x','two');
        var mo = new MutationObserver(function(){});
        mo.observe(el, {attributes:true});
        var name = 'missing';
        try {el.removeAttributeNode(old);} catch(e) {name = e.name;}
        [name, el.getAttribute('x'), old.value, mo.takeRecords().length].join('|')
    ");
    assert_eq!(out, "NotFoundError|two|one|0");
}

#[test]
fn reflected_boolean_setter_invalidates_identity_cache() {
    // `el.hidden = false` removes the `hidden` attribute and must
    // invalidate the identity cache so a subsequent `el.hidden =
    // true; el.getAttributeNode("hidden")` returns a fresh
    // canonical wrapper rather than the stale one cached before
    // the boolean-setter detach.
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('hidden', ''); \
         var a = d.getAttributeNode('hidden'); \
         d.hidden = false; \
         d.hidden = true; \
         (a !== d.getAttributeNode('hidden')) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn distinct_elements_and_names_have_distinct_identities() {
    let out = run("var a = document.createElement('div'); \
         var b = document.createElement('div'); \
         a.setAttribute('id', 'x'); \
         b.setAttribute('id', 'x'); \
         a.setAttribute('class', 'y'); \
         var ai = a.getAttributeNode('id'); \
         var bi = b.getAttributeNode('id'); \
         var ac = a.getAttributeNode('class'); \
         (ai !== bi && ai !== ac && bi !== ac) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn element_remove_attribute_node_throws_when_not_attached() {
    let out = run("var a = document.createElement('div'); \
         var b = document.createElement('div'); \
         a.setAttribute('id', 'x'); \
         var attr = a.getAttributeNode('id'); \
         try { b.removeAttributeNode(attr); 'no-throw'; } \
         catch (e) { (e && e.name === 'NotFoundError') ? 'ok' : 'bad:' + (e && e.name); }");
    assert_eq!(out, "ok");
}

// --- Brand checks -----------------------------------------------

#[test]
fn named_node_map_method_brand_check_rejects_plain_object() {
    let out = run(
        "var proto = Object.getPrototypeOf(document.createElement('div').attributes); \
         try { proto.item.call({}, 0); 'no-throw'; } \
         catch (e) { (e && e.message && e.message.indexOf('Illegal') >= 0) \
             ? 'ok' : 'bad:' + (e && e.message); }",
    );
    assert_eq!(out, "ok");
}

#[test]
fn attr_accessor_brand_check_rejects_plain_object() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         var attr = d.getAttributeNode('id'); \
         var proto = Object.getPrototypeOf(attr); \
         var getter = Object.getOwnPropertyDescriptor(proto, 'value').get; \
         try { getter.call({}); 'no-throw'; } \
         catch (e) { (e && e.message && e.message.indexOf('Illegal') >= 0) \
             ? 'ok' : 'bad:' + (e && e.message); }");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R2 #5 regression — `attrs['0']` (numeric-string key) must
// route through the indexed path, same as `attrs[0]`.  Previously
// string keys were treated as attribute-name lookups only.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Copilot R16 #2+#3 regression — NamedNodeMap methods and Attr
// accessors must not panic when invoked on wrappers retained
// across `Vm::unbind()`.
// ---------------------------------------------------------------------------

#[test]
fn named_node_map_methods_after_unbind_return_safe_defaults() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         globalThis.nnm = d.attributes; \
         globalThis.attr = d.getAttributeNode('id');",
    )
    .unwrap();
    vm.unbind();

    // NamedNodeMap `.length` → 0
    let r = vm.eval("globalThis.nnm.length;").unwrap();
    assert!(matches!(r, JsValue::Number(n) if n == 0.0), "{r:?}");
    // `.item(0)` → null
    let r = vm.eval("globalThis.nnm.item(0);").unwrap();
    assert!(matches!(r, JsValue::Null), "{r:?}");
    // `.getNamedItem('id')` → null
    let r = vm.eval("globalThis.nnm.getNamedItem('id');").unwrap();
    assert!(matches!(r, JsValue::Null), "{r:?}");
    // Attr `.ownerElement` → null
    let r = vm.eval("globalThis.attr.ownerElement;").unwrap();
    assert!(matches!(r, JsValue::Null), "{r:?}");
    // Attr `.value` → empty string (live Attr, former owner now
    // unbound)
    let r = vm.eval("globalThis.attr.value;").unwrap();
    if let JsValue::String(sid) = r {
        assert_eq!(vm.inner.strings.get_utf8(sid), "");
    } else {
        panic!("expected String, got {r:?}");
    }
    // Attr setter is a no-op (does not panic, does not crash)
    vm.eval("globalThis.attr.value = 'newval';").unwrap();
}

#[test]
fn named_node_map_numeric_string_index_returns_attr() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         d.setAttribute('data-y', 'z'); \
         var attrs = d.attributes; \
         var byNumber = attrs[0]; \
         var byString = attrs['0']; \
         (byNumber && byString && byNumber.name === byString.name) \
           ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R3 #1 regression — non-canonical numeric strings ("01" /
// "+1" / "1.0") MUST NOT alias attribute indices.  ECMA-262 §7.1.22
// canonical-numeric-index-string parsing rejects leading zeros
// (except "0"), so `attrs['01']` must fall through to
// attribute-name lookup.
// ---------------------------------------------------------------------------

#[test]
fn named_node_map_non_canonical_numeric_string_does_not_alias_index() {
    // Two attrs: `id` at index 0, `data-y` at index 1.  `attrs[1]`
    // returns the `data-y` Attr; `attrs['01']` must NOT — it's a
    // non-canonical index, and no attribute is literally named
    // `"01"`, so lookup returns undefined.
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         d.setAttribute('data-y', 'z'); \
         var attrs = d.attributes; \
         (attrs['01'] === undefined) ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R10 #3 regression — `setNamedItem(attr)` returned "prev"
// must be a detached snapshot of the REPLACED value, not a live
// view that observes the just-written value.
// ---------------------------------------------------------------------------

#[test]
fn set_named_item_returns_detached_previous_value() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'old'); \
         var src = document.createElement('span'); \
         src.setAttribute('id', 'new'); \
         var srcAttr = src.attributes.removeNamedItem('id'); \
         var prev = d.attributes.setNamedItem(srcAttr); \
         var prevValue = prev.value; \
         var currentValue = d.getAttribute('id'); \
         var prevOwner = prev.ownerElement; \
         (prevValue === 'old' && currentValue === 'new' && prevOwner === null) \
           ? 'ok' : 'fail:' + prevValue + '/' + currentValue + '/' + (prevOwner === null);");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R10 #4 regression — a detached Attr (returned by
// removeNamedItem / removeAttributeNode / setNamedItem-prev) MUST
// stay detached: subsequent same-name `setAttribute` on the former
// owner must NOT make the Attr appear to re-attach.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Copilot R10 #1 regression — `element.setAttributeNode(new)`
// returned "prev" Attr must be a detached snapshot of the
// REPLACED value, parallel to R10 #3 (setNamedItem).
// ---------------------------------------------------------------------------

#[test]
fn element_set_attribute_node_returns_detached_previous_value() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'old'); \
         var src = document.createElement('span'); \
         src.setAttribute('id', 'new'); \
         var srcAttr = src.attributes.removeNamedItem('id'); \
         var prev = d.setAttributeNode(srcAttr); \
         (prev.value === 'old' && d.getAttribute('id') === 'new' \
          && prev.ownerElement === null) \
           ? 'ok' : 'fail:' + prev.value + '/' + d.getAttribute('id');");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R10 #2 regression — `element.removeAttributeNode(attr)`
// must throw `NotFoundError` when `attr` is not attached to the
// receiver, even if the receiver has a same-named attribute of
// its own.  Pre-R10 the owner check was missing and the wrong
// attribute was removed.
// ---------------------------------------------------------------------------

#[test]
fn element_remove_attribute_node_rejects_cross_element_attr() {
    let out = run("var a = document.createElement('div'); \
         a.setAttribute('id', 'a-id'); \
         var b = document.createElement('div'); \
         b.setAttribute('id', 'b-id'); \
         var attrA = a.getAttributeNode('id'); \
         var caught = null; \
         try { b.removeAttributeNode(attrA); } \
         catch (e) { caught = e.name; } \
         var aStillHas = a.getAttribute('id'); \
         var bStillHas = b.getAttribute('id'); \
         (caught === 'NotFoundError' \
          && aStillHas === 'a-id' && bStillHas === 'b-id') \
           ? 'ok' : 'fail:' + caught + '/' + aStillHas + '/' + bStillHas;");
    assert_eq!(out, "ok");
}

#[test]
fn element_remove_attribute_node_detaches_input_attr() {
    // The passed Attr itself becomes detached after
    // `removeAttributeNode` — subsequent `.value` returns the
    // snapshot captured at removal time, `ownerElement` returns
    // null, and a same-name `setAttribute` on the former owner
    // does NOT re-attach.
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'initial'); \
         var attr = d.getAttributeNode('id'); \
         var removed = d.removeAttributeNode(attr); \
         var sameObject = removed === attr; \
         var afterRemove = attr.value; \
         d.setAttribute('id', 'later'); \
         var afterReset = attr.value; \
         (sameObject && afterRemove === 'initial' && afterReset === 'initial' \
          && attr.ownerElement === null) \
           ? 'ok' : 'fail:' + afterRemove + '/' + afterReset;");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
// Copilot R12 #1 regression — `setNamedItem(detachedAttr)` /
// `setAttributeNode(detachedAttr)` must write the detached
// snapshot as the attribute value, not re-read from the source
// Attr's former owner (which would yield empty / stale data).
// Mirrors `Attr.prototype.value` precedence.
// ---------------------------------------------------------------------------

#[test]
fn set_named_item_uses_detached_snapshot_as_value() {
    // Source Attr is detached with value "snapshot".  Target has
    // no prior 'id'.  Result must be target.id === 'snapshot'.
    let out = run("var src = document.createElement('span'); \
         src.setAttribute('id', 'snapshot'); \
         var detached = src.removeAttributeNode(src.getAttributeNode('id')); \
         var target = document.createElement('div'); \
         target.attributes.setNamedItem(detached); \
         (target.getAttribute('id') === 'snapshot') \
           ? 'ok' : 'fail:' + target.getAttribute('id');");
    assert_eq!(out, "ok");
}

#[test]
fn element_set_attribute_node_uses_detached_snapshot_as_value() {
    let out = run("var src = document.createElement('span'); \
         src.setAttribute('data-v', 'kept'); \
         var detached = src.removeAttributeNode(src.getAttributeNode('data-v')); \
         var target = document.createElement('div'); \
         target.setAttributeNode(detached); \
         (target.getAttribute('data-v') === 'kept') \
           ? 'ok' : 'fail:' + target.getAttribute('data-v');");
    assert_eq!(out, "ok");
}

#[test]
fn cached_attr_stays_detached_after_remove_named_item_cycle() {
    // Symmetric with
    // `attr_held_across_remove_set_cycle_reads_snapshot_value` in
    // `tests_element_attributes.rs` but for the
    // `NamedNodeMap.removeNamedItem` detach path: the *previously
    // cached* Attr held by JS via `getAttributeNode` must also be
    // frozen at its removal-time value so `removeAttribute('x')` vs
    // `attributes.removeNamedItem('x')` produce the same observable
    // behaviour on JS-held wrappers (DOM remove an attribute step 3).
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'first'); \
         var a = d.getAttributeNode('id'); \
         d.attributes.removeNamedItem('id'); \
         var snapshotBefore = a.value; \
         var ownerBefore = a.ownerElement; \
         d.setAttribute('id', 'second'); \
         var snapshotAfter = a.value; \
         var ownerAfter = a.ownerElement; \
         (snapshotBefore === 'first' && ownerBefore === null \
          && snapshotAfter === 'first' && ownerAfter === null) \
           ? 'ok' : 'fail:' + snapshotBefore + '/' + snapshotAfter;");
    assert_eq!(out, "ok");
}

#[test]
fn removed_attr_stays_detached_after_same_name_set() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('id', 'first'); \
         var removed = d.attributes.removeNamedItem('id'); \
         var snapshotBefore = removed.value; \
         var ownerBefore = removed.ownerElement; \
         d.setAttribute('id', 'second'); \
         var snapshotAfter = removed.value; \
         var ownerAfter = removed.ownerElement; \
         (snapshotBefore === 'first' && ownerBefore === null \
          && snapshotAfter === 'first' && ownerAfter === null) \
           ? 'ok' : 'fail:' + snapshotBefore + '/' + snapshotAfter;");
    assert_eq!(out, "ok");
}

// ---------------------------------------------------------------------------
#[test]
fn attr_wrapper_cache_survives_unbind_until_document_release() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "var d = document.createElement('div'); \
         d.setAttribute('id', 'x'); \
         d.classList; d.dataset; d.getAttributeNode('id');",
    )
    .unwrap();
    assert!(
        count_wrapper_kind(&vm, WrapperKind::Attr) > 0,
        "Attr wrappers should be interned after getAttributeNode"
    );
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::ClassList), 1);
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::Dataset), 1);
    vm.unbind();
    assert_eq!(
        count_wrapper_kind(&vm, WrapperKind::Attr),
        1,
        "the document still owns this Attr registration"
    );
    assert_eq!(
        count_wrapper_kind(&vm, WrapperKind::ClassList),
        0,
        "ClassList wrappers must be cleared after unbind"
    );
    assert_eq!(
        count_wrapper_kind(&vm, WrapperKind::Dataset),
        0,
        "Dataset wrappers must be cleared after unbind"
    );
    vm.release_document_state();
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::Attr), 0);
    assert!(vm.inner.attr_states.is_empty());
}

// ---------------------------------------------------------------------------
// PR178 R3 regression — `Vm::unbind` must clear the T2a-slot
// per-attr DOMTokenList wrapper caches (`rel_list_wrapper_cache` /
// `link_rel_list_wrapper_cache` / `link_sizes_wrapper_cache`) for the
// same reason as `attr_wrapper_cache` / `class_list_wrapper_cache` /
// `dataset_wrapper_cache`.
// ---------------------------------------------------------------------------

#[test]
fn t2a_token_list_wrapper_caches_cleared_on_unbind() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // Touch each per-attr wrapper to populate its identity cache.
    vm.eval(
        "var a = document.createElement('a'); a.relList; \
         var l = document.createElement('link'); l.relList; l.sizes;",
    )
    .unwrap();
    assert!(
        count_wrapper_kind(&vm, WrapperKind::RelList) > 0
            && count_wrapper_kind(&vm, WrapperKind::LinkRelList) > 0
            && count_wrapper_kind(&vm, WrapperKind::LinkSizes) > 0,
        "T2a token-list wrappers should be interned after relList / sizes touch"
    );
    vm.unbind();
    assert_eq!(
        count_wrapper_kind(&vm, WrapperKind::RelList),
        0,
        "RelList wrappers must be cleared after unbind"
    );
    assert_eq!(
        count_wrapper_kind(&vm, WrapperKind::LinkRelList),
        0,
        "LinkRelList wrappers must be cleared after unbind"
    );
    assert_eq!(
        count_wrapper_kind(&vm, WrapperKind::LinkSizes),
        0,
        "LinkSizes wrappers must be cleared after unbind"
    );
}

#[test]
fn attribute_key_identity_order_and_reattachment() {
    let out = run(r"
        var el = document.createElement('div');
        var h = 'a\uD800', r = 'a\uFFFD', l = 'a\uDC00', p = 'a\uD83D\uDE00';
        var keys = [h, r, l, p], upper = 'A\uD800';
        keys.forEach(function(k, i) { el.setAttribute(k, i); });
        var m = el.attributes, a = el.getAttributeNode(h), b = el.getAttributeNode(r);
        el.setAttribute(upper, 'new');
        var checks = [
            el.getAttributeNames().join(',') === keys.join(','),
            m.length === 4 && m.item(4) === null,
            a !== b && m[0] === a && m[h] === a && m[r] === b,
            m[upper] === undefined && m.getNamedItem(upper) === a,
            m.getNamedItemNS(null, upper) === null,
            a.name === h && a.value === 'new' && b.value === '1',
            el.getAttribute(l) === '2' && el.getAttribute(p) === '3',
            el.cloneNode(false).getAttributeNames().join(',') === keys.join(',')
        ];
        var seen = [];
        for (var attr of m) seen.push(attr.name);
        checks.push(seen.join(',') === keys.join(','));
        checks.push(el.removeAttributeNode(a) === a && a.ownerElement === null);
        a.value = 'edited';
        checks.push(!el.hasAttribute(h) && el.getAttribute(h) === null && m[r] === b);
        el.setAttributeNode(a);
        checks.push(el.getAttribute(h) === 'edited' && m.item(3) === a);
        checks.push(el.toggleAttribute(h, true) && !el.toggleAttribute(h));
        checks.push(el.toggleAttribute(h) && !el.toggleAttribute(h, false) && m[r] === b);
        el.setAttribute(h, 'named');
        var removed = m.removeNamedItem(upper);
        checks.push(removed.name === h && removed.value === 'named' &&
                    removed.ownerElement === null && !el.hasAttribute(h) && m[r] === b);
        checks.join(',');
    ");
    assert_eq!(out, ["true"; 15].join(","));
}

#[test]
fn attribute_key_argument_order_precedes_validation() {
    let out = run(r"
        var el = document.createElement('div'), log = [];
        var name = {toString: function() { log.push('name'); return 'a\uD800/'; }};
        var value = {toString: function() { log.push('value'); throw 'stop'; }};
        try { el.setAttribute(name, value); } catch (e) { log.push(e); }
        log.push(el.attributes.length);
        log.join(',');
    ");
    assert_eq!(out, "name,value,stop,0");
}

#[test]
fn removed_selected_attribute_can_move_to_another_option() {
    for remove in ["o.removeAttribute('selected')", "o.defaultSelected = false"] {
        assert_eq!(
            run(&format!(
                r"
            var s = document.createElement('select');
            var o = s.appendChild(document.createElement('option'));
            o.setAttribute('selected','old');
            var a = o.getAttributeNode('selected');
            {remove};
            o.setAttribute('selected','new');
            var other = document.createElement('option');
            other.setAttributeNode(a);
            String(a.value === 'old' && a.ownerElement === other &&
                other.getAttributeNode('selected') === a && o.getAttributeNode('selected') !== a)
        "
            )),
            "true",
            "{remove}"
        );
    }
}

mod removal;
