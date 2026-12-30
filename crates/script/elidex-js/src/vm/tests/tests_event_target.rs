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

/// Every kind of non-node target holds its callbacks, and a callback that
/// captures its target does not keep the two alive.
#[cfg(feature = "engine")]
#[test]
fn every_non_node_target_holds_its_callbacks_and_no_longer_than_itself() {
    use super::super::{
        host::platform_object::generic_interface, shape, value::Object, value::PropertyStorage,
    };
    macro_rules! kinds {
        ($($kind:ident),+ $(,)?) => { vec![$((stringify!($kind), ObjectKind::$kind)),+] };
    }
    #[cfg_attr(not(feature = "compat-webapi"), allow(unused_mut))]
    let mut kinds = kinds![
        EventTarget,
        AbortSignal,
        IdbRequest,
        IdbTransaction,
        IdbDatabase,
        WebSocket,
        EventSource,
        FileReader,
        ServiceWorkerContainer,
        ServiceWorker,
        ServiceWorkerRegistration,
        MediaQueryList,
        VisualViewport,
    ];
    #[cfg(feature = "compat-webapi")]
    kinds.push(("Xhr", ObjectKind::Ordinary));
    let listed = include_str!("../object_kind/predicates.rs")
        .split("fn is_non_node_event_target")
        .nth(1)
        .and_then(|rest| rest.split("\n    }").next())
        .unwrap();
    let mut listed: Vec<_> = listed
        .split("Self::")
        .skip(1)
        .map(|name| name.split(|c: char| !c.is_alphanumeric()).next().unwrap())
        .filter(|name| cfg!(feature = "compat-webapi") || *name != "Xhr")
        .collect();
    let mut covered: Vec<_> = kinds.iter().map(|(name, _)| *name).collect();
    listed.sort_unstable();
    covered.sort_unstable();
    assert_eq!(covered, listed);

    for (name, kind) in kinds {
        let mut vm = super::tests_abort::new_vm();
        #[cfg(feature = "compat-webapi")]
        let kind = if name == "Xhr" {
            ObjectKind::Xhr {
                upload: vm.inner.global_object,
                response: None,
            }
        } else {
            kind
        };
        assert!(kind.is_non_node_event_target(), "{name}");
        let target = vm.inner.alloc_object(Object {
            kind,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            extensible: true,
        });
        check_lifetime(&mut vm, name, target);
    }
    // Generic brands inherit through the interface table. Use fresh objects
    // so neither the global performance property nor an XHR roots the target.
    for (name, interface) in [
        ("Performance", generic_interface!(Performance)),
        (
            "XMLHttpRequestUpload",
            generic_interface!(XMLHttpRequestUpload),
        ),
    ] {
        let mut vm = super::tests_abort::new_vm();
        let target = vm.inner.alloc_platform_object(interface, None);
        check_lifetime(&mut vm, name, target);
    }
}

#[cfg(feature = "engine")]
fn check_lifetime(vm: &mut Vm, name: &str, target: super::super::value::ObjectId) {
    vm.set_global("t", JsValue::Object(target));
    vm.eval(
        "globalThis.hits = 0;
             ((held) => EventTarget.prototype.addEventListener.call(
                 held, 'x', (e) => { if (e.target === held) hits++; }))(t);",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval("EventTarget.prototype.dispatchEvent.call(t, new Event('x')); hits")
            .unwrap(),
        JsValue::Number(1.0),
        "{name}: the callback lives with its target"
    );

    vm.eval("t = null;").unwrap();
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[target.0 as usize].is_none(), "{name}");
    assert!(vm.inner.vm_event_listeners.is_empty(), "{name}");
    let host = vm.inner.host_data.as_ref().unwrap();
    assert!(host.listener_store.is_empty(), "{name}");
}

#[cfg(feature = "engine")]
#[test]
fn performance_accepts_event_target_operations() {
    check_performance(&mut super::tests_abort::new_vm());
    super::tests_worker::with_worker_vm(
        "test",
        "https://example.com/w.js",
        true,
        check_performance,
    );
    super::tests_worker::with_service_worker_vm(check_performance);
}

#[cfg(feature = "engine")]
fn check_performance(vm: &mut Vm) {
    assert_eq!(
        vm.eval(
            r"
            const p = EventTarget.prototype;
            let hits = 0;
            function listener(e) { if (e.target === performance) hits++; }
            p.addEventListener.call(performance, 'x', listener);
            p.dispatchEvent.call(performance, new Event('x'));
            p.removeEventListener.call(performance, 'x', listener);
            p.dispatchEvent.call(performance, new Event('x'));
            hits
        "
        )
        .unwrap(),
        JsValue::Number(1.0)
    );
}

#[cfg(feature = "engine")]
#[test]
fn performance_keeps_its_listener_alive() {
    let mut vm = super::tests_abort::new_vm();
    vm.eval("globalThis.hits = 0; EventTarget.prototype.addEventListener.call(performance, 'x', () => hits++);").unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval("EventTarget.prototype.dispatchEvent.call(performance, new Event('x')); hits")
            .unwrap(),
        JsValue::Number(1.0)
    );
}
