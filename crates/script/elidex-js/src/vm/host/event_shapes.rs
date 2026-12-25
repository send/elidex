//! Transitional layouts for unmigrated event payloads. Each starts
//! with the realm's own non-configurable isTrusted accessor.
#![cfg(feature = "engine")]

use super::super::shape::{PropertyAttrs, ShapeId, ROOT_SHAPE};
use super::super::value::{JsValue, PropertyKey, PropertyValue, StringId};
use super::super::VmInner;
use elidex_plugin::EventPayload;

use super::super::event_state::EventInterface;

#[derive(Clone, Copy)]
pub(crate) struct EventLayout {
    pub(crate) shape: ShapeId,
    pub(crate) interface: EventInterface,
}

impl EventLayout {
    pub(crate) fn with_interface(self, interface: EventInterface) -> Self {
        Self { interface, ..self }
    }
}

pub(crate) struct PrecomputedEventShapes {
    pub(crate) core: EventLayout,
    pub(crate) transition: EventLayout,
    pub(crate) animation: EventLayout,
    pub(crate) clipboard: EventLayout,
    pub(crate) message: EventLayout,
    pub(crate) close_event: EventLayout,
    pub(crate) media_query_list_event: EventLayout,
    pub(crate) hash_change: EventLayout,
    pub(crate) page_transition: EventLayout,
    pub(crate) storage: EventLayout,
    pub(crate) custom_event: EventLayout,
    pub(crate) ui_event_constructed: EventLayout,
    pub(crate) mouse_event_constructed: EventLayout,
    pub(crate) keyboard_event_constructed: EventLayout,
    pub(crate) focus_event_constructed: EventLayout,
    pub(crate) input_event_constructed: EventLayout,
    pub(crate) promise_rejection_event: EventLayout,
    pub(crate) error_event: EventLayout,
    pub(crate) pop_state_event: EventLayout,
    pub(crate) submit_event: EventLayout,
    pub(crate) formdata_event: EventLayout,
    pub(crate) toggle_event: EventLayout,
    pub(crate) composition_event_constructed: EventLayout,
    pub(crate) clipboard_event_constructed: EventLayout,
    pub(crate) progress_event: EventLayout,
    pub(crate) before_unload_event: EventLayout,
    pub(crate) wheel_event_constructed: EventLayout,
    pub(crate) pointer_event_constructed: EventLayout,
    pub(crate) drag_event_constructed: EventLayout,
    pub(crate) touch_event_constructed: EventLayout,
}
#[inline]
fn push_num(slots: &mut Vec<PropertyValue>, v: f64) {
    slots.push(PropertyValue::Data(JsValue::Number(v)));
}
fn push_bool(slots: &mut Vec<PropertyValue>, v: bool) {
    slots.push(PropertyValue::Data(JsValue::Boolean(v)));
}
fn push_str(slots: &mut Vec<PropertyValue>, sid: StringId) {
    slots.push(PropertyValue::Data(JsValue::String(sid)));
}
fn push_val(slots: &mut Vec<PropertyValue>, v: JsValue) {
    slots.push(PropertyValue::Data(v));
}

/// Single source of truth for `EventPayload` ↔
/// `(ShapeId, payload-slot sequence)`.  Picks the terminal shape
/// and appends the variant-specific slot values to `slots` in a
/// single match — adding a new variant touches only this function,
/// [`VmInner::build_precomputed_event_shapes`], and the
/// [`PrecomputedEventShapes`] struct.
///
/// `slots` must already contain the `isTrusted` accessor.
/// Then `dispatch_payload` appends exactly
/// `<terminal_shape>.property_count() - 1` entries.
/// Debug builds verify that delta via [`payload_key_count`].
///
/// `vm` is needed because some variants intern payload strings such as `Keyboard.key`.
#[allow(clippy::too_many_lines)]
pub(super) fn dispatch_payload(
    vm: &mut VmInner,
    slots: &mut Vec<PropertyValue>,
    payload: &EventPayload,
) -> EventLayout {
    // Pull the shape_id first as a `Copy` value so the rest of the
    // function can borrow `vm` mutably for interning / wrapper
    // allocation without conflicting with the shapes borrow.
    let shape_id: EventLayout = {
        let shapes = vm
            .precomputed_event_shapes
            .as_ref()
            .expect("precomputed_event_shapes must be built before dispatch_payload");
        match payload {
            // Six families share their UA shape with the corresponding
            // ctor shape (`#11-event-modern-extras-shape-fold`,
            // 2026-05-13): UA-fired Mouse / Keyboard / Wheel / Focus /
            // Input / Composition events now carry the same own-data
            // surface as their `new XEvent(type, init)` counterparts.
            // `getOwnPropertyNames(uaEvent)` matches
            // `getOwnPropertyNames(ctorEvent)` per family — values may
            // differ (UA `view = window`, ctor `view = null`).
            EventPayload::Mouse(_) => shapes.mouse_event_constructed,
            EventPayload::Keyboard(_) => shapes.keyboard_event_constructed,
            EventPayload::Transition(_) => shapes.transition,
            EventPayload::Animation(_) => shapes.animation,
            EventPayload::Input(_) => shapes.input_event_constructed,
            EventPayload::Clipboard(_) => shapes.clipboard,
            EventPayload::Composition(_) => shapes.composition_event_constructed,
            EventPayload::Focus(_) => shapes.focus_event_constructed,
            EventPayload::Wheel(_) => shapes.wheel_event_constructed,
            EventPayload::Message { .. } => shapes.message,
            EventPayload::CloseEvent(_) => shapes.close_event,
            EventPayload::HashChange(_) => shapes.hash_change,
            EventPayload::PageTransition(_) => shapes.page_transition,
            EventPayload::Storage { .. } => shapes.storage,
            // `Scroll` / `None` / unknown non-exhaustive variants
            // install no payload properties → the isTrusted shape.
            EventPayload::BeforeUnload => shapes.before_unload_event,
            _ => shapes.core,
        }
    };

    let len_before = slots.len();

    match payload {
        EventPayload::Keyboard(k) => {
            // Order matches `keyboard_event_constructed` (
            // 9 keyboard slots: key, code, location, ctrlKey,
            // shiftKey, altKey, metaKey, repeat, isComposing).  UA
            // payload omits location / isComposing — defaults to 0 /
            // false per WebIDL §3.4.
            let key_sid = vm.strings.intern(&k.key);
            let code_sid = vm.strings.intern(&k.code);
            push_str(slots, key_sid);
            push_str(slots, code_sid);
            push_num(slots, 0.0); // location
            push_bool(slots, k.ctrl_key);
            push_bool(slots, k.shift_key);
            push_bool(slots, k.alt_key);
            push_bool(slots, k.meta_key);
            push_bool(slots, k.repeat);
            push_bool(slots, false); // isComposing
        }
        EventPayload::Transition(t) => {
            // propertyName, elapsedTime, pseudoElement
            let name_sid = vm.strings.intern(&t.property_name);
            let pe_sid = vm.strings.intern(&t.pseudo_element);
            push_str(slots, name_sid);
            push_num(slots, t.elapsed_time);
            push_str(slots, pe_sid);
        }
        EventPayload::Animation(a) => {
            // animationName, elapsedTime, pseudoElement
            let name_sid = vm.strings.intern(&a.animation_name);
            let pe_sid = vm.strings.intern(&a.pseudo_element);
            push_str(slots, name_sid);
            push_num(slots, a.elapsed_time);
            push_str(slots, pe_sid);
        }
        EventPayload::Input(i) => {
            // Order matches `input_event_constructed` (
            // data, isComposing, inputType, dataTransfer).  Note this
            // is NOT the historical UA order (inputType, data,
            // isComposing) — the ctor shape lists data first per the
            // WebIDL declaration in Input Events L2 §5.  UA payload
            // omits `dataTransfer`; defaults to null until a future
            // host-side input flow populates real clipboard /
            // composition DataTransfer payloads.
            let type_sid = vm.strings.intern(&i.input_type);
            let data_val = match &i.data {
                Some(str_) => JsValue::String(vm.strings.intern(str_)),
                None => JsValue::Null,
            };
            push_val(slots, data_val);
            push_bool(slots, i.is_composing);
            push_str(slots, type_sid);
            push_val(slots, JsValue::Null); // dataTransfer
        }
        EventPayload::Clipboard(c) => {
            // dataType, data
            let type_sid = vm.strings.intern(&c.data_type);
            let data_sid = vm.strings.intern(&c.data);
            push_str(slots, type_sid);
            push_str(slots, data_sid);
        }
        EventPayload::Composition(c) => {
            // Order matches `composition_event_constructed`
            // (`data`).
            let data_sid = vm.strings.intern(&c.data);
            push_str(slots, data_sid);
        }
        EventPayload::Message {
            data,
            origin,
            last_event_id,
        } => {
            // data, origin, lastEventId, source, ports — full
            // payload-slot extension matching the `message` shape
            // declared by `build_precomputed_event_shapes`.  The
            // shell-side payload struct doesn't carry `source` or
            // `ports` yet (MessagePort lands with
            // `#11-messageport-transfer`), so they
            // surface as `null` / fresh empty Array — the JS-visible
            // `MessageEvent` shape stays in lockstep with the
            // `dispatch_post_message` path that does carry them.
            let data_sid = vm.strings.intern(data);
            let origin_sid = vm.strings.intern(origin);
            let last_id_sid = vm.strings.intern(last_event_id);
            push_str(slots, data_sid);
            push_str(slots, origin_sid);
            push_str(slots, last_id_sid);
            push_val(slots, JsValue::Null);
            let ports_arr = vm.create_array_object(Vec::new());
            push_val(slots, JsValue::Object(ports_arr));
        }
        EventPayload::CloseEvent(c) => {
            // code, reason, wasClean
            let reason_sid = vm.strings.intern(&c.reason);
            push_num(slots, f64::from(c.code));
            push_str(slots, reason_sid);
            push_bool(slots, c.was_clean);
        }
        EventPayload::HashChange(h) => {
            // oldURL, newURL
            let old_sid = vm.strings.intern(&h.old_url);
            let new_sid = vm.strings.intern(&h.new_url);
            push_str(slots, old_sid);
            push_str(slots, new_sid);
        }
        EventPayload::PageTransition(p) => {
            // persisted
            push_bool(slots, p.persisted);
        }
        EventPayload::Storage {
            key,
            old_value,
            new_value,
            url,
        } => {
            // key, oldValue, newValue, url, storageArea
            let opt = |vm: &mut VmInner, str_: &Option<String>| match str_ {
                Some(x) => JsValue::String(vm.strings.intern(x)),
                None => JsValue::Null,
            };
            let key_val = opt(vm, key);
            let old_val = opt(vm, old_value);
            let new_val = opt(vm, new_value);
            let url_sid = vm.strings.intern(url);
            push_val(slots, key_val);
            push_val(slots, old_val);
            push_val(slots, new_val);
            push_str(slots, url_sid);
            // `storageArea` is `null` on UA-dispatched events:
            // cross-VM dispatch is shell-driven and no
            // backing Storage object is associated with the
            // dispatched event in the receiving VM.  Same as
            // `set_storage_payload` in the boa precedent.
            push_val(slots, JsValue::Null);
        }
        EventPayload::Mouse(_)
        | EventPayload::Focus(_)
        | EventPayload::Wheel(_)
        | EventPayload::Scroll
        | EventPayload::None
        | EventPayload::BeforeUnload => {
            // No extra slots.  Terminal shape = `core`.
        }
        // `EventPayload` is `#[non_exhaustive]`.  A new upstream
        // variant landing without a matching arm here installs no
        // payload slots — matches the `core` terminal shape returned
        // by the shape-selection match above.  Debug-trips so test
        // runs surface the omission; release silently no-ops to
        // avoid hard-failing dispatch on payloads we just don't
        // display yet.
        _ => debug_assert!(
            false,
            "unhandled EventPayload variant in dispatch_payload — \
             add a matching arm to BOTH the shape selection above \
             and the payload-slot writer below, plus an entry in \
             build_precomputed_event_shapes",
        ),
    }

    // Variant-count invariant: every payload writer pushes exactly
    // the number of slots its terminal shape expects.  Catches
    // "writer forgot a push" or "shape added a key without writer"
    // drift in debug runs; release builds still pass through to
    // `define_with_precomputed_shape`'s own count assertion.
    debug_assert_eq!(
        slots.len() - len_before,
        payload_key_count(vm, shape_id.shape),
        "dispatch_payload: writer and shape disagree on payload key count"
    );

    shape_id
}

/// Number of payload-specific keys in `shape_id` — that is, total
/// properties minus the `isTrusted` accessor.  Panics if `shape_id` is bogus
/// (out-of-bounds into `vm.shapes`); callers always pass a shape
/// returned by `build_precomputed_event_shapes`, so this shouldn't
/// fire outside test code.
pub(crate) fn payload_key_count(vm: &VmInner, shape_id: ShapeId) -> usize {
    vm.shapes[shape_id as usize]
        .ordered_entries
        .len()
        .saturating_sub(1)
}

impl VmInner {
    /// Walk shape-add transitions for the isTrusted accessor
    /// followed by each `EventPayload` variant's payload keys, caching
    /// the terminal `ShapeId` per variant.
    ///
    /// Called exactly once from `register_globals` after the payload
    /// `WellKnownStrings` are interned.  Every `shape_add_transition`
    /// call permanently adds a Shape to `VmInner.shapes` but the cost
    /// is paid once at VM creation (~30 shapes × negligible per-shape
    /// memory) in exchange for eliminating ~17 transition lookups and
    /// ~8 intern calls **per dispatched event** at runtime.
    #[allow(clippy::too_many_lines)]
    pub(in crate::vm) fn build_precomputed_event_shapes(&mut self) -> PrecomputedEventShapes {
        let core = self.shape_add_transition(
            ROOT_SHAPE,
            PropertyKey::String(self.well_known.is_trusted),
            PropertyAttrs {
                configurable: false,
                ..PropertyAttrs::WEBIDL_RO_ACCESSOR
            },
        );
        let transition = extend(
            self,
            core,
            &[
                self.well_known.property_name,
                self.well_known.elapsed_time,
                self.well_known.pseudo_element,
            ],
        );
        let animation = extend(
            self,
            core,
            &[
                self.well_known.animation_name,
                self.well_known.elapsed_time,
                self.well_known.pseudo_element,
            ],
        );
        let clipboard = extend(
            self,
            core,
            &[self.well_known.data_type, self.well_known.data],
        );
        let message = extend(
            self,
            core,
            &[
                self.well_known.data,
                self.well_known.origin,
                self.well_known.last_event_id,
                self.well_known.source,
                self.well_known.ports,
            ],
        );
        // CloseEvent's numeric `code` shares the JS-visible name with
        // Keyboard's `code` → same StringId (StringPool canonicalises);
        // the shared `well_known.code` field is used for both.
        let close_event = extend(
            self,
            core,
            &[
                self.well_known.code,
                self.well_known.reason,
                self.well_known.was_clean,
            ],
        );
        // MediaQueryListEvent (CSSOM-View §4.2): `media` + `matches`, in
        // IDL dictionary order (the ctor + 2b-ii host-fire write slots in
        // this order).
        let media_query_list_event = extend(
            self,
            core,
            &[self.well_known.media, self.well_known.matches],
        );
        let hash_change = extend(
            self,
            core,
            &[self.well_known.old_url, self.well_known.new_url],
        );
        let page_transition = extend(self, core, &[self.well_known.persisted]);
        let storage = extend(
            self,
            core,
            &[
                self.well_known.key,
                self.well_known.old_value,
                self.well_known.new_value,
                self.well_known.url,
                self.well_known.storage_area,
            ],
        );
        // HTML/UI properties now live in typed event state. The remaining
        // descendants add only their own unmigrated fields to isTrusted.
        let keyboard_event_constructed = extend(
            self,
            core,
            &[
                self.well_known.key,
                self.well_known.code,
                self.well_known.location,
                self.well_known.ctrl_key,
                self.well_known.shift_key,
                self.well_known.alt_key,
                self.well_known.meta_key,
                self.well_known.repeat,
                self.well_known.is_composing,
            ],
        );
        // `input_event_constructed`: data, isComposing, inputType,
        // dataTransfer — also reused by the UA-dispatch Input arm
        // since the shape-fold (`#11-event-modern-extras-shape-fold`).
        let input_event_constructed = extend(
            self,
            core,
            &[
                self.well_known.data,
                self.well_known.is_composing,
                self.well_known.input_type,
                self.well_known.data_transfer,
            ],
        );

        // Non-UIEvent specialized constructor shapes.  Chain to
        // `core` directly — these don't inherit `view` / `detail`
        // since their WebIDL interfaces extend Event, not UIEvent.
        let promise_rejection_event = extend(
            self,
            core,
            &[self.well_known.promise, self.well_known.reason],
        );
        let error_event = extend(
            self,
            core,
            &[
                self.well_known.message,
                self.well_known.filename,
                self.well_known.lineno,
                self.well_known.colno,
                self.well_known.error,
            ],
        );
        let pop_state_event = extend(self, core, &[self.well_known.state]);

        // D-10 events-misc constructor shapes.
        let submit_event = extend(self, core, &[self.well_known.submitter]);
        let formdata_event = extend(self, core, &[self.well_known.form_data]);
        // ToggleEvent slot order: newState before oldState (matches
        // dispatch_toggle_event hand-rolled allocation + Chrome
        // DevTools enumeration order).
        let toggle_event = extend(
            self,
            core,
            &[self.well_known.new_state, self.well_known.old_state],
        );
        let composition_event_constructed = extend(self, core, &[self.well_known.data]);
        let clipboard_event_constructed = extend(self, core, &[self.well_known.clipboard_data]);
        let progress_event = extend(
            self,
            core,
            &[
                self.well_known.length_computable,
                self.well_known.loaded,
                self.well_known.total,
            ],
        );
        // BeforeUnloadEvent shape stays at isTrusted — `returnValue` is a
        // mutable prototype accessor backed by an internal slot, not an
        // own-data shape slot.
        let before_unload_event = core;
        // TouchEvent extends UIEvent with 3 TouchLists + 4 modifier
        // flags.  Order matches `touch.rs::native_touch_event_constructor`.
        let touch_event_constructed = extend(
            self,
            core,
            &[
                self.well_known.touches,
                self.well_known.target_touches,
                self.well_known.changed_touches,
                self.well_known.ctrl_key,
                self.well_known.shift_key,
                self.well_known.alt_key,
                self.well_known.meta_key,
            ],
        );
        // Touch.constructed shape — empty (all state on side table).
        PrecomputedEventShapes {
            core: EventLayout {
                shape: core,
                interface: EventInterface::Event,
            },
            transition: EventLayout {
                shape: transition,
                interface: EventInterface::Transition,
            },
            animation: EventLayout {
                shape: animation,
                interface: EventInterface::Animation,
            },
            clipboard: EventLayout {
                shape: clipboard,
                interface: EventInterface::Clipboard,
            },
            message: EventLayout {
                shape: message,
                interface: EventInterface::Message,
            },
            close_event: EventLayout {
                shape: close_event,
                interface: EventInterface::Close,
            },
            media_query_list_event: EventLayout {
                shape: media_query_list_event,
                interface: EventInterface::MediaQueryList,
            },
            hash_change: EventLayout {
                shape: hash_change,
                interface: EventInterface::HashChange,
            },
            page_transition: EventLayout {
                shape: page_transition,
                interface: EventInterface::PageTransition,
            },
            storage: EventLayout {
                shape: storage,
                interface: EventInterface::Storage,
            },
            custom_event: EventLayout {
                shape: core,
                interface: EventInterface::Custom,
            },
            ui_event_constructed: EventLayout {
                shape: core,
                interface: EventInterface::UI,
            },
            mouse_event_constructed: EventLayout {
                shape: core,
                interface: EventInterface::Mouse,
            },
            keyboard_event_constructed: EventLayout {
                shape: keyboard_event_constructed,
                interface: EventInterface::Keyboard,
            },
            focus_event_constructed: EventLayout {
                shape: core,
                interface: EventInterface::Focus,
            },
            input_event_constructed: EventLayout {
                shape: input_event_constructed,
                interface: EventInterface::Input,
            },
            promise_rejection_event: EventLayout {
                shape: promise_rejection_event,
                interface: EventInterface::PromiseRejection,
            },
            error_event: EventLayout {
                shape: error_event,
                interface: EventInterface::ErrorEvent,
            },
            pop_state_event: EventLayout {
                shape: pop_state_event,
                interface: EventInterface::PopState,
            },
            submit_event: EventLayout {
                shape: submit_event,
                interface: EventInterface::Submit,
            },
            formdata_event: EventLayout {
                shape: formdata_event,
                interface: EventInterface::FormData,
            },
            toggle_event: EventLayout {
                shape: toggle_event,
                interface: EventInterface::Toggle,
            },
            composition_event_constructed: EventLayout {
                shape: composition_event_constructed,
                interface: EventInterface::Composition,
            },
            clipboard_event_constructed: EventLayout {
                shape: clipboard_event_constructed,
                interface: EventInterface::Clipboard,
            },
            progress_event: EventLayout {
                shape: progress_event,
                interface: EventInterface::Progress,
            },
            before_unload_event: EventLayout {
                shape: before_unload_event,
                interface: EventInterface::BeforeUnload(self.well_known.empty),
            },
            wheel_event_constructed: EventLayout {
                shape: core,
                interface: EventInterface::Wheel,
            },
            pointer_event_constructed: EventLayout {
                shape: core,
                interface: EventInterface::Pointer,
            },
            drag_event_constructed: EventLayout {
                shape: core,
                interface: EventInterface::Drag,
            },
            touch_event_constructed: EventLayout {
                shape: touch_event_constructed,
                interface: EventInterface::Touch,
            },
        }
    }
}

/// Walk `shape_add_transition` for each key under WEBIDL_RO attrs,
/// returning the terminal ShapeId.  Free function (not a closure)
/// because the borrow checker rejects reusing an `&mut self`-capturing
/// closure across sibling calls.
fn extend(vm: &mut VmInner, parent: ShapeId, keys: &[StringId]) -> ShapeId {
    let attrs = PropertyAttrs::WEBIDL_RO;
    let mut s = parent;
    for &k in keys {
        s = vm.shape_add_transition(s, PropertyKey::String(k), attrs);
    }
    s
}
