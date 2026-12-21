//! B2-Slice-3 — end-to-end `MutationObserver` integration for the
//! **node-identity attribute mutators** (`Attr.value` setter,
//! `Element.setAttributeNode` / `removeAttributeNode`,
//! `NamedNodeMap.setNamedItem` / `removeNamedItem`), driven by REAL JS
//! mutations, PLUS the whole-surface attribute-name casing fold.
//!
//! These five APIs now route their attribute write through the
//! record-producing `apply_set_attribute` / `apply_remove_attribute`
//! primitives (the same seam as Slice-1's generic `setAttribute` / Slice-2's
//! reflected setters), so every node-identity content-attribute write emits one
//! DOM §4.9 "attributes" record. The load-bearing negative controls are
//! (a) a *detached* `attr.value =` (set-an-existing-attribute-value step 1 —
//! record-less by construction, I1) and (b) `setAttributeNode(oldAttr)` where
//! `oldAttr === attr` (set-an-attribute step 4 — return-before-write, NO
//! record).
//!
//! The casing fold routes every name-based attribute lookup through the single
//! canonical `EcsDom::resolve_attribute_qname` (HTML-namespace-gated lowercase,
//! SVG / MathML case-preserved), so an HTML `getAttributeNode('ID')` finds
//! `id`, the VM `hasAttribute('ID')` matches the dom-api path, and an SVG
//! `viewBox` survives verbatim — while WebIDL `nnm['ID']` bracket access stays
//! case-sensitive (supported-property-names, no lookup-name lowercase).

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::{setup_with_root, setup_with_root_and_svg};

// ===========================================================================
// Record production (positive)
// ===========================================================================

#[test]
fn attribute_value_preserves_code_units() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
    let result = vm
        .eval(
            r"root.setAttribute('data-x', 'initial');
              var a = root.getAttributeNode('data-x');
              var values = [0xd800, 0xfffd, 0xdc00];
              var exact = true;
              for (var i = 0; i < values.length; i++) {
                  a.value = String.fromCharCode(values[i]);
                  var stored = root.getAttribute('data-x');
                  exact = exact && stored.length === 1 &&
                      stored.charCodeAt(0) === values[i] && a.value === stored;
              }
              exact",
        )
        .unwrap();
    assert_eq!(result, JsValue::Boolean(true));
}

/// `attr = el.getAttributeNode('id'); attr.value = 'x'` (ATTACHED) fires one
/// `attributes` record carrying the prior value as `oldValue`.
#[test]
fn attr_value_setter_attached_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('data-x', 'old'); \
         var attr = root.getAttributeNode('data-x'); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         attr.value = 'new';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].type === 'attributes' && records[0].target === root")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("records[0].attributeName === 'data-x'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("records[0].oldValue === 'old'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.getAttribute('data-x') === 'new'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// I4 — an attached `attr.value = sameValue` still fires a record (DOM §4.9
/// "change an attribute" queues unconditionally).
#[test]
fn attr_value_setter_same_value_still_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('data-x', 'same'); \
         var attr = root.getAttributeNode('data-x'); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         attr.value = 'same';",
    )
    .unwrap();

    assert_eq!(
        vm.eval("records.length").unwrap(),
        JsValue::Number(1.0),
        "same-value attr.value write must still queue a record (I4)"
    );
    assert_eq!(
        vm.eval("records[0].oldValue === 'same'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `el.setAttributeNode(freshDetachedAttr)` on a NEW name fires one record with
/// `oldValue === null`; on an EXISTING name fires one change record (set-an-
/// attribute step 6 "replace" → handle-changes ONCE, A1×A2) and returns the
/// prior Attr.
#[test]
fn set_attribute_node_fresh_then_replace_fires_records() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    // A detached source Attr comes from a prior removeAttributeNode (no JS
    // createAttribute) — §7 input-construction constraint.
    vm.eval(
        "var donor = document.createElement('span'); \
         donor.setAttribute('data-k', 'fresh'); \
         globalThis.detached = donor.removeAttributeNode(donor.getAttributeNode('data-k')); \
         globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         root.setAttributeNode(detached);",
    )
    .unwrap();
    assert_eq!(
        vm.eval("count").unwrap(),
        JsValue::Number(1.0),
        "fresh-name setAttributeNode fires one record"
    );
    assert_eq!(
        vm.eval("last[0].attributeName === 'data-k' && last[0].oldValue === null")
            .unwrap(),
        JsValue::Boolean(true),
        "fresh attribute → oldValue null"
    );
    assert_eq!(
        vm.eval("root.getAttribute('data-k') === 'fresh'").unwrap(),
        JsValue::Boolean(true)
    );

    // Replace the same name with another detached Attr → 1 change record,
    // returns the prior Attr (detached snapshot of the replaced value).
    vm.eval(
        "var donor2 = document.createElement('span'); \
         donor2.setAttribute('data-k', 'replaced'); \
         var det2 = donor2.removeAttributeNode(donor2.getAttributeNode('data-k')); \
         globalThis.prev = root.setAttributeNode(det2);",
    )
    .unwrap();
    assert_eq!(
        vm.eval("count").unwrap(),
        JsValue::Number(2.0),
        "replace fires a SECOND record (ONE change record, not remove+append)"
    );
    assert_eq!(
        vm.eval("last[0].attributeName === 'data-k' && last[0].oldValue === 'fresh'")
            .unwrap(),
        JsValue::Boolean(true),
        "replace record carries the replaced value as oldValue"
    );
    assert_eq!(
        vm.eval("prev.value === 'fresh' && prev.ownerElement === null")
            .unwrap(),
        JsValue::Boolean(true),
        "setAttributeNode returns the prior Attr, detached at the replaced value"
    );
    assert_eq!(
        vm.eval("root.getAttribute('data-k') === 'replaced'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `el.removeAttributeNode(attr)` fires one record (oldValue = removed value)
/// and returns the SAME (now-detached) Attr.
#[test]
fn remove_attribute_node_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('data-x', 'bye'); \
         var attr = root.getAttributeNode('data-x'); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         globalThis.returned = root.removeAttributeNode(attr); \
         globalThis.sameObject = (returned === attr);",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].type === 'attributes' && records[0].attributeName === 'data-x'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("records[0].oldValue === 'bye'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(vm.eval("sameObject").unwrap(), JsValue::Boolean(true));
    assert_eq!(
        vm.eval("returned.value === 'bye' && returned.ownerElement === null")
            .unwrap(),
        JsValue::Boolean(true),
        "removeAttributeNode returns the passed Attr, frozen at the removed value"
    );
    assert_eq!(
        vm.eval("root.hasAttribute('data-x')").unwrap(),
        JsValue::Boolean(false)
    );
    vm.unbind();
}

/// `el.attributes.setNamedItem(attr)` fires a record mirroring setAttributeNode.
#[test]
fn set_named_item_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "var donor = document.createElement('span'); \
         donor.setAttribute('data-n', 'via-nnm'); \
         var detached = donor.removeAttributeNode(donor.getAttributeNode('data-n')); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         root.attributes.setNamedItem(detached);",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'data-n' && records[0].oldValue === null")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.getAttribute('data-n') === 'via-nnm'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `el.attributes.removeNamedItem('x')` fires a record (oldValue = removed
/// value) and returns a FRESH detached Attr over the removed value.
#[test]
fn remove_named_item_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('data-x', 'gone'); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         globalThis.returned = root.attributes.removeNamedItem('data-x');",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'data-x' && records[0].oldValue === 'gone'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("returned.value === 'gone' && returned.ownerElement === null")
            .unwrap(),
        JsValue::Boolean(true),
        "removeNamedItem returns a fresh detached Attr over the removed value"
    );
    assert_eq!(
        vm.eval("root.hasAttribute('data-x')").unwrap(),
        JsValue::Boolean(false)
    );
    vm.unbind();
}

// ===========================================================================
// Negative controls (record-less by construction)
// ===========================================================================

/// I1 / A2×A2 — a DETACHED `attr.value =` (set-an-existing-attribute-value
/// step 1: element == null) mutates only the snapshot, reaching NO chokepoint,
/// so it fires NO record. The detached Attr comes from a prior
/// removeAttributeNode (no JS createAttribute).
#[test]
fn detached_attr_value_setter_fires_no_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('data-x', 'v0'); \
         globalThis.detached = root.removeAttributeNode(root.getAttributeNode('data-x')); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         detached.value = 'mutated';",
    )
    .unwrap();

    assert_eq!(
        vm.eval("records").unwrap(),
        JsValue::Null,
        "a detached attr.value write reaches no chokepoint → no record (I1)"
    );
    assert_eq!(
        vm.eval("detached.value === 'mutated'").unwrap(),
        JsValue::Boolean(true),
        "the detached snapshot is still updated in place"
    );
    assert_eq!(
        vm.eval("root.hasAttribute('data-x')").unwrap(),
        JsValue::Boolean(false),
        "the former owner is unaffected"
    );
    vm.unbind();
}

/// A1×A5 corner — `el.setAttributeNode(el.getAttributeNode('id'))` where
/// oldAttr IS attr: set-an-attribute step 4 returns attr BEFORE any change, so
/// NO record (and identity preserved).
#[test]
fn set_attribute_node_old_attr_is_attr_fires_no_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('id', 'self'); \
         globalThis.a = root.getAttributeNode('id'); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true}); \
         globalThis.ret = root.setAttributeNode(a);",
    )
    .unwrap();

    assert_eq!(
        vm.eval("records").unwrap(),
        JsValue::Null,
        "setAttributeNode(oldAttr===attr) returns before any write → no record"
    );
    assert_eq!(
        vm.eval("ret === a").unwrap(),
        JsValue::Boolean(true),
        "step 4 returns the same attr"
    );
    assert_eq!(
        vm.eval("root.getAttributeNode('id') === a").unwrap(),
        JsValue::Boolean(true),
        "identity preserved (no cache churn)"
    );
    vm.unbind();
}

/// The setNamedItem facet of the oldAttr===attr short-circuit: NO record.
#[test]
fn set_named_item_old_attr_is_attr_fires_no_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('id', 'self'); \
         globalThis.a = root.getAttributeNode('id'); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true}); \
         globalThis.ret = root.attributes.setNamedItem(a);",
    )
    .unwrap();

    assert_eq!(vm.eval("records").unwrap(), JsValue::Null);
    assert_eq!(vm.eval("ret === a").unwrap(), JsValue::Boolean(true));
    vm.unbind();
}

/// `removeNamedItem('missing')` throws NotFoundError BEFORE any mutation, so it
/// fires NO record.
#[test]
fn remove_named_item_missing_throws_and_fires_no_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true}); \
         globalThis.caught = null; \
         try { root.attributes.removeNamedItem('missing'); } \
         catch (e) { globalThis.caught = e.name; }",
    )
    .unwrap();

    assert_eq!(
        vm.eval("caught === 'NotFoundError'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("records").unwrap(),
        JsValue::Null,
        "an absent removeNamedItem throws before any mutation → no record"
    );
    vm.unbind();
}

// ===========================================================================
// Casing (whole-surface)
// ===========================================================================

/// HTML element: a mixed-case `getAttributeNode('ID')` finds the `id` attr (was
/// a latent miss before the casing fold), and `hasAttribute('ID')` (VM) matches.
#[test]
fn html_get_attribute_node_mixed_case_finds_lowercase() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    let out = vm
        .eval(
            "root.setAttribute('id', 'x'); \
             var byUpper = root.getAttributeNode('ID'); \
             var byLower = root.getAttributeNode('id'); \
             (byUpper !== null && byUpper === byLower \
              && root.hasAttribute('ID') && root.hasAttribute('id')) ? 'ok' : 'fail';",
        )
        .unwrap();
    assert_eq!(out, JsValue::String(vm.inner.strings.intern("ok")));
    vm.unbind();
}

/// VM `hasAttribute('ID')` path consistency with the dom-api `HasAttribute`
/// (the bug fix — both now route through the canonical resolver, so the VM
/// path no longer bypasses lowercasing).
#[test]
fn vm_has_attribute_matches_dom_api_path_on_mixed_case() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    // `setAttribute` (dom-api path) lowercases 'ID' → 'id'. The VM
    // `hasAttribute('ID')` must agree (lowercase) rather than do a raw
    // case-sensitive read that would miss.
    let out = vm
        .eval(
            "root.setAttribute('ID', 'x'); \
             (root.hasAttribute('ID') === true && root.hasAttribute('id') === true \
              && root.getAttribute('id') === 'x') ? 'ok' : 'fail';",
        )
        .unwrap();
    assert_eq!(out, JsValue::String(vm.inner.strings.intern("ok")));
    vm.unbind();
}

/// SVG element (parser-built, `Namespace::Svg`): `viewBox` is case-preserved —
/// `getAttribute('viewBox')` hits, `getAttribute('viewbox')` misses; the
/// `removeNamedItem('viewBox')` record's attributeName is the verbatim
/// `viewBox`.
#[test]
fn svg_view_box_case_preserved_and_record_verbatim() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root, _svg) = setup_with_root_and_svg(&mut vm, &mut session, &mut dom);

    // Case-preservation on read.
    assert_eq!(
        vm.eval("svg.getAttribute('viewBox') === '0 0 10 10'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("svg.getAttribute('viewbox') === null").unwrap(),
        JsValue::Boolean(true),
        "SVG attribute name must NOT collapse to lowercase"
    );
    assert_eq!(
        vm.eval("svg.getAttributeNode('viewBox') !== null").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("svg.getAttributeNode('viewbox') === null").unwrap(),
        JsValue::Boolean(true)
    );

    // removeNamedItem('viewBox') removes it and the record's attributeName is
    // the verbatim case-preserved name.
    vm.eval(
        "globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(svg, {attributes:true, attributeOldValue:true}); \
         svg.attributes.removeNamedItem('viewBox');",
    )
    .unwrap();
    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'viewBox'").unwrap(),
        JsValue::Boolean(true),
        "the record's attributeName is the case-preserved SVG name"
    );
    assert_eq!(
        vm.eval("records[0].oldValue === '0 0 10 10'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("svg.hasAttribute('viewBox')").unwrap(),
        JsValue::Boolean(false)
    );
    vm.unbind();
}

/// SVG `setAttribute('viewBox', v)` (the value-mode write through the resolver)
/// fires a record with the verbatim attributeName, and `removeAttribute` of the
/// case-preserved name removes it.
#[test]
fn svg_set_then_remove_attribute_case_preserved_records() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root, _svg) = setup_with_root_and_svg(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(svg, {attributes:true}); \
         svg.setAttribute('preserveAspectRatio', 'xMidYMid');",
    )
    .unwrap();
    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("last[0].attributeName === 'preserveAspectRatio'")
            .unwrap(),
        JsValue::Boolean(true),
        "SVG setAttribute keeps the case-preserved name in the record"
    );
    assert_eq!(
        vm.eval("svg.getAttribute('preserveAspectRatio') === 'xMidYMid'")
            .unwrap(),
        JsValue::Boolean(true)
    );

    vm.eval("svg.removeAttribute('preserveAspectRatio');")
        .unwrap();
    assert_eq!(
        vm.eval("count").unwrap(),
        JsValue::Number(2.0),
        "case-preserved removeAttribute fires the second record"
    );
    assert_eq!(
        vm.eval("svg.hasAttribute('preserveAspectRatio')").unwrap(),
        JsValue::Boolean(false)
    );
    vm.unbind();
}

/// Bracket access stays case-sensitive (NOT-applied lock): WebIDL
/// supported-property-names do NOT lowercase the lookup name. `nnm['id']` hits,
/// `nnm['ID']` is undefined (HTML); `svg.attributes['viewBox']` hits,
/// `['viewbox']` is undefined (SVG).
#[test]
fn bracket_access_stays_case_sensitive() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root, _svg) = setup_with_root_and_svg(&mut vm, &mut session, &mut dom);

    let out = vm
        .eval(
            "root.setAttribute('id', 'x'); \
             var htmlHit = root.attributes['id']; \
             var htmlMiss = root.attributes['ID']; \
             var svgHit = svg.attributes['viewBox']; \
             var svgMiss = svg.attributes['viewbox']; \
             (htmlHit !== undefined && htmlHit.value === 'x' \
              && htmlMiss === undefined \
              && svgHit !== undefined && svgHit.value === '0 0 10 10' \
              && svgMiss === undefined) ? 'ok' \
              : 'fail:' + (htmlHit && htmlHit.value) + '/' + htmlMiss + '/' \
                        + (svgHit && svgHit.value) + '/' + svgMiss;",
        )
        .unwrap();
    assert_eq!(out, JsValue::String(vm.inner.strings.intern("ok")));
    vm.unbind();
}

// ===========================================================================
// Wrapper identity / detach
// ===========================================================================

/// remove → same-name re-add allocates a FRESH canonical wrapper (the prior
/// held Attr stays detached at its snapshot), and the re-add is record-producing.
#[test]
fn remove_then_readd_allocates_fresh_wrapper_and_records() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('data-x', 'first'); \
         var held = root.getAttributeNode('data-x'); \
         globalThis.count = 0; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; }); \
         mo.observe(root, {attributes:true}); \
         root.removeAttributeNode(held); \
         root.setAttribute('data-x', 'second'); \
         globalThis.fresh = root.getAttributeNode('data-x'); \
         globalThis.heldStaysSnapshot = (held.value === 'first' && held.ownerElement === null); \
         globalThis.freshIsCanonical = (fresh !== held && fresh.value === 'second');",
    )
    .unwrap();

    assert_eq!(
        vm.eval("count").unwrap(),
        JsValue::Number(2.0),
        "removeAttributeNode + same-name setAttribute each fire a record"
    );
    assert_eq!(
        vm.eval("heldStaysSnapshot").unwrap(),
        JsValue::Boolean(true),
        "the held detached wrapper keeps its removal-time snapshot"
    );
    assert_eq!(
        vm.eval("freshIsCanonical").unwrap(),
        JsValue::Boolean(true),
        "a same-name re-add allocates a fresh canonical wrapper distinct from the held one"
    );
    vm.unbind();
}

#[test]
fn attr_value_uses_attachment_after_conversion() {
    for (setup, conversion, expected) in [
        (
            "",
            "root.removeAttribute('x'); root.setAttribute('x', replacement); return high;",
            "a.value === high && root.getAttribute('x') === replacement &&
             r.length === 2 && r[0].oldValue === low && r[1].oldValue === null && !threw",
        ),
        (
            "a.value = replacement; root.removeAttribute('x');",
            "root.setAttributeNode(a); return high;",
            "a.value === high && root.getAttribute('x') === high &&
             r.length === 2 && r[0].oldValue === null && r[1].oldValue === replacement && !threw",
        ),
        (
            "",
            "root.setAttribute('x', replacement); return high;",
            "a.value === high && root.getAttribute('x') === high &&
             r.length === 2 && r[0].oldValue === low && r[1].oldValue === replacement && !threw",
        ),
        (
            "",
            "root.setAttribute('x', replacement); throw sentinel;",
            "threw && a.value === replacement && root.getAttribute('x') === replacement &&
             r.length === 1 && r[0].oldValue === low",
        ),
        (
            "",
            "throw sentinel;",
            "threw && a.value === low && root.getAttribute('x') === low && r.length === 0",
        ),
    ] {
        let mut vm = Vm::new();
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
        let script = format!(
            "var low = String.fromCharCode(0xdc00), high = String.fromCharCode(0xd800);
             var replacement = String.fromCharCode(0xfffd), sentinel = {{}};
             root.setAttribute('x', low);
             var a = root.getAttributeNode('x');
             {setup}
             var mo = new MutationObserver(function() {{}});
             mo.observe(root, {{attributes:true, attributeOldValue:true}});
             var calls = 0, threw = false;
             try {{
                 a.value = {{toString: function() {{ calls++; {conversion} }} }};
             }} catch (e) {{
                 if (e !== sentinel) throw e;
                 threw = true;
             }}
             var r = mo.takeRecords();
             calls === 1 && ({expected})"
        );
        assert_eq!(
            vm.eval(&script).unwrap(),
            JsValue::Boolean(true),
            "{conversion}"
        );
    }
}

#[test]
fn attribute_observer_distinguishes_absence_and_repeated_units() {
    for capture in [false, true] {
        let mut vm = Vm::new();
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
        let result = vm
            .eval(&format!(
                r"
            var high = String.fromCharCode(0xd800);
            var replacement = String.fromCharCode(0xfffd);
            var mo = new MutationObserver(function() {{}});
            mo.observe(root, {{attributes:true, attributeOldValue:{capture}}});
            root.setAttribute('x',high);
            root.setAttribute('x',high);
            root.setAttribute('x',replacement);
            root.removeAttribute('x');
            root.removeAttribute('x');
            var r = mo.takeRecords();
            r.length === 4 && r[0].oldValue === null &&
            r[1].oldValue === ({capture} ? high : null) &&
            r[2].oldValue === ({capture} ? high : null) &&
            r[3].oldValue === ({capture} ? replacement : null)
        "
            ))
            .unwrap();
        assert_eq!(
            result,
            JsValue::Boolean(true),
            "old value capture {capture}"
        );
        vm.unbind();
    }
}

#[test]
fn attribute_units_survive_named_map_dataset_clone_and_serialization() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
    vm.eval(r"
        globalThis.el = document.createElement('span');
        globalThis.high = String.fromCharCode(0xd800);
        var tail = String.fromCharCode(0xdc00, 0xd83d, 0xde00, 0xfffd, 0);
        globalThis.values = ['', high, String.fromCharCode(0xfffd), high + String.fromCharCode(38,34,160,60,62) + tail];
        globalThis.escaped = ['', high, values[2], high + '&amp;&quot;&nbsp;&lt;&gt;' + tail];
    ").unwrap();
    for i in 0..4 {
        let result = vm
            .eval(&format!(
                r#"
            var v = values[{i}];
            var missing = el.getAttribute('data-x') === null;
            el.dataset.x = v;
            var a = el.attributes.getNamedItem('data-x');
            var live = a.value === v && el.getAttribute('data-x') === v &&
                el.dataset.x === v && el.cloneNode(false).getAttribute('data-x') === v &&
                el.outerHTML === '<span data-x="' + escaped[{i}] + '"></span>';
            el.attributes.removeNamedItem('data-x');
            missing && live && a.value === v && el.getAttribute('data-x') === null
        "#
            ))
            .unwrap();
        assert_eq!(result, JsValue::Boolean(true), "case {i}");
    }
    vm.unbind();
}

#[test]
fn attribute_upgrade_and_changes_keep_callback_units() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
    vm.eval(
        r"
        globalThis.high = String.fromCharCode(0xd800);
        globalThis.replacement = String.fromCharCode(0xfffd);
        globalThis.log = [];
        globalThis.el = document.createElement('unit-test');
        el.setAttribute('x', high);
        root.appendChild(el);
        class UnitTest extends HTMLElement {
            static get observedAttributes() { return ['x']; }
            attributeChangedCallback(n, o, v) { log.push([n,o,v]); }
        }
        customElements.define('unit-test', UnitTest);
    ",
    )
    .unwrap();
    vm.eval(
        "el.setAttribute('x', replacement); el.removeAttribute('x'); el.setAttribute('x',high);",
    )
    .unwrap();
    let result = vm
        .eval(
            r"
        log.length === 4 &&
        log.every(function(t) { return t[0] === 'x'; }) &&
        log[0][1] === null && log[0][2] === high &&
        log[1][1] === high && log[1][2] === replacement &&
        log[2][1] === replacement && log[2][2] === null &&
        log[3][1] === null && log[3][2] === high
    ",
        )
        .unwrap();
    assert_eq!(result, JsValue::Boolean(true));
    vm.unbind();
}

#[test]
fn attribute_replacement_returns_exact_snapshot_once() {
    for replace in [
        "root.setAttributeNode(a)",
        "root.attributes.setNamedItem(a)",
    ] {
        let mut vm = Vm::new();
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
        let result = vm
            .eval(&format!(
                r"
            var high = String.fromCharCode(0xd800);
            var replacement = String.fromCharCode(0xfffd);
            root.setAttribute('x', '');
            var a = root.attributes.removeNamedItem('x');
            root.setAttribute('x', high);
            var mo = new MutationObserver(function() {{}});
            mo.observe(root, {{attributes:true, attributeOldValue:true}});
            a.value = replacement;
            var detached = mo.takeRecords().length === 0;
            var snapshot = {replace};
            var r = mo.takeRecords();
            {replace};
            detached && snapshot.value === high && root.getAttribute('x') === replacement &&
            r.length === 1 && r[0].oldValue === high && mo.takeRecords().length === 0
        "
            ))
            .unwrap();
        assert_eq!(result, JsValue::Boolean(true), "{replace}");
        vm.unbind();
    }
}

#[test]
fn legacy_own_moved_svg_attribute_has_index_but_no_html_name() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    setup_with_root_and_svg(&mut vm, &mut session, &mut dom);
    let result = vm
        .eval(
            r"
        const m=document.createElement('div').attributes;
        const before=Object.getOwnPropertyNames(svg.attributes).join();
        m.setNamedItem(svg.attributes.removeNamedItem('viewBox'));

        [before,m.length,m[0].name,Object.getOwnPropertyNames(m).join(),
         m.viewBox===undefined,m.hasOwnProperty('viewBox'),'viewBox' in m].join('|')
    ",
        )
        .unwrap();
    assert_eq!(
        result,
        JsValue::String(
            vm.inner
                .strings
                .intern("0,viewBox|1|viewBox|0|true|false|false")
        )
    );
    vm.unbind();
}
