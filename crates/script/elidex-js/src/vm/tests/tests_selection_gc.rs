//! The `Selection`'s range across a garbage collection.
//!
//! Selection API §2: "Once a selection is associated with a given range, it
//! must continue to be associated with that same range until this
//! specification requires otherwise." A collection is not such a requirement,
//! so the association holds when no script reference is left.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::{bind_vm, eval_num, eval_str};
use super::super::Vm;

/// Selects "el" of "hello" from a function scope, so that neither the `Range`
/// nor the `Selection` is reachable from script afterwards.
const SELECT_AND_DROP: &str = "(function () {\
         var root = document.createElement('div');\
         document.appendChild(root);\
         var t = document.createTextNode('hello');\
         root.appendChild(t);\
         var r = document.createRange();\
         r.setStart(t, 1);\
         r.setEnd(t, 3);\
         r.tag = 'same';\
         getSelection().addRange(r);\
     })();";

fn selected_vm(session: &mut SessionCore, dom: &mut EcsDom) -> Vm {
    let mut vm = Vm::new();
    let doc = dom.create_document_root();
    unsafe { bind_vm(&mut vm, session, dom, doc) };
    vm.eval(SELECT_AND_DROP).unwrap();
    vm
}

#[test]
fn selected_range_survives_gc_without_script_references() {
    let (mut session, mut dom) = (SessionCore::new(), EcsDom::new());
    let mut vm = selected_vm(&mut session, &mut dom);

    vm.inner.collect_garbage();

    assert_eq!(eval_num(&mut vm, "getSelection().rangeCount"), 1.0);
    assert_eq!(eval_str(&mut vm, "getSelection().toString()"), "el");
    vm.unbind();
}

/// `addRange()` step 3 sets the range "by a strong reference (not by making a
/// copy)", so `getRangeAt(0)` returns the object that was added.
#[test]
fn get_range_at_returns_the_added_object_after_gc() {
    let (mut session, mut dom) = (SessionCore::new(), EcsDom::new());
    let mut vm = selected_vm(&mut session, &mut dom);

    vm.inner.collect_garbage();

    assert_eq!(
        eval_str(&mut vm, "getSelection().getRangeAt(0).tag"),
        "same"
    );
    vm.unbind();
}

/// `getSelection()` returns "the selection associated with this": the same
/// object on every call, with the properties script has set on it.
#[test]
fn get_selection_returns_the_same_object_after_gc() {
    let (mut session, mut dom) = (SessionCore::new(), EcsDom::new());
    let mut vm = selected_vm(&mut session, &mut dom);
    vm.eval("getSelection().tag = 'same';").unwrap();

    vm.inner.collect_garbage();

    assert_eq!(eval_str(&mut vm, "getSelection().tag"), "same");
    assert_eq!(
        eval_str(&mut vm, "String(getSelection() instanceof Selection)"),
        "true"
    );
    vm.unbind();
}

/// A `Selection` kept from an earlier bind sets the range although no
/// `getSelection()` call of this bind has created a wrapper.
#[test]
fn range_added_through_a_retained_selection_survives_gc() {
    let (mut session, mut dom) = (SessionCore::new(), EcsDom::new());
    let mut vm = Vm::new();
    let doc = dom.create_document_root();
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    vm.eval("globalThis.kept = getSelection();").unwrap();
    vm.unbind();
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    vm.eval(&SELECT_AND_DROP.replace("getSelection()", "kept"))
        .unwrap();

    vm.inner.collect_garbage();

    assert_eq!(eval_num(&mut vm, "kept.rangeCount"), 1.0);
    assert_eq!(eval_str(&mut vm, "kept.toString()"), "el");
    vm.unbind();
}

/// The association is what keeps the range: once it ends, the range is
/// collectable.
#[test]
fn removed_range_is_collected() {
    let (mut session, mut dom) = (SessionCore::new(), EcsDom::new());
    let mut vm = selected_vm(&mut session, &mut dom);
    let ranges = |vm: &Vm| {
        let host = vm.inner.host_data.as_deref().expect("bound");
        host.range_instances.len()
    };
    assert_eq!(ranges(&vm), 1);

    vm.eval("getSelection().removeAllRanges();").unwrap();
    vm.inner.collect_garbage();

    assert_eq!(ranges(&vm), 0);
    vm.unbind();
}
