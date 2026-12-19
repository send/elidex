//! The `Selection`'s range across a garbage collection.
//!
//! Selection API §2: "Once a selection is associated with a given range, it
//! must continue to be associated with that same range until this
//! specification requires otherwise." A collection is not such a requirement,
//! so the association holds when no script reference is left.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use super::super::test_helpers::{bind_vm, eval_num, eval_str, with_bound_vm};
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

/// Runs `body` against a bound VM after [`SELECT_AND_DROP`].
fn with_selected_vm(body: impl FnOnce(&mut Vm)) {
    with_bound_vm(
        // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard
        // unbinds, and no Rust reference to them outlives this closure.
        |vm, session, dom, doc| unsafe { bind_vm(vm, session, dom, doc) },
        |vm| {
            vm.eval(SELECT_AND_DROP).unwrap();
            body(vm);
        },
    );
}

#[test]
fn selected_range_survives_gc_without_script_references() {
    with_selected_vm(|vm| {
        vm.inner.collect_garbage();

        assert_eq!(eval_num(vm, "getSelection().rangeCount"), 1.0);
        assert_eq!(eval_str(vm, "getSelection().toString()"), "el");
    });
}

/// `addRange()` step 3 sets the range "by a strong reference (not by making a
/// copy)", so `getRangeAt(0)` returns the object that was added.
#[test]
fn get_range_at_returns_the_added_object_after_gc() {
    with_selected_vm(|vm| {
        vm.inner.collect_garbage();

        assert_eq!(eval_str(vm, "getSelection().getRangeAt(0).tag"), "same");
    });
}

/// `getSelection()` returns "the selection associated with this": the same
/// object on every call, with the properties script has set on it.
#[test]
fn get_selection_returns_the_same_object_after_gc() {
    with_selected_vm(|vm| {
        vm.eval("getSelection().tag = 'same';").unwrap();

        vm.inner.collect_garbage();

        assert_eq!(eval_str(vm, "getSelection().tag"), "same");
        assert_eq!(
            eval_str(vm, "String(getSelection() instanceof Selection)"),
            "true"
        );
    });
}

/// A `Selection` kept from an earlier bind sets the range although no
/// `getSelection()` call of this bind has created a wrapper.
#[test]
fn range_added_through_a_retained_selection_survives_gc() {
    with_bound_vm(
        |vm, session, dom, doc| {
            // SAFETY: the first bind ends at the `unbind` below, inside this
            // closure. `with_bound_vm` keeps `session` / `dom` live until its
            // guard ends the second, and no Rust reference to them is used
            // while the VM is bound.
            unsafe { bind_vm(vm, session, dom, doc) };
            vm.eval("globalThis.kept = getSelection();").unwrap();
            vm.unbind();
            unsafe { bind_vm(vm, session, dom, doc) };
        },
        |vm| {
            vm.eval(&SELECT_AND_DROP.replace("getSelection()", "kept"))
                .unwrap();

            vm.inner.collect_garbage();

            assert_eq!(eval_num(vm, "kept.rangeCount"), 1.0);
            assert_eq!(eval_str(vm, "kept.toString()"), "el");
        },
    );
}

/// The association is what keeps the range: once it ends, the range is
/// collectable.
#[test]
fn removed_range_is_collected() {
    with_selected_vm(|vm| {
        let ranges = |vm: &Vm| {
            let host = vm.inner.host_data.as_deref().expect("bound");
            host.range_instances.len()
        };
        assert_eq!(ranges(vm), 1);

        vm.eval("getSelection().removeAllRanges();").unwrap();
        vm.inner.collect_garbage();

        assert_eq!(ranges(vm), 0);
    });
}
