//! The shared EventTarget prototype, feature exposure and binding lifetime.

use super::super::value::{JsValue, ObjectKind, PropertyKey, PropertyValue};
use super::super::Vm;

#[test]
fn event_target_prototype_is_allocated() {
    let vm = Vm::new();
    assert!(
        vm.inner.event_target_prototype.is_some(),
        "register_globals() must allocate EventTarget.prototype"
    );
}

#[test]
fn event_target_prototype_exposes_three_methods() {
    let mut vm = Vm::new();
    let proto_id = vm
        .inner
        .event_target_prototype
        .expect("EventTarget.prototype must exist");

    // Each of the three interface methods must be an own data property
    // pointing at a NativeFunction.
    for name in ["addEventListener", "removeEventListener", "dispatchEvent"] {
        // intern is idempotent — returns the existing StringId if the
        // method name was already interned by register_event_target_prototype.
        let sid = vm.inner.strings.intern(name);
        let key = PropertyKey::String(sid);
        let storage = &vm.inner.get_object(proto_id).storage;
        let (slot, _attrs) = storage
            .get(key, &vm.inner.shapes)
            .unwrap_or_else(|| panic!("{name}: missing from EventTarget.prototype"));
        let fn_id = match slot {
            PropertyValue::Data(JsValue::Object(id)) => *id,
            other => panic!("{name}: expected Data(Object), got {other:?}"),
        };
        assert!(
            matches!(
                vm.inner.get_object(fn_id).kind,
                ObjectKind::NativeFunction(_)
            ),
            "{name}: expected NativeFunction, got other kind"
        );
    }
}

#[test]
fn event_target_prototype_chains_to_object_prototype() {
    // Per WHATWG DOM / ES spec, EventTarget.prototype's own [[Prototype]]
    // is %Object.prototype% — `create_object_with_methods` sets this by
    // default, but encode the invariant so a future refactor that changes
    // the helper can't silently break prototype-chain lookups.
    let vm = Vm::new();
    let proto_id = vm.inner.event_target_prototype.unwrap();
    let parent = vm
        .inner
        .get_object(proto_id)
        .prototype
        .expect("EventTarget.prototype must have %Object.prototype% as its prototype");
    assert_eq!(
        Some(parent),
        vm.inner.object_prototype,
        "EventTarget.prototype → Object.prototype chain broken"
    );
}

#[cfg(not(feature = "engine"))]
#[test]
fn event_target_stubs_do_not_publish_a_constructor() {
    let mut vm = Vm::new();
    assert_eq!(
        vm.eval("'EventTarget' in globalThis || 'Node' in globalThis || 'Element' in globalThis || 'DocumentFragment' in globalThis || 'ShadowRoot' in globalThis")
            .unwrap(),
        JsValue::Boolean(false)
    );
}

#[cfg(feature = "engine")]
#[test]
fn event_target_keeps_listener_and_intrinsic_across_rebind() {
    use super::super::test_helpers::bind_vm;
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new();
    // SAFETY: both bindings borrow the same live session and DOM exclusively.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.hits = 0;
        globalThis.held = new EventTarget();
        globalThis.cb = () => hits++;
        held.addEventListener('x', cb);
        globalThis.key = {};
        globalThis.map = new WeakMap();
        (() => {
            const t = new EventTarget();
            map.set(key, t);
            t.addEventListener('x', () => hits += 10);
        })();
        delete globalThis.EventTarget;",
    )
    .unwrap();
    vm.unbind();
    vm.inner.collect_garbage();
    // SAFETY: same session and DOM, still exclusively available.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert_eq!(
        vm.eval(
            "held.dispatchEvent(new Event('x'));
        held.removeEventListener('x', cb);
        held.dispatchEvent(new Event('x'));
        map.get(key).dispatchEvent(new Event('x'));
        hits === 11 && document.constructor === Node &&
        held.constructor === Object.getPrototypeOf(document.constructor) &&
        held.constructor === globalThis.constructor &&
        held.constructor.prototype === Object.getPrototypeOf(held) &&
        new held.constructor() instanceof held.constructor"
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

#[cfg(feature = "engine")]
#[test]
fn first_gc_reclaims_self_listener_and_scrubs_both_abort_indices() {
    let mut vm = super::tests_abort::new_vm();
    let signal = super::signal_id(&mut vm, "globalThis.c = new AbortController(); c.signal");
    let target = super::signal_id(
        &mut vm,
        r"
        (() => {
            const t = new EventTarget();
            t.addEventListener('x', t, {signal:c.signal});
            return t;
        })()
    ",
    );
    let id = vm.inner.vm_event_listeners[&target].ids().next().unwrap();
    assert_eq!(
        vm.inner.host_data.as_ref().unwrap().get_listener(id),
        Some(target)
    );
    assert_eq!(vm.inner.abort_listener_back_refs[&id], signal);
    assert!(vm.inner.abort_signal_states[&signal]
        .bound_listener_removals
        .contains_key(&id));
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[target.0 as usize].is_none());
    assert!(!vm.inner.vm_event_listeners.contains_key(&target));
    assert_eq!(vm.inner.host_data.as_ref().unwrap().get_listener(id), None);
    assert!(!vm.inner.abort_listener_back_refs.contains_key(&id));
    assert!(!vm.inner.abort_signal_states[&signal]
        .bound_listener_removals
        .contains_key(&id));
}

#[cfg(feature = "engine")]
#[test]
fn callback_cycles_die_but_shared_callback_still_fires() {
    let mut vm = super::tests_abort::new_vm();
    vm.eval(
        r"
        globalThis.held = new EventTarget();
        globalThis.hits = 0;
        (() => {
            const f = () => hits++;
            held.addEventListener('x', f);
            new EventTarget().addEventListener('x', f);
        })();
        (() => {
            const a = new EventTarget(), b = new EventTarget();
            a.addEventListener('x', () => b);
            b.addEventListener('x', () => a);
        })();
    ",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(vm.inner.vm_event_listeners.len(), 1);
    assert_eq!(vm.inner.host_data.as_ref().unwrap().listener_store.len(), 1);
    assert_eq!(
        vm.eval("held.dispatchEvent(new Event('x')); hits").unwrap(),
        JsValue::Number(1.0)
    );
}
