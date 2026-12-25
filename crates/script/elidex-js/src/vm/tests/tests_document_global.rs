//! PR3 C9: `document` host global tests.
//!
//! Verifies that after `Vm::bind` the `document` getter answers a
//! `HostObject` wrapper of the bound document entity, that
//! `addEventListener`/`removeEventListener` resolve via the
//! `EventTarget.prototype` chain on it, and that wrapper identity
//! holds across rebinds.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::{bind_vm, listeners_on};
use super::super::value::{JsValue, ObjectKind};
use super::super::Vm;
use super::assert_eval_string;

#[test]
fn document_is_a_host_object_after_bind() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let JsValue::Object(doc_id) = vm.eval("document").unwrap() else {
        panic!("document must be an Object");
    };
    let ObjectKind::HostObject { entity_bits } = vm.inner.get_object(doc_id).kind else {
        panic!("document must be HostObject");
    };
    assert_eq!(
        entity_bits,
        doc.to_bits().get(),
        "document HostObject must wrap the document entity"
    );

    vm.unbind();
}

#[test]
fn document_inherits_event_target_methods() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // `addEventListener` is inherited via the prototype chain.
    vm.eval(
        "globalThis.h = function () {};
         document.addEventListener('DOMContentLoaded', globalThis.h);",
    )
    .unwrap();

    let entry_count = listeners_on(&mut vm, doc)
        .matching_all("DOMContentLoaded")
        .len();
    assert_eq!(
        entry_count, 1,
        "document.addEventListener must register on the document entity"
    );

    vm.unbind();
}

#[test]
fn document_identity_is_stable_across_rebinds() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let first = vm.eval("document").unwrap();
    vm.unbind();

    // Rebind without reinstalling HostData — the wrapper_cache entry
    // from the prior bind cycle must survive and reproduce the same
    // ObjectId (document identity stable across bind/unbind).
    // `bind_vm` is idempotent w.r.t. HostData: on this second call the
    // install step is skipped (HostData already present) and the
    // pre-existing wrapper_cache carries through.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let second = vm.eval("document").unwrap();

    assert_eq!(
        first, second,
        "document wrapper identity must persist across bind/unbind cycles"
    );

    vm.unbind();
}

/// What the VM promises for one document (VM-defined): unbinding and binding
/// it again leaves the global properties as script left them.
#[test]
fn rebinding_the_same_document_keeps_changed_globals() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.added = 1;
         globalThis.replacement = () => 2;
         fetch = replacement;
         delete globalThis.isNaN;",
    )
    .unwrap();
    vm.unbind();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert_eval_string(
        &mut vm,
        "[added, fetch === replacement, fetch(), typeof isNaN, 'isNaN' in globalThis].join('|')",
        "1|true|2|undefined|false",
    );
    vm.unbind();
}
