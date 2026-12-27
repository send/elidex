//! PR4b C2: `globalThis` / `window` host-object tests.
//!
//! The global object is a `HostObject` whose `entity_bits` point at a
//! dedicated Window ECS entity (distinct from the Document).  `Vm::bind`
//! allocates the entity lazily, retains it across unbind cycles, and
//! resets `entity_bits` back to `0` on `Vm::unbind` so post-unbind
//! `window.*` accesses silently no-op rather than panicking.

#![cfg(feature = "engine")]

use elidex_ecs::{EcsDom, NodeKind};
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::{JsValue, ObjectKind};
use super::super::Vm;

#[test]
fn global_object_is_host_object() {
    // Before any bind, `globalThis` is already a `HostObject` with the
    // sentinel `entity_bits = 0` so `entity_from_this` rejects access.
    let vm = Vm::new();
    match vm.inner.get_object(vm.inner.global_object).kind {
        ObjectKind::HostObject { entity_bits } => {
            assert_eq!(entity_bits, 0, "pre-bind globalThis must use sentinel");
        }
        _ => panic!("globalThis must be a HostObject"),
    }
}

#[test]
fn global_object_inherits_window_prototype_chain() {
    let vm = Vm::new();
    // globalThis → Window.prototype → EventTarget.prototype → Object.prototype.
    let g_proto = vm.inner.get_object(vm.inner.global_object).prototype;
    assert_eq!(
        g_proto, vm.inner.window_prototype,
        "globalThis.prototype must be Window.prototype"
    );
    let win_proto = vm.inner.window_prototype.unwrap();
    assert_eq!(
        vm.inner.get_object(win_proto).prototype,
        vm.inner.event_target_prototype,
        "Window.prototype.prototype must be EventTarget.prototype"
    );
    let et_proto = vm.inner.event_target_prototype.unwrap();
    assert_eq!(
        vm.inner.get_object(et_proto).prototype,
        vm.inner.object_prototype,
        "EventTarget.prototype.prototype must be Object.prototype"
    );
}

#[test]
fn bind_allocates_window_entity_and_threads_entity_bits() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();

    // SAFETY: `session` / `dom` are uniquely owned; we call `unbind`
    // before either is dropped.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // Window entity is allocated during bind.
    let win_entity = vm
        .host_data()
        .expect("HostData installed by bind_vm")
        .window_entity()
        .expect("bind must allocate a Window entity");

    // It is *not* the document entity.
    assert_ne!(win_entity, doc);

    // It carries only `NodeKind::Window` (no tree relation).
    let dom_ref = vm.host_data().unwrap().dom();
    assert_eq!(dom_ref.node_kind(win_entity), Some(NodeKind::Window));

    // globalThis.entity_bits == window_entity.to_bits().
    let ObjectKind::HostObject { entity_bits } = vm.inner.get_object(vm.inner.global_object).kind
    else {
        unreachable!()
    };
    assert_eq!(entity_bits, win_entity.to_bits().get());

    vm.unbind();
}

#[test]
fn unbind_resets_global_entity_bits_to_sentinel() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.unbind();

    let ObjectKind::HostObject { entity_bits } = vm.inner.get_object(vm.inner.global_object).kind
    else {
        unreachable!()
    };
    assert_eq!(entity_bits, 0, "unbind must reset to sentinel");
}

#[test]
fn window_entity_identity_is_stable_across_rebinds() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let first = vm.host_data().unwrap().window_entity().unwrap();
    vm.unbind();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let second = vm.host_data().unwrap().window_entity().unwrap();
    assert_eq!(first, second, "rebind must reuse the Window entity");
    vm.unbind();
}

#[test]
fn globalthis_still_works_as_property_bag() {
    // Changing `globalThis` to a HostObject must not break the
    // existing `globalThis.foo = …` pattern (see `dispatch_objects.rs`
    // / `ops_property.rs` — they key on ObjectId, not ObjectKind).
    let mut vm = Vm::new();
    let v = vm.eval("globalThis.testGlobal = 42; testGlobal;").unwrap();
    match v {
        super::super::value::JsValue::Number(n) => assert_eq!(n, 42.0),
        other => panic!("unexpected: {other:?}"),
    }
}

// -- PR4b C8: window self-ref, viewport, scroll --------------------------

#[test]
fn window_is_self_reference_to_global_this() {
    let mut vm = Vm::new();
    // Identity: `window === globalThis` must hold (WHATWG HTML §7.2.4).
    let v = vm.eval("window === globalThis;").unwrap();
    match v {
        super::super::value::JsValue::Boolean(b) => {
            assert!(b, "window must be globalThis");
        }
        other => panic!("expected bool, got {other:?}"),
    }
}

#[test]
fn window_inner_width_and_height_default() {
    let mut vm = Vm::new();
    let v = vm
        .eval("window.innerWidth + ':' + window.innerHeight;")
        .unwrap();
    let super::super::value::JsValue::String(id) = v else {
        panic!("expected string");
    };
    assert_eq!(vm.get_string(id), "1024:768");
}

#[test]
fn window_scroll_x_and_y_default_to_zero() {
    let mut vm = Vm::new();
    let v = vm
        .eval("window.scrollX === 0 && window.scrollY === 0;")
        .unwrap();
    match v {
        super::super::value::JsValue::Boolean(b) => assert!(b),
        _ => panic!(),
    }
}

#[test]
fn window_scroll_to_updates_state() {
    let mut vm = Vm::new();
    vm.eval("window.scrollTo(50, 100);").unwrap();
    assert_eq!(vm.inner.viewport.scroll_x, 50.0);
    assert_eq!(vm.inner.viewport.scroll_y, 100.0);
}

#[test]
fn window_scroll_is_alias_of_scroll_to() {
    // CSSOM View "Extensions to the Window Interface": `scroll(x, y)` runs the
    // same steps as `scrollTo(x, y)`. Without the alias `window.scroll(...)` is
    // a TypeError.
    let mut vm = Vm::new();
    vm.eval("window.scroll(50, 100);").unwrap();
    assert_eq!(vm.inner.viewport.scroll_x, 50.0);
    assert_eq!(vm.inner.viewport.scroll_y, 100.0);
    assert_eq!(vm.inner.viewport.pending_scroll, Some((50.0, 100.0)));
}

#[test]
fn window_scroll_by_adds_delta() {
    let mut vm = Vm::new();
    vm.eval(
        "window.scrollTo(10, 20);
         window.scrollBy(5, 7);",
    )
    .unwrap();
    assert_eq!(vm.inner.viewport.scroll_x, 15.0);
    assert_eq!(vm.inner.viewport.scroll_y, 27.0);
}

#[test]
fn window_scroll_to_accepts_options_object() {
    // CSSOM-View §4 `scrollTo({ left, top })` one-argument overload — the
    // boa→VM cutover dropped this, coercing the object to NaN→0. Both members
    // present: behaves like the positional `scrollTo(50, 100)`.
    let mut vm = Vm::new();
    vm.eval("window.scrollTo({ left: 50, top: 100 });").unwrap();
    assert_eq!(vm.inner.viewport.scroll_x, 50.0);
    assert_eq!(vm.inner.viewport.scroll_y, 100.0);
    assert_eq!(vm.inner.viewport.pending_scroll, Some((50.0, 100.0)));
}

#[test]
fn window_scroll_to_options_absent_member_holds_current_axis() {
    // CSSOM-View §4 step 1.2/1.3: an absent `left`/`top` dictionary member is
    // the viewport's CURRENT offset on that axis, not 0 — so
    // `scrollTo({ top: 100 })` must keep `scrollX` (the exact regression Codex
    // flagged: "pages stop scrolling after the cutover").
    let mut vm = Vm::new();
    vm.eval(
        "window.scrollTo(10, 20);
         window.scrollTo({ top: 100 });",
    )
    .unwrap();
    assert_eq!(
        vm.inner.viewport.scroll_x, 10.0,
        "absent left holds scrollX"
    );
    assert_eq!(vm.inner.viewport.scroll_y, 100.0);
    assert_eq!(vm.inner.viewport.pending_scroll, Some((10.0, 100.0)));
}

#[test]
fn window_scroll_to_lone_primitive_is_a_type_error() {
    // A single non-object primitive resolves to the one-argument options
    // overload; Web IDL §3.2.17 converts it to a `ScrollToOptions` dictionary,
    // which throws a TypeError (it is not an object). `scrollTo(40)` is NOT a
    // lenient positional `x` — matches browsers; the positional overload needs
    // both `x` and `y`.
    let mut vm = Vm::new();
    assert!(
        vm.eval("window.scrollTo(40);").is_err(),
        "lone numeric scrollTo arg is a TypeError, not positional x"
    );
}

#[test]
fn window_scroll_to_validates_behavior_enum() {
    // CSSOM-View §4 `ScrollToOptions.behavior` is a `ScrollBehavior` enum
    // {auto, instant, smooth}; Web IDL rejects an invalid value with a TypeError
    // even though this engine does not honour the hint (it scrolls instantly).
    let mut vm = Vm::new();
    assert!(
        vm.eval("window.scrollTo({ top: 10, behavior: 'bogus' });")
            .is_err(),
        "invalid behavior enum is a TypeError"
    );
    // Valid enum values + an absent `behavior` are accepted.
    assert!(vm
        .eval("window.scrollTo({ top: 10, behavior: 'smooth' });")
        .is_ok());
    assert!(vm
        .eval("window.scrollTo({ top: 10, behavior: 'instant' });")
        .is_ok());
    assert!(vm.eval("window.scrollTo({ top: 10 });").is_ok());
}

#[test]
fn window_scroll_to_nullish_options_is_an_empty_dictionary() {
    // Web IDL §3.2.17: `null` / `undefined` convert to an EMPTY ScrollToOptions
    // dictionary, so `scrollTo(null)` holds the current offset (both members
    // absent) — NOT a positional `x` of 0 that would scroll to the origin.
    let mut vm = Vm::new();
    vm.eval(
        "window.scrollTo(10, 20);
         window.scrollTo(null);
         window.scrollTo(undefined);",
    )
    .unwrap();
    assert_eq!(vm.inner.viewport.scroll_x, 10.0, "nullish holds scrollX");
    assert_eq!(vm.inner.viewport.scroll_y, 20.0, "nullish holds scrollY");
}

#[test]
fn window_scroll_by_accepts_options_object() {
    // CSSOM-View §4 `scrollBy({ left, top })` — an absent member is a 0 delta
    // on that axis (not the current offset, unlike `scrollTo`).
    let mut vm = Vm::new();
    vm.eval(
        "window.scrollTo(10, 20);
         window.scrollBy({ top: 5 });",
    )
    .unwrap();
    assert_eq!(vm.inner.viewport.scroll_x, 10.0, "absent left is a 0 delta");
    assert_eq!(vm.inner.viewport.scroll_y, 25.0);
}

#[test]
fn page_offset_aliases_scroll_xy() {
    let mut vm = Vm::new();
    vm.eval("window.scrollTo(42, 99);").unwrap();
    let v = vm
        .eval("window.pageXOffset === 42 && window.pageYOffset === 99;")
        .unwrap();
    match v {
        super::super::value::JsValue::Boolean(b) => assert!(b),
        _ => panic!(),
    }
}

#[test]
fn device_pixel_ratio_is_one() {
    let mut vm = Vm::new();
    let v = vm.eval("window.devicePixelRatio;").unwrap();
    match v {
        super::super::value::JsValue::Number(n) => assert_eq!(n, 1.0),
        _ => panic!(),
    }
}

// -- WHATWG separation: window listeners go to window entity -------------

#[test]
fn window_add_event_listener_targets_window_entity_not_document() {
    use super::super::test_helpers::{bind_vm, listeners_on};

    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    vm.eval(
        "globalThis.h = function () {};
         window.addEventListener('resize', globalThis.h);",
    )
    .unwrap();

    let window_entity = vm.host_data().unwrap().window_entity().unwrap();
    // Listener landed on the window entity.
    let win_count = listeners_on(&mut vm, window_entity)
        .matching_all("resize")
        .len();
    assert_eq!(win_count, 1, "window listener must land on window entity");

    // And *not* on the document entity (this was the bug that the
    // separate window entity guards against — PR3 C9 design note).
    let doc_count = listeners_on(&mut vm, doc).matching_all("resize").len();
    assert_eq!(doc_count, 0, "document must not see window's listener");

    vm.unbind();
}

// ---------------------------------------------------------------------------
// The Window's own accessor properties (Web IDL §3.8: the regular members of a
// `[Global]` interface are on the object itself).
// ---------------------------------------------------------------------------

const UNFORGEABLE: &str = "['window', 'document', 'location', 'top']";

/// Run `f` against a VM bound to one document.
fn with_bound_window(f: impl FnOnce(&mut Vm)) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    f(&mut vm);
    vm.unbind();
}

fn check(vm: &mut Vm, source: &str) {
    assert_eq!(
        vm.eval(source).expect("eval succeeds"),
        JsValue::Boolean(true),
        "{source}"
    );
}

#[test]
fn unforgeable_names_are_own_accessors() {
    with_bound_window(|vm| {
        check(
            vm,
            &format!(
                "{UNFORGEABLE}.every(k => {{
                     var d = Object.getOwnPropertyDescriptor(globalThis, k);
                     return d !== undefined && typeof d.get === 'function'
                         && d.enumerable === true && d.configurable === false
                         && (k === 'location' ? typeof d.set === 'function' : d.set === undefined);
                 }})"
            ),
        );
    });
}

#[test]
fn document_is_undefined_before_the_first_bind() {
    check(
        &mut Vm::new(),
        "'document' in globalThis && document === undefined",
    );
}

#[test]
fn document_cannot_be_deleted_or_redefined() {
    with_bound_window(|vm| {
        check(
            vm,
            "var before = Object.getOwnPropertyDescriptor(globalThis, 'document').get;
             var errors = [];
             try { delete globalThis.document; } catch (e) { errors.push(e instanceof TypeError); }
             try { Object.defineProperty(globalThis, 'document', { value: 1 }); }
             catch (e) { errors.push(e instanceof TypeError); }
             errors.join() === 'true,true'
                 && Object.getOwnPropertyDescriptor(globalThis, 'document').get === before",
        );
    });
}

#[test]
fn rebinding_keeps_the_descriptors_and_answers_the_bound_document() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let first = dom.create_document_root();
    let second = dom.create_document_root();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, first);
    }
    vm.eval(&format!(
        "document.mark = 1;
         globalThis.first = document;
         globalThis.getters = {UNFORGEABLE}.map(
             k => Object.getOwnPropertyDescriptor(globalThis, k).get);"
    ))
    .unwrap();
    let unchanged = format!(
        "{UNFORGEABLE}.every((k, i) => {{
             var d = Object.getOwnPropertyDescriptor(globalThis, k);
             return d.get === getters[i] && d.enumerable && !d.configurable;
         }})"
    );
    vm.unbind();
    // After an unbind the getter still answers (VM-defined).
    check(&mut vm, "document === first");

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, first);
    }
    vm.inner.collect_garbage();
    check(&mut vm, "document.mark === 1 && document === first");
    check(&mut vm, &unchanged);
    vm.unbind();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, second);
    }
    let wrapper = JsValue::Object(vm.inner.create_element_wrapper(second));
    assert_eq!(vm.eval("document").unwrap(), wrapper);
    check(
        &mut vm,
        "document !== first && globalThis.document === document",
    );
    check(&mut vm, &unchanged);
    vm.unbind();
}

#[test]
fn document_and_location_keep_their_objects_across_a_collection() {
    with_bound_window(|vm| {
        vm.eval("document.mark = 7; location.mark = 8;").unwrap();
        vm.inner.collect_garbage();
        check(
            vm,
            "globalThis.document === document && document.mark === 7
                 && globalThis.location === location && location.mark === 8",
        );
    });
}

#[test]
fn window_name_is_an_own_accessor() {
    with_bound_window(|vm| {
        check(
            vm,
            "var d = Object.getOwnPropertyDescriptor(globalThis, 'name');
             d !== undefined && typeof d.get === 'function' && typeof d.set === 'function'
                 && d.enumerable === true && d.configurable === true",
        );
        check(vm, "window.name = 'a3'; name === 'a3'");
        check(vm, "!('name' in Object.getPrototypeOf(window))");
    });
}

#[test]
fn assigning_location_forwards_to_href() {
    with_bound_window(|vm| {
        vm.inner
            .navigation
            .set_current_url(Some(url::Url::parse("https://example.com/page").unwrap()));
        for (assignment, expected) in [
            ("location = '#w4'", "https://example.com/page#w4"),
            ("location = '/a'", "https://example.com/a"),
            ("window.location = '/b'", "https://example.com/b"),
            // Web IDL §3.7.6, attribute setter, step 4.5.1.
            (
                "Object.getOwnPropertyDescriptor(window, 'location').set.call(undefined, '/c')",
                "https://example.com/c",
            ),
        ] {
            check(
                vm,
                &format!("(() => {{ const before = location; {assignment}; return location === before; }})()"),
            );
            let nav = vm
                .inner
                .navigation
                .pending_navigation
                .take()
                .expect("a navigation was enqueued");
            assert_eq!(nav.url, expected, "{assignment}");
        }
    });
}

/// Web IDL §3.7.6, attribute setter, steps 4.5.3-4.5.4.
#[test]
fn location_setter_checks_its_receiver() {
    with_bound_window(|vm| {
        // An absolute URL, so that nothing but the receiver check can throw.
        check(
            vm,
            "var set = Object.getOwnPropertyDescriptor(globalThis, 'location').set;
             var other = { location: {} };
             try { set.call(other, 'https://other.example/'); false }
             catch (e) { e instanceof TypeError && other.location.href === undefined }",
        );
        assert!(vm.inner.navigation.pending_navigation.is_none());
    });
}

/// Web IDL §3.7.6, attribute getter: a nullish receiver is the global object,
/// any other non-Window a TypeError.
#[test]
fn document_and_location_getters_check_their_receiver() {
    with_bound_window(|vm| {
        for name in ["document", "location"] {
            check(
                vm,
                &format!(
                    "(() => {{
                         const get = Object.getOwnPropertyDescriptor(window, '{name}').get;
                         if (get.call(undefined) !== {name} || get.call(window) !== {name}) return false;
                         try {{ get.call({{}}); return false; }}
                         catch (e) {{ return e instanceof TypeError; }}
                     }})()"
                ),
            );
        }
    });
}

/// The same reads, warmed on one document, answer the next one's; a receiver
/// that is not the global object still fails at a warmed place.
#[test]
fn warmed_reads_answer_the_bound_document_and_check_the_receiver() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let first = dom.create_document_root();
    let second = dom.create_document_root();
    let reads = "[0, 1, 2].map(() => read(globalThis))[2].every(d => d === expected())
                 && readType() === 'object'";
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, first);
    }
    vm.eval(
        "globalThis.read = w => [document, window.document, globalThis.document, w.document];
         globalThis.readType = () => typeof document;
         globalThis.expected =
             Object.getOwnPropertyDescriptor(globalThis, 'document').get.bind(undefined);
         globalThis.firstDocument = document;",
    )
    .unwrap();
    check(&mut vm, reads);
    vm.unbind();
    vm.inner.collect_garbage();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, second);
    }
    vm.inner.collect_garbage();
    check(&mut vm, reads);
    let wrapper = JsValue::Object(vm.inner.create_element_wrapper(second));
    assert_eq!(vm.eval("read(window)[0]").unwrap(), wrapper);
    check(&mut vm, "read(window)[3] !== firstDocument");
    check(
        &mut vm,
        "['document', 'location'].every(name => {
             const at = o => o[name];
             at(window); at(window);
             try { at(Object.create(window)); return false; }
             catch (e) { return e instanceof TypeError; }
         })",
    );
    check(
        &mut vm,
        "try { read(Object.create(window)); false } catch (e) { e instanceof TypeError }",
    );
    vm.unbind();
}

#[test]
fn assigning_window_document_or_top_throws() {
    with_bound_window(|vm| {
        for name in ["window", "document", "top"] {
            check(
                vm,
                &format!(
                    "'use strict'; try {{ {name} = 1; false }} catch (e) {{ e instanceof TypeError }}"
                ),
            );
        }
    });
}

/// The twin without the directive: the refused write is silent.
#[cfg(feature = "compat-webapi")]
#[test]
fn assigning_window_document_or_top_is_silent_without_the_directive() {
    with_bound_window(|vm| {
        check(
            vm,
            "var before = [window, document, top]; \
             window = 1; document = 1; top = 1; \
             window === before[0] && document === before[1] && top === before[2]",
        );
    });
}

#[test]
fn event_handler_attributes_are_own_and_fire() {
    with_bound_window(|vm| {
        check(
            vm,
            "var d = Object.getOwnPropertyDescriptor(globalThis, 'onload');
             d !== undefined && typeof d.set === 'function'
                 && d.enumerable === true && d.configurable === true",
        );
        check(
            vm,
            "var seen = false;
             for (var k in globalThis) { if (k === 'onload') seen = true; }
             seen && Object.keys(globalThis).includes('onload')",
        );
        check(
            vm,
            "globalThis.fired = 0;
             window.onload = () => { fired += 1; };
             window.dispatchEvent(new Event('load'));
             onload = () => { fired += 10; };
             window.dispatchEvent(new Event('load'));
             fired === 11",
        );
    });
}
