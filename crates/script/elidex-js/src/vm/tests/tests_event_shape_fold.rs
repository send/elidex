//! UI event factories share prototype getters. Compare their own names
//! separately from the public values: UA view defaults to Window, while
//! the constructor defaults to null (UI Events §3.2.1.2).
#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom};
use elidex_plugin::{
    CompositionEventInit, EventPayload, FocusEventInit, InputEventInit, KeyboardEventInit,
    MouseEventInit, WheelEventInit,
};
use elidex_script_session::SessionCore;

use super::super::test_helpers::{bind_vm, make_event};
use super::super::value::{JsValue, ObjectId, PropertyKey, PropertyStorage};
use super::super::Vm;

// ---------------------------------------------------------------------------
// Shared helpers (mirror tests_create_event_object.rs style).
// ---------------------------------------------------------------------------

fn read_attribute(vm: &mut Vm, obj: ObjectId, name: &str) -> JsValue {
    let key = vm
        .inner
        .strings
        .lookup(name)
        .expect("registered event property");
    vm.inner
        .get_property_val(JsValue::Object(obj), key)
        .unwrap()
}

fn read_num(vm: &mut Vm, obj: ObjectId, name: &str) -> f64 {
    match read_attribute(vm, obj, name) {
        JsValue::Number(n) => n,
        other => panic!("{name}: expected Number, got {other:?}"),
    }
}

fn read_bool(vm: &mut Vm, obj: ObjectId, name: &str) -> bool {
    match read_attribute(vm, obj, name) {
        JsValue::Boolean(b) => b,
        other => panic!("{name}: expected Boolean, got {other:?}"),
    }
}

fn read_str(vm: &mut Vm, obj: ObjectId, name: &str) -> String {
    match read_attribute(vm, obj, name) {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        other => panic!("{name}: expected String, got {other:?}"),
    }
}

/// Sorted UTF-8 own property names for `obj` — equivalent to
/// `Object.getOwnPropertyNames(obj).sort()` in JS.  Reads directly
/// from the object's `Shaped` storage so the value semantics of any
/// individual slot (e.g. `view = window` vs `view = null`) don't
/// affect the comparison.  `Symbol`-keyed properties are skipped
/// (event objects don't install any today; if that changes, extend
/// the filter).
///
/// Sort uses Rust's `[T]::sort` over UTF-8 `String` (byte-lexicographic
/// for ASCII).  This matches JS `Array.prototype.sort`'s UTF-16
/// code-unit ordering ONLY for ASCII strings.  Every event property
/// name installed today (clientX, view, deltaZ, ...) is pure ASCII,
/// so the orderings coincide; if a future event interface ever
/// introduces a non-ASCII own property name, this helper would need
/// a UTF-16 comparator to stay observably equivalent to the JS
/// surface.
fn own_property_names(vm: &Vm, obj: ObjectId) -> Vec<String> {
    let shape_id = match &vm.inner.get_object(obj).storage {
        PropertyStorage::Shaped { shape, .. } => *shape,
        PropertyStorage::Dictionary(_) => {
            panic!("event objects must remain in Shaped storage")
        }
    };
    let mut names: Vec<String> = vm.inner.shapes[shape_id as usize]
        .ordered_entries
        .iter()
        .filter_map(|(key, _attrs)| match key {
            PropertyKey::String(sid) => Some(vm.inner.strings.get_utf8(*sid)),
            PropertyKey::Symbol(_) => None,
        })
        .collect();
    names.sort();
    names
}

/// Build a UA-fired event of `payload`'s family on `el`, then return
/// its sorted own property names.  Wraps the bind/dispatch boilerplate
/// shared by every symmetry test.
fn ua_event_property_names(
    vm: &mut Vm,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    doc: elidex_ecs::Entity,
    el: elidex_ecs::Entity,
    event_type: &str,
    payload: EventPayload,
) -> Vec<String> {
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(vm, session, dom, doc);
    }
    let target = vm.inner.create_element_wrapper(el);
    let ev = make_event(event_type, true, payload, el);
    let obj = vm.inner.create_event_object(&ev, target, target, false);
    own_property_names(vm, obj)
}

/// Construct `script_source` (a `new XEvent(...)` expression) and
/// return the resulting object's sorted own property names.  Sibling
/// of [`ua_event_property_names`] — the two return-values are then
/// asserted equal in each per-family symmetry test.
fn ctor_event_property_names(vm: &mut Vm, script_source: &str) -> Vec<String> {
    let result = vm.eval(script_source).unwrap();
    let JsValue::Object(obj) = result else {
        panic!("{script_source}: expected Object result, got {result:?}");
    };
    own_property_names(vm, obj)
}

// ---------------------------------------------------------------------------
// Per-family slot-order locks (one test per affected family).
// ---------------------------------------------------------------------------

#[test]
fn mouse_payload_values() {
    // Sentinel values: every input field gets a distinct value, so a
    // mis-permuted writer surfaces as a value mismatch on the first
    // assertion that hits a swapped slot.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("button", Attributes::default());

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let payload = EventPayload::Mouse(MouseEventInit {
        client_x: 11.0,
        client_y: 12.0,
        button: 13,
        buttons: 14,
        alt_key: true,
        ctrl_key: false,
        meta_key: true,
        shift_key: false,
        movement_x: -15,
        movement_y: 16,
        screen_x: 17.0,
        screen_y: 18.0,
    });
    let target = vm.inner.create_element_wrapper(el);
    let global = vm.inner.global_object;
    let ev = make_event("click", true, payload, el);
    let obj = vm.inner.create_event_object(&ev, target, target, false);

    assert_eq!(
        read_attribute(&mut vm, obj, "view"),
        JsValue::Object(global)
    );
    assert_eq!(read_num(&mut vm, obj, "detail"), 0.0);
    assert_eq!(read_num(&mut vm, obj, "screenX"), 17.0);
    assert_eq!(read_num(&mut vm, obj, "screenY"), 18.0);
    assert_eq!(read_num(&mut vm, obj, "clientX"), 11.0);
    assert_eq!(read_num(&mut vm, obj, "clientY"), 12.0);
    assert!(!read_bool(&mut vm, obj, "ctrlKey"));
    assert!(!read_bool(&mut vm, obj, "shiftKey"));
    assert!(read_bool(&mut vm, obj, "altKey"));
    assert!(read_bool(&mut vm, obj, "metaKey"));
    assert_eq!(read_num(&mut vm, obj, "button"), 13.0);
    assert_eq!(read_num(&mut vm, obj, "buttons"), 14.0);
    assert_eq!(read_attribute(&mut vm, obj, "relatedTarget"), JsValue::Null);
    assert_eq!(read_num(&mut vm, obj, "movementX"), -15.0);
    assert_eq!(read_num(&mut vm, obj, "movementY"), 16.0);

    vm.unbind();
}

#[test]
fn keyboard_payload_values() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let payload = EventPayload::Keyboard(KeyboardEventInit {
        key: "K".to_string(),
        code: "KeyK".to_string(),
        alt_key: false,
        ctrl_key: true,
        meta_key: false,
        shift_key: true,
        repeat: true,
        location: 2,
        is_composing: true,
    });
    let target = vm.inner.create_element_wrapper(el);
    let global = vm.inner.global_object;
    let ev = make_event("keydown", true, payload, el);
    let obj = vm.inner.create_event_object(&ev, target, target, false);

    assert_eq!(
        read_attribute(&mut vm, obj, "view"),
        JsValue::Object(global)
    );
    assert_eq!(read_num(&mut vm, obj, "detail"), 0.0);
    assert_eq!(read_str(&mut vm, obj, "key"), "K");
    assert_eq!(read_str(&mut vm, obj, "code"), "KeyK");
    assert_eq!(read_num(&mut vm, obj, "location"), 2.0);
    assert!(read_bool(&mut vm, obj, "ctrlKey"));
    assert!(read_bool(&mut vm, obj, "shiftKey"));
    assert!(!read_bool(&mut vm, obj, "altKey"));
    assert!(!read_bool(&mut vm, obj, "metaKey"));
    assert!(read_bool(&mut vm, obj, "repeat"));
    assert!(read_bool(&mut vm, obj, "isComposing"));

    vm.unbind();
}

#[test]
fn wheel_payload_values() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let payload = EventPayload::Wheel(WheelEventInit {
        delta_x: 21.0,
        delta_y: 22.0,
        delta_mode: 1,
        delta_z: -23.0,
    });
    let target = vm.inner.create_element_wrapper(el);
    let global = vm.inner.global_object;
    let ev = make_event("wheel", true, payload, el);
    let obj = vm.inner.create_event_object(&ev, target, target, false);

    assert_eq!(
        read_attribute(&mut vm, obj, "view"),
        JsValue::Object(global)
    );
    assert_eq!(read_num(&mut vm, obj, "detail"), 0.0);
    // Mouse inheritance defaults — UA payload doesn't carry any of these.
    assert_eq!(read_num(&mut vm, obj, "screenX"), 0.0);
    assert_eq!(read_num(&mut vm, obj, "screenY"), 0.0);
    assert_eq!(read_num(&mut vm, obj, "clientX"), 0.0);
    assert_eq!(read_num(&mut vm, obj, "clientY"), 0.0);
    assert!(!read_bool(&mut vm, obj, "ctrlKey"));
    assert!(!read_bool(&mut vm, obj, "shiftKey"));
    assert!(!read_bool(&mut vm, obj, "altKey"));
    assert!(!read_bool(&mut vm, obj, "metaKey"));
    assert_eq!(read_num(&mut vm, obj, "button"), 0.0);
    assert_eq!(read_num(&mut vm, obj, "buttons"), 0.0);
    assert_eq!(read_attribute(&mut vm, obj, "relatedTarget"), JsValue::Null);
    assert_eq!(read_num(&mut vm, obj, "movementX"), 0.0);
    assert_eq!(read_num(&mut vm, obj, "movementY"), 0.0);
    // Wheel slots.
    assert_eq!(read_num(&mut vm, obj, "deltaX"), 21.0);
    assert_eq!(read_num(&mut vm, obj, "deltaY"), 22.0);
    assert_eq!(read_num(&mut vm, obj, "deltaZ"), -23.0);
    assert_eq!(read_num(&mut vm, obj, "deltaMode"), 1.0);

    vm.unbind();
}

#[test]
fn focus_payload_values() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());
    let related = dom.create_element_ownerless_fixture("button", Attributes::default());
    let related_bits = related.to_bits().get();

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let payload = EventPayload::Focus(FocusEventInit {
        related_target: Some(related_bits),
    });
    let target = vm.inner.create_element_wrapper(el);
    let global = vm.inner.global_object;
    let ev = make_event("focus", false, payload, el);
    let obj = vm.inner.create_event_object(&ev, target, target, false);

    assert_eq!(
        read_attribute(&mut vm, obj, "view"),
        JsValue::Object(global)
    );
    assert_eq!(read_num(&mut vm, obj, "detail"), 0.0);
    // relatedTarget resolves to a HostObject wrapper.
    match read_attribute(&mut vm, obj, "relatedTarget") {
        JsValue::Object(_) => {} // wrapper resolution checked elsewhere
        other => panic!("relatedTarget: expected Object wrapper, got {other:?}"),
    }

    vm.unbind();
}

#[test]
fn input_payload_values() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let payload = EventPayload::Input(InputEventInit {
        input_type: "insertText".to_string(),
        data: Some("z".to_string()),
        is_composing: true,
    });
    let target = vm.inner.create_element_wrapper(el);
    let global = vm.inner.global_object;
    let ev = make_event("input", true, payload, el);
    let obj = vm.inner.create_event_object(&ev, target, target, false);

    assert_eq!(
        read_attribute(&mut vm, obj, "view"),
        JsValue::Object(global)
    );
    assert_eq!(read_num(&mut vm, obj, "detail"), 0.0);
    assert_eq!(read_str(&mut vm, obj, "data"), "z");
    assert!(read_bool(&mut vm, obj, "isComposing"));
    assert_eq!(read_str(&mut vm, obj, "inputType"), "insertText");
    assert_eq!(read_attribute(&mut vm, obj, "dataTransfer"), JsValue::Null);

    vm.unbind();
}

#[test]
fn composition_payload_values() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let payload = EventPayload::Composition(CompositionEventInit {
        data: "あ".to_string(),
    });
    let target = vm.inner.create_element_wrapper(el);
    let global = vm.inner.global_object;
    let ev = make_event("compositionstart", true, payload, el);
    let obj = vm.inner.create_event_object(&ev, target, target, false);

    assert_eq!(
        read_attribute(&mut vm, obj, "view"),
        JsValue::Object(global)
    );
    assert_eq!(read_num(&mut vm, obj, "detail"), 0.0);
    assert_eq!(read_str(&mut vm, obj, "data"), "あ");

    vm.unbind();
}

// ---------------------------------------------------------------------------
// UA-vs-ctor `getOwnPropertyNames` symmetry locks (one per family).
//
// Compares the SET of own property names — not the values.  Per the
// UI Events §3.2.1.2, UA / ctor paths deliberately diverge
// on `view` (UA defaults to `window`, ctor defaults to `null`); any
// value-equality assertion would falsely flag that asymmetry.
//
// Symmetry holds because UA-side `dispatch_payload` and the per-
// family ctor share the SAME `*_event_constructed` ShapeId since the
// shape-fold.  Asserting on names (not ShapeIds) keeps the test
// observable from a userland perspective and survives a hypothetical
// future implementation that allocates equivalent shapes from
// different transition chains.
// ---------------------------------------------------------------------------

#[test]
fn mouse_ua_and_ctor_share_own_property_names() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("button", Attributes::default());

    let ua_names = ua_event_property_names(
        &mut vm,
        &mut session,
        &mut dom,
        doc,
        el,
        "click",
        EventPayload::Mouse(MouseEventInit::default()),
    );
    let ctor_names = ctor_event_property_names(&mut vm, "new MouseEvent('click')");
    assert_eq!(ua_names, ctor_names, "UA Mouse vs ctor MouseEvent");

    vm.unbind();
}

#[test]
fn keyboard_ua_and_ctor_share_own_property_names() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());

    let ua_names = ua_event_property_names(
        &mut vm,
        &mut session,
        &mut dom,
        doc,
        el,
        "keydown",
        EventPayload::Keyboard(KeyboardEventInit::default()),
    );
    let ctor_names = ctor_event_property_names(&mut vm, "new KeyboardEvent('keydown')");
    assert_eq!(ua_names, ctor_names, "UA Keyboard vs ctor KeyboardEvent");

    vm.unbind();
}

#[test]
fn wheel_ua_and_ctor_share_own_property_names() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());

    let ua_names = ua_event_property_names(
        &mut vm,
        &mut session,
        &mut dom,
        doc,
        el,
        "wheel",
        EventPayload::Wheel(WheelEventInit::default()),
    );
    let ctor_names = ctor_event_property_names(&mut vm, "new WheelEvent('wheel')");
    assert_eq!(ua_names, ctor_names, "UA Wheel vs ctor WheelEvent");

    vm.unbind();
}

#[test]
fn focus_ua_and_ctor_share_own_property_names() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());

    let ua_names = ua_event_property_names(
        &mut vm,
        &mut session,
        &mut dom,
        doc,
        el,
        "focus",
        EventPayload::Focus(FocusEventInit::default()),
    );
    let ctor_names = ctor_event_property_names(&mut vm, "new FocusEvent('focus')");
    assert_eq!(ua_names, ctor_names, "UA Focus vs ctor FocusEvent");

    vm.unbind();
}

#[test]
fn input_ua_and_ctor_share_own_property_names() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());

    let ua_names = ua_event_property_names(
        &mut vm,
        &mut session,
        &mut dom,
        doc,
        el,
        "input",
        EventPayload::Input(InputEventInit::default()),
    );
    let ctor_names = ctor_event_property_names(&mut vm, "new InputEvent('input')");
    assert_eq!(ua_names, ctor_names, "UA Input vs ctor InputEvent");

    vm.unbind();
}

#[test]
fn composition_ua_and_ctor_share_own_property_names() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());

    let ua_names = ua_event_property_names(
        &mut vm,
        &mut session,
        &mut dom,
        doc,
        el,
        "compositionstart",
        EventPayload::Composition(CompositionEventInit::default()),
    );
    let ctor_names = ctor_event_property_names(&mut vm, "new CompositionEvent('compositionstart')");
    assert_eq!(
        ua_names, ctor_names,
        "UA Composition vs ctor CompositionEvent"
    );

    vm.unbind();
}

// Web IDL §3.7.3 and §3.7.6, supported members in declaration order.
#[test]
fn declaring_prototypes_own_the_readonly_attributes() {
    for (interface, attributes, suffix) in [
        ("UIEvent","view,detail",""),
        ("CustomEvent","detail",""),
        ("FocusEvent","relatedTarget",""),
        ("MouseEvent","screenX,screenY,clientX,clientY,ctrlKey,shiftKey,altKey,metaKey,button,buttons,relatedTarget,movementX,movementY",""),
        ("PointerEvent","pointerId,width,height,pressure,tangentialPressure,tiltX,tiltY,twist,altitudeAngle,azimuthAngle,pointerType,isPrimary",",getCoalescedEvents,getPredictedEvents"),
        ("WheelEvent","deltaX,deltaY,deltaZ,deltaMode",",DOM_DELTA_PIXEL,DOM_DELTA_LINE,DOM_DELTA_PAGE"),
        ("DragEvent","dataTransfer",""),
        ("KeyboardEvent","key,code,location,ctrlKey,shiftKey,altKey,metaKey,repeat,isComposing",""),
        ("TouchEvent","touches,targetTouches,changedTouches,altKey,metaKey,ctrlKey,shiftKey",""),
        ("InputEvent","data,isComposing,inputType,dataTransfer",",getTargetRanges"),
        ("CompositionEvent","data",""),
        ("ClipboardEvent","clipboardData",""),
    ] {
        assert!(super::eval_bool(&format!(r"
            const p = {interface}.prototype, e = new {interface}('x');
            const keys = [];
            for (const k in e) keys.push(k);
            Object.getOwnPropertyNames(p).join() === '{attributes}{suffix},constructor' &&
            Object.getOwnPropertyNames(e).join() === 'isTrusted' &&
            keys.slice(1, 1 + '{attributes}'.split(',').length).join() === '{attributes}' &&
            '{attributes}'.split(',').every(k => {{
                const d = Object.getOwnPropertyDescriptor(p, k);
                if (!d.enumerable || !d.configurable || d.set !== undefined ||
                    d.get.call(e) !== e[k]) return false;
                try {{ d.get.call(new Event('x')); }}
                catch (err) {{ return err.name === 'TypeError'; }}
                return false;
            }})
        ")), "{interface}");
    }
}

#[test]
fn inherited_mouse_getter_observes_internal_state() {
    assert!(super::eval_bool(
        r"
        'use strict';
        const e = new PointerEvent('x', {clientX: 17, detail: 21});
        const get = Object.getOwnPropertyDescriptor(MouseEvent.prototype, 'clientX').get;
        let rejected = false;
        try { e.clientX = 9; } catch (err) { rejected = err.name === 'TypeError'; }
        Object.defineProperty(e, 'clientX', {get() {throw 1;}, configurable:true});
        const saved = get.call(e);
        delete e.clientX;
        Object.freeze(e);
        delete MouseEvent.prototype.clientX;
        rejected && saved === 17 && get.call(e) === 17 && e.detail === 21 && e.clientX === undefined
    "
    ));
}

#[test]
fn event_state_keeps_object_members_alive() {
    let mut vm = Vm::new();
    vm.eval(
        r"
        globalThis.custom = new CustomEvent('x', {detail: {value: 31}});
        globalThis.drag = new DragEvent('x', {dataTransfer: new DataTransfer()});
        globalThis.focusEvent = new FocusEvent('x', {relatedTarget: new AbortController().signal});
        drag.dataTransfer.marker = 32;
        focusEvent.relatedTarget.marker = 33;
    ",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval(
            r"
        custom.detail.value === 31 && drag.dataTransfer.marker === 32 &&
        focusEvent.relatedTarget.marker === 33
    "
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
    let JsValue::Object(detail) = vm.eval("custom.detail").unwrap() else {
        panic!("expected the detail object")
    };
    vm.eval("globalThis.custom = null;").unwrap();
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[detail.0 as usize].is_none());
}

#[test]
fn input_family_getters_reject_sibling_interfaces() {
    assert!(super::eval_bool(
        r"
        const t = new TouchEvent('touchstart', {shiftKey:true});
        const k = new KeyboardEvent('keydown', {shiftKey:true, isComposing:true});
        const i = new InputEvent('input', {data:'a', isComposing:true});
        const c = new CompositionEvent('compositionupdate', {data:'b'});
        const d = new DragEvent('drag');
        [
            [TouchEvent, 'shiftKey', t, k], [KeyboardEvent, 'shiftKey', k, t],
            [KeyboardEvent, 'isComposing', k, i], [InputEvent, 'isComposing', i, k],
            [CompositionEvent, 'data', c, i], [InputEvent, 'data', i, c],
            [InputEvent, 'dataTransfer', i, d], [DragEvent, 'dataTransfer', d, i]
        ].every(([ctor, key, valid, sibling]) => {
            const get = Object.getOwnPropertyDescriptor(ctor.prototype,key).get;
            if (get.call(valid) !== valid[key]) return false;
            try { get.call(sibling); } catch (err) { return err.name === 'TypeError'; }
            return false;
        })
    "
    ));
}

#[test]
fn input_family_keeps_lists_and_transfers_alive_across_gc() {
    let mut vm = Vm::new();
    vm.eval(
        r"
        globalThis.t = new TouchEvent('x');
        globalThis.i = new InputEvent('x', {dataTransfer:new DataTransfer()});
        globalThis.c = new ClipboardEvent('x', {clipboardData:new DataTransfer()});
        t.touches.tag = 1;
        t.targetTouches.tag = 2;
        t.changedTouches.tag = 3;
        i.dataTransfer.tag = 4;
        c.clipboardData.tag = 5;
    ",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval(
            r"
        t.touches.tag === 1 && t.targetTouches.tag === 2 && t.changedTouches.tag === 3 &&
        i.dataTransfer.tag === 4 && c.clipboardData.tag === 5
    "
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}

#[test]
fn input_family_ua_clipboard_has_only_nullable_clipboard_data() {
    let mut vm = Vm::new();
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("input", Attributes::default());
    let target = vm.inner.global_object;
    let ev = make_event(
        "paste",
        true,
        EventPayload::Clipboard(elidex_plugin::ClipboardEventInit {
            data_type: "text/plain".into(),
            data: "value".into(),
        }),
        el,
    );
    let obj = vm.inner.create_event_object(&ev, target, target, false);
    assert_eq!(own_property_names(&vm, obj), ["isTrusted"]);
    assert_eq!(read_attribute(&mut vm, obj, "clipboardData"), JsValue::Null);
    assert_eq!(read_attribute(&mut vm, obj, "data"), JsValue::Undefined);
}
