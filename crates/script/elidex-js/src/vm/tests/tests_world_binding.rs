//! A `Vm` belongs to the first `EcsDom` World it is bound to (VM-defined: no
//! spec defines Worlds or a bind).

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use std::panic::{catch_unwind, AssertUnwindSafe};

use elidex_ecs::{Attributes, EcsDom, Entity, MutationDispatcher, MutationEvent};
use elidex_script_session::SessionCore;

use super::super::host_data::HostData;
use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// A World holding a document with a `<body>`. Two of these have the same
/// entity bits for the same nodes.
fn page() -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    (dom, doc)
}

fn bind(vm: &mut Vm, session: &mut SessionCore, dom: &mut EcsDom, doc: Entity) {
    // SAFETY: every caller declares `session` and `dom` before `vm` and does
    // not touch them while the Vm is bound.
    unsafe { bind_vm(vm, session, dom, doc) };
}

/// A Vm that was bound to a World and unbound again.
fn bound_once(vm: &mut Vm, session: &mut SessionCore, dom: &mut EcsDom, doc: Entity) {
    bind(vm, session, dom, doc);
    vm.unbind();
}

#[test]
#[should_panic(expected = "belongs to another World")]
fn a_second_world_is_refused() {
    let mut session = SessionCore::new();
    let (mut first, first_doc) = page();
    let (mut second, second_doc) = page();
    let mut vm = Vm::new();
    bound_once(&mut vm, &mut session, &mut first, first_doc);
    bind(&mut vm, &mut session, &mut second, second_doc);
}

#[test]
#[should_panic(expected = "belongs to another World")]
fn a_second_world_is_refused_after_the_document_teardown() {
    let mut session = SessionCore::new();
    let (mut first, first_doc) = page();
    let (mut second, second_doc) = page();
    let mut vm = Vm::new();
    bind(&mut vm, &mut session, &mut first, first_doc);
    vm.teardown_document();
    bind(&mut vm, &mut session, &mut second, second_doc);
}

#[test]
#[should_panic(expected = "belongs to another World")]
fn replacing_the_host_state_does_not_undo_the_binding() {
    let mut session = SessionCore::new();
    let (mut first, first_doc) = page();
    let (mut second, second_doc) = page();
    let mut vm = Vm::new();
    bound_once(&mut vm, &mut session, &mut first, first_doc);
    *vm.host_data().unwrap() = HostData::new();
    bind(&mut vm, &mut session, &mut second, second_doc);
}

#[test]
#[should_panic(expected = "belongs to another World")]
fn a_worker_bind_refuses_a_second_world() {
    let mut session = SessionCore::new();
    let (mut first, first_doc) = page();
    let (mut second, second_doc) = page();
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    // SAFETY: `session` and the Worlds are declared before `vm` and are not
    // touched while it is bound.
    unsafe {
        vm.bind_worker(&raw mut session, &raw mut first, first_doc);
        vm.unbind();
        vm.bind_worker(&raw mut session, &raw mut second, second_doc);
    }
}

#[test]
#[should_panic(expected = "belongs to another World")]
fn a_world_swapped_into_the_same_address_is_refused() {
    let mut session = SessionCore::new();
    let (mut first, first_doc) = page();
    let (mut second, _) = page();
    let mut vm = Vm::new();
    bound_once(&mut vm, &mut session, &mut first, first_doc);
    std::mem::swap(&mut first, &mut second);
    bind(&mut vm, &mut session, &mut first, first_doc);
}

/// A dispatcher that discards every event.
struct Discard;

impl MutationDispatcher for Discard {
    fn dispatch(&mut self, _event: &MutationEvent<'_>, _dom: &mut EcsDom) {}
}

/// Bind, change the World inside the same `EcsDom` with `change`, bind again.
fn rebind_after(change: impl FnOnce(&mut EcsDom, Entity)) {
    let mut session = SessionCore::new();
    let (mut dom, doc) = page();
    let mut vm = Vm::new();
    bound_once(&mut vm, &mut session, &mut dom, doc);
    change(&mut dom, doc);
    bind(&mut vm, &mut session, &mut dom, doc);
}

#[test]
#[should_panic(expected = "belongs to another World")]
fn a_swapped_inner_world_is_refused() {
    rebind_after(|dom, _| {
        let (mut other, _) = page();
        std::mem::swap(dom.world_mut(), other.world_mut());
    });
}

#[test]
#[should_panic(expected = "has no identity")]
fn a_replaced_inner_world_is_refused() {
    rebind_after(|dom, _| drop(std::mem::take(dom.world_mut())));
}

#[test]
#[should_panic(expected = "has no identity")]
fn a_cleared_inner_world_is_refused() {
    rebind_after(|dom, _| dom.world_mut().clear());
}

#[test]
#[should_panic(expected = "has no identity")]
fn a_cleared_world_is_refused_when_the_old_bits_are_alive_again() {
    rebind_after(|dom, doc| {
        dom.world_mut().clear();
        while !dom.contains(doc) {
            dom.world_mut().spawn(());
        }
    });
}

#[test]
fn a_refused_bind_leaves_the_vm_unbound_and_the_world_untouched() {
    let mut session = SessionCore::new();
    let (mut first, first_doc) = page();
    let (mut second, second_doc) = page();
    let mut vm = Vm::new();
    bind(&mut vm, &mut session, &mut first, first_doc);
    vm.eval("globalThis.kept = 7;").unwrap();
    vm.unbind();

    let refusal = catch_unwind(AssertUnwindSafe(|| {
        bind(&mut vm, &mut session, &mut second, second_doc);
    }))
    .expect_err("the second World was accepted");
    let message = refusal.downcast_ref::<&str>().copied().unwrap_or_default();
    assert!(message.contains("belongs to another World"), "{message}");
    assert!(!vm.host_data().unwrap().is_bound());
    let has_window = second
        .world()
        .query::<&elidex_ecs::NodeKind>()
        .iter()
        .any(|kind| *kind == elidex_ecs::NodeKind::Window);
    assert!(!has_window);
    // Installing one returns the one that was there.
    assert!(second.set_mutation_dispatcher(Box::new(Discard)).is_none());
    second.clear_mutation_dispatcher();

    bind(&mut vm, &mut session, &mut first, first_doc);
    assert_eq!(vm.eval("kept;").unwrap(), JsValue::Number(7.0));
    vm.unbind();
}

#[test]
fn the_same_world_is_accepted_again() {
    let mut session = SessionCore::new();
    let (mut dom, doc) = page();
    let mut vm = Vm::new();
    bind(&mut vm, &mut session, &mut dom, doc);
    vm.eval("globalThis.kept = 7;").unwrap();
    vm.unbind();
    bind(&mut vm, &mut session, &mut dom, doc);
    assert_eq!(vm.eval("kept;").unwrap(), JsValue::Number(7.0));
    vm.unbind();
}

#[test]
fn the_same_world_is_accepted_after_the_document_teardown() {
    let mut session = SessionCore::new();
    let (mut dom, doc) = page();
    let mut vm = Vm::new();
    bind(&mut vm, &mut session, &mut dom, doc);
    vm.teardown_document();
    bind(&mut vm, &mut session, &mut dom, doc);
    vm.unbind();
}

#[test]
fn a_moved_dom_is_the_same_world() {
    let mut session = SessionCore::new();
    let (mut dom, doc) = page();
    let mut vm = Vm::new();
    bound_once(&mut vm, &mut session, &mut dom, doc);
    let mut moved = Box::new(dom);
    bind(&mut vm, &mut session, &mut moved, doc);
    vm.unbind();
}

#[test]
fn static_range_validity_is_not_ended_by_a_bracket() {
    let mut session = SessionCore::new();
    let (mut dom, doc) = page();
    let mut vm = Vm::new();
    bind(&mut vm, &mut session, &mut dom, doc);
    vm.eval(
        "var b = document.body; \
         globalThis.sr = new StaticRange({startContainer: b, startOffset: 0, \
                                          endContainer: b, endOffset: 0});",
    )
    .unwrap();
    assert_eq!(vm.eval("sr.isValid();").unwrap(), JsValue::Boolean(true));
    vm.unbind();
    assert_eq!(vm.eval("sr.isValid();").unwrap(), JsValue::Boolean(false));
    bind(&mut vm, &mut session, &mut dom, doc);
    assert_eq!(vm.eval("sr.isValid();").unwrap(), JsValue::Boolean(true));
    vm.unbind();
}
