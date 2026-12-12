//! Element attribute-method tests — `tagName` / `getAttribute` /
//! `setAttribute` / `removeAttribute` / `hasAttribute` /
//! `getAttributeNames` / `toggleAttribute` + `id` / `className`.
//!
//! Split out of [`super::tests_element_methods`] to keep that file
//! under the project's 1000-line convention.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;
use super::tests_element_methods::build_element_fixture;

// ---------------------------------------------------------------------------
// Attributes: tagName / getAttribute / setAttribute / …
// ---------------------------------------------------------------------------

#[test]
fn element_tag_name_is_upper_case() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let v = vm.eval("document.getElementById('root').tagName;").unwrap();
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "BODY");

    vm.unbind();
}

#[test]
fn attribute_key_preserves_isolated_surrogate() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, ..) = build_element_fixture(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let out = vm
        .eval(
            r"var el = document.getElementById('root');
              el.setAttribute('a\uD800', 'isolated');
              el.setAttribute('a\uFFFD', 'replacement');
              el.getAttribute('a\uD800') + ',' + el.getAttribute('a\uFFFD');",
        )
        .unwrap();
    let JsValue::String(sid) = out else { panic!() };
    assert_eq!(vm.get_string(sid), "isolated,replacement");
    vm.unbind();
}

#[test]
fn element_get_attribute_present_and_missing() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // body has id="root" and no class.
    let v = vm
        .eval("document.getElementById('root').getAttribute('id');")
        .unwrap();
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "root");

    assert!(matches!(
        vm.eval("document.getElementById('root').getAttribute('nonexistent');")
            .unwrap(),
        JsValue::Null
    ));

    vm.unbind();
}

#[test]
fn element_set_attribute_then_get_and_has() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    vm.eval(
        "var el = document.getElementById('root'); \
         el.setAttribute('data-x', 'hello');",
    )
    .unwrap();

    let v = vm
        .eval("document.getElementById('root').getAttribute('data-x');")
        .unwrap();
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "hello");

    assert!(matches!(
        vm.eval("document.getElementById('root').hasAttribute('data-x');")
            .unwrap(),
        JsValue::Boolean(true)
    ));
    assert!(matches!(
        vm.eval("document.getElementById('root').hasAttribute('missing');")
            .unwrap(),
        JsValue::Boolean(false)
    ));

    vm.unbind();
}

#[test]
fn element_remove_attribute_is_silent_when_missing() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // Grab the wrapper before removing the id — id-based lookup
    // would fail after removal.  Run the whole scenario in one
    // script so locals survive between statements.
    let v = vm
        .eval(
            "var el = document.getElementById('root');\n\
             el.removeAttribute('id');\n\
             el.removeAttribute('missing');\n\
             el.hasAttribute('id') ? 'bug' : 'ok';",
        )
        .unwrap();
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "ok");

    vm.unbind();
}

#[test]
fn element_remove_attribute_invalid_name_does_not_throw() {
    // WHATWG DOM §4.9 `removeAttribute` does NOT validate the qualified name
    // (no InvalidCharacterError — unlike setAttribute/toggleAttribute). B2-Slice-1
    // converged the VM `removeAttribute` native onto the record-producing
    // handler; this locks that the convergence did not inherit a spec-wrong
    // validate-on-remove throw (the prior `attr_remove` path never validated).
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let v = vm
        .eval(
            "var el = document.getElementById('root'); \
             el.removeAttribute('a b'); 'ok';",
        )
        .expect("removeAttribute('a b') must not throw on an invalid name");
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "ok");

    vm.unbind();
}

#[test]
fn element_get_attribute_names_is_array_in_insertion_order() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // div has class="box" (only one attr).  Add two more via setAttribute.
    let div_wrapper = vm.inner.create_element_wrapper(div);
    vm.set_global("_div", JsValue::Object(div_wrapper));
    vm.eval("_div.setAttribute('data-a', '1'); _div.setAttribute('data-b', '2');")
        .unwrap();
    let len = vm.eval("_div.getAttributeNames().length;").unwrap();
    let JsValue::Number(n) = len else { panic!() };
    assert!((n - 3.0).abs() < f64::EPSILON, "got {n}");

    // Each entry is a string.  Verify the first (original) slot.
    let first = vm.eval("_div.getAttributeNames()[0];").unwrap();
    let JsValue::String(sid) = first else {
        panic!()
    };
    assert_eq!(vm.get_string(sid), "class");

    vm.unbind();
}

#[test]
fn element_toggle_attribute_without_force_toggles_presence() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // First call: absent → add → returns true.  Value is empty string.
    let on = vm
        .eval("document.getElementById('root').toggleAttribute('hidden');")
        .unwrap();
    assert!(matches!(on, JsValue::Boolean(true)));
    assert!(matches!(
        vm.eval("document.getElementById('root').hasAttribute('hidden');")
            .unwrap(),
        JsValue::Boolean(true)
    ));
    // Second call: present → remove → returns false.
    let off = vm
        .eval("document.getElementById('root').toggleAttribute('hidden');")
        .unwrap();
    assert!(matches!(off, JsValue::Boolean(false)));
    assert!(matches!(
        vm.eval("document.getElementById('root').hasAttribute('hidden');")
            .unwrap(),
        JsValue::Boolean(false)
    ));

    vm.unbind();
}

#[test]
fn element_toggle_attribute_with_force_is_idempotent() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // force=true both times — still present, returns true.
    assert!(matches!(
        vm.eval("document.getElementById('root').toggleAttribute('hidden', true);")
            .unwrap(),
        JsValue::Boolean(true)
    ));
    assert!(matches!(
        vm.eval("document.getElementById('root').toggleAttribute('hidden', true);")
            .unwrap(),
        JsValue::Boolean(true)
    ));
    // force=false while present → remove.
    assert!(matches!(
        vm.eval("document.getElementById('root').toggleAttribute('hidden', false);")
            .unwrap(),
        JsValue::Boolean(false)
    ));
    // force=false while absent → still absent.
    assert!(matches!(
        vm.eval("document.getElementById('root').toggleAttribute('hidden', false);")
            .unwrap(),
        JsValue::Boolean(false)
    ));

    vm.unbind();
}

#[test]
fn element_id_reflected_getter_setter() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let v = vm.eval("document.getElementById('root').id;").unwrap();
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "root");

    vm.eval("document.getElementById('root').id = 'new-id';")
        .unwrap();
    let v = vm.eval("document.getElementById('new-id').id;").unwrap();
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "new-id");

    vm.unbind();
}

#[test]
fn element_class_name_reflects_class_attribute() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let p_wrapper = vm.inner.create_element_wrapper(p);
    vm.set_global("_p", JsValue::Object(p_wrapper));
    let v = vm.eval("_p.className;").unwrap();
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "intro");

    vm.eval("_p.className = 'foo bar';").unwrap();
    assert!(matches!(
        vm.eval("_p.getAttribute('class');").unwrap(),
        JsValue::String(_)
    ));
    let v = vm.eval("_p.className;").unwrap();
    let JsValue::String(sid) = v else { panic!() };
    assert_eq!(vm.get_string(sid), "foo bar");

    vm.unbind();
}

// ---------------------------------------------------------------------------
// DOM "remove an attribute" semantics (step 3) for cached-Attr detach + reattach via
// `removeAttribute` (Element method).  Mirrors
// `removed_attr_stays_detached_after_same_name_set` in
// `tests_named_node_map.rs`, which covers the `removeNamedItem` path
// for the freshly-allocated *returned* Attr.  These cover the
// *previously-cached* Attr held by JS through
// `getAttributeNode(name)` — the case that motivated
// PR `#11-attr-wrapper-cache-symmetric` (drift-hoist C5 follow-up).
// ---------------------------------------------------------------------------

#[test]
fn attr_held_across_remove_set_cycle_reads_snapshot_value() {
    // DOM remove an attribute (step 3): a JS-held Attr_A from `getAttributeNode` retains
    // its `'v1'` value as a snapshot after the attribute is removed,
    // independent of a same-name `setAttribute` re-adding the
    // attribute on the same element with value `'v2'`.  The next
    // `getAttributeNode` returns Attr_B — a fresh canonical wrapper
    // for the new live value.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let out = vm
        .eval(
            "var el = document.getElementById('root'); \
             el.setAttribute('data-x', 'v1'); \
             var a = el.getAttributeNode('data-x'); \
             el.removeAttribute('data-x'); \
             el.setAttribute('data-x', 'v2'); \
             var b = el.getAttributeNode('data-x'); \
             (a !== b && a.value === 'v1' && a.ownerElement === null \
              && b.value === 'v2' && b.ownerElement === el) \
               ? 'ok' : 'fail';",
        )
        .unwrap();
    let JsValue::String(sid) = out else { panic!() };
    assert_eq!(vm.get_string(sid), "ok");

    vm.unbind();
}

#[test]
fn attr_held_across_remove_only_reads_snapshot_value() {
    // Without the same-name re-set, the cached Attr stays detached
    // and continues to report the removal-time value via `.value`.
    // Confirms the snapshot is captured in `attr_remove`, not as a
    // side-effect of the subsequent `setAttribute` call.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let out = vm
        .eval(
            "var el = document.getElementById('root'); \
             el.setAttribute('data-y', 'snap'); \
             var a = el.getAttributeNode('data-y'); \
             el.removeAttribute('data-y'); \
             (a.value === 'snap' \
              && a.ownerElement === null \
              && el.hasAttribute('data-y') === false) ? 'ok' : 'fail';",
        )
        .unwrap();
    let JsValue::String(sid) = out else { panic!() };
    assert_eq!(vm.get_string(sid), "ok");

    vm.unbind();
}

#[test]
fn attr_held_across_mixed_case_remove_reads_snapshot_value() {
    // Codex R1 regression: an uppercase `removeAttribute('DATA-X')` lowercases to
    // `data-x` in the handler and removes it; the VM-local Attr-wrapper snapshot
    // must use the SAME canonical name, else the cached lowercase
    // `getAttributeNode('data-x')` wrapper is never frozen and `a.value` wrongly
    // tracks a later same-name write instead of staying frozen at removal time.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let out = vm
        .eval(
            "var el = document.getElementById('root'); \
             el.setAttribute('data-x', 'v1'); \
             var a = el.getAttributeNode('data-x'); \
             el.removeAttribute('DATA-X'); \
             el.setAttribute('data-x', 'v2'); \
             (a.value === 'v1' && a.ownerElement === null \
              && el.getAttribute('data-x') === 'v2') ? 'ok' : 'fail';",
        )
        .unwrap();
    let JsValue::String(sid) = out else { panic!() };
    assert_eq!(vm.get_string(sid), "ok");

    vm.unbind();
}

#[test]
fn attr_held_across_mixed_case_toggle_off_reads_snapshot_value() {
    // Codex R1 regression (toggle facet): `toggleAttribute('DATA-Y')` lowercases
    // to `data-y` and removes it; the VM detach precheck/snapshot must key on the
    // canonical name so the held `getAttributeNode('data-y')` wrapper freezes
    // (else it stays live and reattaches to a later same-name write).
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let out = vm
        .eval(
            "var el = document.getElementById('root'); \
             el.setAttribute('data-y', 'keep'); \
             var b = el.getAttributeNode('data-y'); \
             var removed = el.toggleAttribute('DATA-Y') === false; \
             el.setAttribute('data-y', 'new'); \
             (removed && b.value === 'keep' && b.ownerElement === null \
              && el.getAttribute('data-y') === 'new') ? 'ok' : 'fail';",
        )
        .unwrap();
    let JsValue::String(sid) = out else { panic!() };
    assert_eq!(vm.get_string(sid), "ok");

    vm.unbind();
}

#[test]
fn attr_identity_distinct_after_remove_set_cycle() {
    // Identity regression lock — pre-PR behaviour already passed
    // (`invalidate_attr_cache_entry` drops the entry); this test
    // pins that to prevent a future "symmetric invalidate" attempt
    // from collapsing Attr_A and Attr_B to the same wrapper.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let out = vm
        .eval(
            "var el = document.getElementById('root'); \
             el.setAttribute('data-id', 'first'); \
             var a = el.getAttributeNode('data-id'); \
             el.removeAttribute('data-id'); \
             el.setAttribute('data-id', 'second'); \
             var b = el.getAttributeNode('data-id'); \
             (a !== b) ? 'ok' : 'fail';",
        )
        .unwrap();
    let JsValue::String(sid) = out else { panic!() };
    assert_eq!(vm.get_string(sid), "ok");

    vm.unbind();
}

#[test]
fn attr_set_preserves_identity_without_remove() {
    // Asymmetric-by-design regression lock: repeated `setAttribute`
    // on the same name does NOT invalidate the wrapper cache.
    // `el.getAttributeNode('x') === el.getAttributeNode('x')`
    // continues to hold across a value-only mutation.  Prevents a
    // future "symmetric invalidate" change from breaking identity
    // preservation that JS authors rely on.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, _raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let out = vm
        .eval(
            "var el = document.getElementById('root'); \
             el.setAttribute('data-keep', 'a'); \
             var a = el.getAttributeNode('data-keep'); \
             el.setAttribute('data-keep', 'b'); \
             var b = el.getAttributeNode('data-keep'); \
             (a === b && a.value === 'b') ? 'ok' : 'fail';",
        )
        .unwrap();
    let JsValue::String(sid) = out else { panic!() };
    assert_eq!(vm.get_string(sid), "ok");

    vm.unbind();
}

#[test]
fn element_id_on_text_node_is_undefined() {
    // `id` / `className` live on Element.prototype, so Text wrappers
    // (which inherit via Node.prototype, not Element.prototype) must
    // NOT expose them.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _body, _p, _div, _span, raw, _com) = build_element_fixture(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let raw_wrapper = vm.inner.create_element_wrapper(raw);
    vm.set_global("_raw", JsValue::Object(raw_wrapper));
    let t = vm.eval("typeof _raw.id;").unwrap();
    let JsValue::String(sid) = t else { panic!() };
    assert_eq!(vm.get_string(sid), "undefined");

    vm.unbind();
}

#[test]
fn attribute_key_removal_preserves_sibling_identity() {
    use elidex_ecs::{Attributes, Namespace};
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, ..) = build_element_fixture(&mut dom);
    let foreign = [Namespace::Svg, Namespace::MathMl].map(|ns| {
        dom.create_element_ns(
            "x",
            ns,
            Attributes::default(),
            dom.node_document_for_new_nodes(doc),
        )
    });
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    for (name, el) in ["svg", "math"].into_iter().zip(foreign) {
        let wrapper = vm.inner.create_element_wrapper(el);
        vm.set_global(name, JsValue::Object(wrapper));
    }
    let result = vm.eval(r"
        var h = 'a\uD800', upper = 'A\uD800', r = 'a\uFFFD';
        var el = document.createElement('div');
        el.setAttribute(h, 'before');
        el.setAttribute(r, 'sibling');
        var a = el.getAttributeNode(h), b = el.getAttributeNode(r);
        el.setAttribute(upper, 'after');
        var live = a !== b && el.getAttributeNode(upper) === a &&
                   a.value === 'after' && b.value === 'sibling';
        el.removeAttribute(upper);
        function foreignRemoval(x) {
            x.setAttribute(h, 'lower');
            var lower = x.getAttributeNode(h);
            x.setAttribute(upper, 'upper');
            x.removeAttribute(upper);
            if (x.hasAttribute(upper) || x.getAttributeNode(h) !== lower) return false;
            x.setAttribute(upper, 'upper');
            x.removeAttributeNode(x.getAttributeNode(upper));
            return !x.hasAttribute(upper) && x.getAttributeNode(h) === lower && lower.value === 'lower';
        }
        live && !el.hasAttribute(h) && el.getAttributeNode(r) === b &&
            el.getAttribute(r) === 'sibling' && foreignRemoval(svg) && foreignRemoval(math);
    ").unwrap();
    assert_eq!(result, JsValue::Boolean(true));
    vm.unbind();
}
