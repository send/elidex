use super::{bind_vm, EcsDom, JsValue, SessionCore, Vm};

// ── S5-6b §4.3.1: no-double-fire pin (§7.2) ───────────────────────────
//
// The mutation stream is partitioned into two disjoint custody chains by
// construction:
//   - VM-native mutations (via `apply_*` → the bind-installed dispatcher)
//     enqueue CE reactions + queue observer records INTERNALLY, and never
//     enter `SessionCore::pending` (so `flush` returns them EMPTY);
//   - external records reach CE + observers ONLY through
//     `deliver_mutation_records` (record→CE via the single classification +
//     observer delivery), which the shell runs on the flush output.
// This test drives BOTH in one turn and asserts each mutation produces
// exactly ONE observer record + (for the custom element) one CE reaction —
// no path double-hears the other's mutation.

/// Read a JS expression that must evaluate to a string.
fn eval_string(vm: &mut Vm, expr: &str) -> String {
    match vm.eval(expr).expect("eval failed") {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        other => panic!("expected string from `{expr}`, got {other:?}"),
    }
}

#[test]
fn no_double_fire_vm_native_and_external_record_same_turn() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    // Build the tree by hand so `body`'s entity is captured pre-bind for the
    // synthetic external record below.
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
        "globalThis.moLog = []; \
         globalThis.ceLog = []; \
         class XEl extends HTMLElement { \
             static get observedAttributes() { return ['data-x']; } \
             attributeChangedCallback(n, o, v) { globalThis.ceLog.push(n + '=' + v); } \
         } \
         customElements.define('x-el', XEl); \
         globalThis.el = document.createElement('x-el'); \
         document.body.appendChild(globalThis.el); \
         globalThis.mo = new MutationObserver(function (recs) { \
             for (const r of recs) { globalThis.moLog.push(r.type + ':' + (r.attributeName || '')); } \
         }); \
         globalThis.mo.observe(document.body, { subtree: true, attributes: true });",
    )
    .expect("setup failed");
    // Drop the setup's connectedCallback / any records so the two mutations
    // below are isolated.
    vm.eval("globalThis.moLog = []; globalThis.ceLog = [];")
        .expect("reset failed");

    // (1) VM-native mutation on the custom element: rides the dispatcher (CE)
    //     + the VM's internal observer queue — settles at this eval's tail.
    vm.eval("globalThis.el.setAttribute('data-x', 'native');")
        .expect("native mutate failed");

    // (2) External record for `body` (a synthetic layout/shell-buffered
    //     record) delivered via the embedder entry — record→CE (no CE here,
    //     body is not custom) + observer delivery.
    let external = elidex_script_session::MutationRecord {
        kind: elidex_script_session::MutationKind::Attribute,
        target: body,
        added_nodes: Vec::new(),
        removed_nodes: Vec::new(),
        previous_sibling: None,
        next_sibling: None,
        attribute_name: Some("data-ext".into()),
        old_value: None,
        after_insertion: false,
        parent_was_connected: false,
    };
    vm.deliver_mutation_records(&[external]);

    // Exactly one observer record per mutation — no duplication from either
    // custody chain double-hearing the other's mutation.
    let mo_log = eval_string(&mut vm, "globalThis.moLog.join('|')");
    assert_eq!(
        mo_log, "attributes:data-x|attributes:data-ext",
        "each mutation must deliver exactly one observer record (got: {mo_log})"
    );
    // The custom element's observed-attribute change fired exactly one CE
    // reaction (via the dispatcher); the external body record produced none.
    let ce_log = eval_string(&mut vm, "globalThis.ceLog.join('|')");
    assert_eq!(
        ce_log, "data-x=native",
        "the VM-native custom-element mutation must fire exactly one CE reaction (got: {ce_log})"
    );

    // The VM-native mutation never entered `SessionCore::pending`, so a shell
    // `flush` sees nothing to re-deliver through `deliver_mutation_records` —
    // the structural guarantee that the record leg cannot double-hear it.
    vm.unbind();
    let residual = session.flush(&mut dom);
    assert!(
        residual.is_empty(),
        "VM-native mutations must not buffer in SessionCore::pending (got {} records)",
        residual.len()
    );
}

// ── S5-6b: mutation-time `isParentConnected` capture (record leg) ──────
//
// WHATWG DOM enqueues the custom-element reaction DURING the mutation, on the
// parent's connectivity captured SYNCHRONOUSLY at that moment — remove step 12
// `isParentConnected` for `disconnectedCallback`, and §4.2.3 insertion "if
// parent is connected" for `connectedCallback`. The record leg must therefore
// gate BOTH directions on `MutationRecord::parent_was_connected` (captured at
// mutation time by the engine-independent apply path), NOT on the target's
// connectivity re-derived at delivery — otherwise a *later* record in the same
// batch that detaches the parent wrongly suppresses the earlier mutation's
// reaction (symmetric on the add and remove sides).
//
// Both tests drive the record leg (`deliver_mutation_records`) with
// hand-built `MutationRecord`s and the VM bound throughout — the record leg
// is exercised in isolation because no `apply_*` mutation is run to trip the
// bind-installed CE mutation-event dispatcher (the established
// `tests_mutation_observer::delivery` pattern). The setup builds a custom
// element under a DISCONNECTED parent so its connectivity at delivery is
// `false`, forcing the gate to consult the captured `parent_was_connected`.
// (The apply-path capture itself is regression-covered by the real-mutation
// tests above, e.g. `connected_callback_fires_on_append`.)

/// Read the sole child of `entity` from the VM's bound DOM (via `dom_shared`,
/// not the raw `dom` alias — honours `bind_vm`'s no-alias contract).
fn only_child_of(vm: &mut Vm, entity: elidex_ecs::Entity) -> elidex_ecs::Entity {
    let hd = vm.host_data().expect("bound");
    let children = hd.dom_shared().children(entity);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

#[test]
fn record_leg_disconnected_gate_uses_captured_parent_connectedness() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    // doc > html > body is connected; `p` is a DETACHED div — so `p`'s
    // connectivity at record-delivery time is `false`, but a removal of its
    // child was captured while `p` was (hypothetically) connected.
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    let p = dom.create_element_ownerless_fixture("div", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    // NB: `p` is deliberately NOT attached to `body`.

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let p_wrapper = vm.inner.create_element_wrapper(p);
    vm.set_global("pdiv", JsValue::Object(p_wrapper));

    vm.eval(
        "globalThis.log = []; \
         class DEl extends HTMLElement { \
             connectedCallback() { globalThis.log.push('C'); } \
             disconnectedCallback() { globalThis.log.push('D'); } \
         } \
         customElements.define('d-el', DEl); \
         globalThis.ce = document.createElement('d-el'); \
         globalThis.pdiv.appendChild(globalThis.ce);",
    )
    .expect("setup failed");
    // ce sits under the detached `p`, so no connectedCallback fired.
    assert_eq!(
        eval_string(&mut vm, "globalThis.log.join('|')"),
        "",
        "ce under a disconnected parent must not fire connectedCallback"
    );

    let ce = only_child_of(&mut vm, p);
    assert!(
        !vm.host_data().expect("bound").dom_shared().is_connected(p),
        "p is disconnected at delivery time"
    );

    // A removal record whose target `p` is DISCONNECTED at delivery but whose
    // `parent_was_connected` was captured `true` at mutation time (DOM remove
    // step-12 isParentConnected). The OLD batch-final `is_connected(target)`
    // gate would wrongly skip this record; the split gate consults
    // `parent_was_connected`.
    let rec = elidex_script_session::MutationRecord {
        kind: elidex_script_session::MutationKind::ChildList,
        target: p,
        added_nodes: Vec::new(),
        removed_nodes: vec![ce],
        previous_sibling: None,
        next_sibling: None,
        attribute_name: None,
        old_value: None,
        after_insertion: false,
        parent_was_connected: true,
    };
    vm.deliver_mutation_records(&[rec]);
    vm.inner.flush_ce_reactions();

    let log = eval_string(&mut vm, "globalThis.log.join('|')");
    assert_eq!(
        log, "D",
        "disconnectedCallback must fire from the captured `parent_was_connected` \
         even though the record's target is disconnected at delivery (got: {log:?})"
    );
    vm.unbind();
}

#[test]
fn record_leg_added_gate_uses_captured_parent_connectedness() {
    // The symmetric add side (Codex R2): §4.2.3 insertion evaluates "if parent
    // is connected" AT INSERTION, so `connectedCallback` must gate on the
    // captured `parent_was_connected`, NOT on `is_connected(target)` re-derived
    // at batch-final delivery. A transient-connected insert — parent connected
    // when the child was added, then detached by a LATER same-batch record —
    // therefore STILL fires connectedCallback even though the target reads
    // disconnected at delivery. (The old batch-final `is_connected(target)` gate
    // wrongly suppressed it — the add-side twin of the remove-side bug.)
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    // Same shape as the disconnected test: `p` is a DETACHED div, so `p`'s
    // connectivity at delivery is `false`, forcing the gate onto the captured
    // `parent_was_connected`.
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    let p = dom.create_element_ownerless_fixture("div", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    // NB: `p` is deliberately NOT attached to `body`.

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let p_wrapper = vm.inner.create_element_wrapper(p);
    vm.set_global("pdiv", JsValue::Object(p_wrapper));

    vm.eval(
        "globalThis.log = []; \
         class DEl extends HTMLElement { \
             connectedCallback() { globalThis.log.push('C'); } \
             disconnectedCallback() { globalThis.log.push('D'); } \
         } \
         customElements.define('d-el', DEl); \
         globalThis.ce = document.createElement('d-el'); \
         globalThis.pdiv.appendChild(globalThis.ce);",
    )
    .expect("setup failed");
    // ce sits under the detached `p`, so the real insertion fired no C.
    assert_eq!(
        eval_string(&mut vm, "globalThis.log.join('|')"),
        "",
        "ce under a disconnected parent must not fire connectedCallback"
    );

    let ce = only_child_of(&mut vm, p);
    assert!(
        !vm.host_data().expect("bound").dom_shared().is_connected(p),
        "p is disconnected at delivery time"
    );

    // An add record whose target `p` is DISCONNECTED at delivery but whose
    // `parent_was_connected` was captured `true` at insertion time (§4.2.3 "if
    // parent is connected", before a later same-batch record detached `p`). The
    // OLD batch-final `is_connected(target)` gate would wrongly skip it; the
    // unified gate consults `parent_was_connected`.
    let rec = elidex_script_session::MutationRecord {
        kind: elidex_script_session::MutationKind::ChildList,
        target: p,
        added_nodes: vec![ce],
        removed_nodes: Vec::new(),
        previous_sibling: None,
        next_sibling: None,
        attribute_name: None,
        old_value: None,
        after_insertion: false,
        parent_was_connected: true,
    };
    vm.deliver_mutation_records(&[rec]);
    vm.inner.flush_ce_reactions();

    let log = eval_string(&mut vm, "globalThis.log.join('|')");
    assert_eq!(
        log, "C",
        "connectedCallback must fire from the captured `parent_was_connected` even \
         though the record's target is disconnected at delivery (got: {log:?})"
    );
    vm.unbind();
}

#[test]
fn attribute_key_external_record_preserves_observed_name() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = super::build_doc(&mut dom);
    let body = dom.children(dom.children(doc)[0])[0];
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(r"
        globalThis.events = [];
        class Exact extends HTMLElement {
            static get observedAttributes() { return ['a\uD800']; }
            attributeChangedCallback(n, o, v) { events.push((n === 'a\uD800') + ':' + o + ':' + v); }
        }
        customElements.define('x-exact', Exact);
        var el = document.createElement('x-exact');
        document.body.appendChild(el);
        el.setAttribute('a\uD800', 'high');
        el.setAttribute('a\uFFFD', 'other');
    ").unwrap();
    vm.inner.flush_ce_reactions();
    vm.eval("globalThis.events = [];").unwrap();
    let el = only_child_of(&mut vm, body);
    let records = [0xfffd, 0xd800].map(|unit| {
        elidex_script_session::attribute_record(
            el,
            elidex_plugin::DomString::from_units(vec![0x61, unit]),
            Some("old".into()),
        )
    });
    vm.deliver_mutation_records(&records);
    vm.inner.flush_ce_reactions();
    assert_eq!(eval_string(&mut vm, "events.join(',')"), "true:old:high");
    vm.unbind();
}
