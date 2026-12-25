//! Transitional layouts for unmigrated event payloads. Each starts
//! with the realm's own non-configurable isTrusted accessor.
#![cfg(feature = "engine")]

use super::super::shape::{PropertyAttrs, ShapeId, ROOT_SHAPE};
use super::super::value::{JsValue, ObjectId, PropertyKey, PropertyValue, StringId};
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

/// Push the UIEvent-prefix slots (`view`, `detail`) for every UA-side
/// payload writer whose terminal shape extends `ui_event_constructed`.
///
/// Structural mirror of [`VmInner::build_ui_event_instance`](crate::vm::VmInner::build_ui_event_instance)'s
/// view and detail prefix. Both helpers must
/// emit slots at identical positions — drift between them re-creates
/// the D-10 R9 UA-shape gap (UA-fired `instanceof MouseEvent` returns
/// true but `event.view` returns `undefined`).  Six call sites consume
/// this helper today (`dispatch_payload` Mouse / Keyboard / Wheel /
/// Focus / Input / Composition arms); the slot-order TDD locks in
/// `tests_event_shape_fold.rs` are the mechanical safety net against
/// reorderings that bypass this helper.
///
/// **Value asymmetry vs ctor (deliberate)**:
/// the ctor path's `view` defaults to `JsValue::Null` per the
/// WebIDL declaration `attribute Window? view = null` on
/// `UIEventInit` (UI Events L3 attribute table).  The UA-fire path
/// defaults to `JsValue::Object(global_object)`: the "fire an event" /
/// "fire a trusted event" algorithms are silent on `view`, but the UI Events
/// event-type tables give it (e.g. §3.3.4.3 focusin: `UIEvent.view : Window`).
/// elidex populates it for UA-dispatched UI events from the target node's
/// owner document's `defaultView`.  Symmetry tests in `tests_event_shape_fold.rs`
/// assert NAME equality on `getOwnPropertyNames(uaEvent)` vs
/// `getOwnPropertyNames(ctorEvent)`, not value equality — checking
/// values would falsely flag this deliberate asymmetry.
///
/// `detail` is symmetric: both paths default to `0` per WebIDL §3.2
/// `attribute long detail = 0`.
///
/// Iframe milestone note: today there is exactly one realm per VM, so
/// `vm.global_object` and `event.target.ownerDocument.defaultView` are
/// the same `ObjectId`.  Once iframes ship, `view` should resolve to
/// the target's owner document's `defaultView` rather than the current
/// realm's `globalThis` — at that point this helper grows a target
/// argument and the value derivation moves into the caller.
fn push_ui_prefix(slots: &mut Vec<PropertyValue>, vm_global: ObjectId) {
    push_val(slots, JsValue::Object(vm_global));
    push_num(slots, 0.0);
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
/// `vm` is needed because some variants intern payload strings
/// (`Keyboard.key`, `Message.origin`, etc.) or allocate element
/// wrappers (`Focus.relatedTarget`).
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
        EventPayload::Mouse(m) => {
            // Order matches `mouse_event_constructed` (UI prefix +
            // 13 mouse slots: screenX, screenY, clientX, clientY,
            // ctrlKey, shiftKey, altKey, metaKey, button, buttons,
            // relatedTarget, movementX, movementY).  Within the
            // 13-slot block the modifier order swaps from the prior
            // UA layout (alt/ctrl/meta/shift → ctrl/shift/alt/meta)
            // and button/buttons move from the leading mouse slots
            // to positions 8/9.  TDD slot-order locks in
            // `tests_event_shape_fold.rs` are the safety net.
            //
            // UA payloads omit screenX/Y / movementX/Y / relatedTarget;
            // they default to spec values (0 / 0 / null) — host shells
            // can populate real values via this same writer once they
            // start carrying them in `MouseEventInit`.
            push_ui_prefix(slots, vm.global_object);
            push_num(slots, 0.0); // screenX
            push_num(slots, 0.0); // screenY
            push_num(slots, m.client_x);
            push_num(slots, m.client_y);
            push_bool(slots, m.ctrl_key);
            push_bool(slots, m.shift_key);
            push_bool(slots, m.alt_key);
            push_bool(slots, m.meta_key);
            push_num(slots, f64::from(m.button));
            push_num(slots, f64::from(m.buttons));
            push_val(slots, JsValue::Null); // relatedTarget
            push_num(slots, 0.0); // movementX
            push_num(slots, 0.0); // movementY
        }
        EventPayload::Keyboard(k) => {
            // Order matches `keyboard_event_constructed` (UI prefix +
            // 9 keyboard slots: key, code, location, ctrlKey,
            // shiftKey, altKey, metaKey, repeat, isComposing).  UA
            // payload omits location / isComposing — defaults to 0 /
            // false per WebIDL §3.4.
            let key_sid = vm.strings.intern(&k.key);
            let code_sid = vm.strings.intern(&k.code);
            push_ui_prefix(slots, vm.global_object);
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
            // Order matches `input_event_constructed` (UI prefix +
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
            push_ui_prefix(slots, vm.global_object);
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
            // (UI prefix + `data`).
            let data_sid = vm.strings.intern(&c.data);
            push_ui_prefix(slots, vm.global_object);
            push_str(slots, data_sid);
        }
        EventPayload::Focus(f) => {
            // Order matches `focus_event_constructed`
            // (UI prefix + `relatedTarget`).
            // `Entity::to_bits().get()` is NonZeroU64, so a `0` bits
            // value is a payload construction bug.  Fall back to
            // `null` rather than panic so a malformed payload still
            // produces a sensible JS value.
            let related_val = match f.related_target.and_then(elidex_ecs::Entity::from_bits) {
                Some(entity) => JsValue::Object(vm.create_element_wrapper(entity)),
                None => JsValue::Null,
            };
            push_ui_prefix(slots, vm.global_object);
            push_val(slots, related_val);
        }
        EventPayload::Wheel(w) => {
            // Order matches `wheel_event_constructed` (extends
            // `mouse_event_constructed`): UI prefix + 13 mouse slots
            // (all defaults — UA `WheelEventInit` carries none of the
            // mouse keys) + 4 wheel slots (deltaX, deltaY, deltaZ,
            // deltaMode).  UA payload omits deltaZ; defaults to 0.0
            // per WebIDL §5.5.
            push_ui_prefix(slots, vm.global_object);
            push_num(slots, 0.0); // screenX
            push_num(slots, 0.0); // screenY
            push_num(slots, 0.0); // clientX
            push_num(slots, 0.0); // clientY
            push_bool(slots, false); // ctrlKey
            push_bool(slots, false); // shiftKey
            push_bool(slots, false); // altKey
            push_bool(slots, false); // metaKey
            push_num(slots, 0.0); // button
            push_num(slots, 0.0); // buttons
            push_val(slots, JsValue::Null); // relatedTarget
            push_num(slots, 0.0); // movementX
            push_num(slots, 0.0); // movementY
            push_num(slots, w.delta_x);
            push_num(slots, w.delta_y);
            push_num(slots, 0.0); // deltaZ
            push_num(slots, f64::from(w.delta_mode));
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
        EventPayload::Scroll | EventPayload::None | EventPayload::BeforeUnload => {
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
        // CustomEvent.prototype: core + `detail`.
        let custom_event = extend(self, core, &[self.well_known.detail]);

        // UIEvent family constructor shapes.  Every descendant
        // chains through `ui_event_constructed` so its three
        // leading slots — isTrusted + `view` + `detail` — are identical
        // across the tree.  `shape_add_transition` deduplication means
        // MouseEvent's transition chain reuses the UIEvent prefix
        // without allocating duplicate intermediate shapes.
        let ui_event_constructed =
            extend(self, core, &[self.well_known.view, self.well_known.detail]);
        let mouse_event_constructed = extend(
            self,
            ui_event_constructed,
            &[
                self.well_known.screen_x,
                self.well_known.screen_y,
                self.well_known.client_x,
                self.well_known.client_y,
                self.well_known.ctrl_key,
                self.well_known.shift_key,
                self.well_known.alt_key,
                self.well_known.meta_key,
                self.well_known.button,
                self.well_known.buttons,
                self.well_known.related_target,
                self.well_known.movement_x,
                self.well_known.movement_y,
            ],
        );
        let keyboard_event_constructed = extend(
            self,
            ui_event_constructed,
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
        let focus_event_constructed = extend(
            self,
            ui_event_constructed,
            &[self.well_known.related_target],
        );
        // `input_event_constructed`: data, isComposing, inputType,
        // dataTransfer — also reused by the UA-dispatch Input arm
        // since the shape-fold (`#11-event-modern-extras-shape-fold`).
        let input_event_constructed = extend(
            self,
            ui_event_constructed,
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
        let composition_event_constructed =
            extend(self, ui_event_constructed, &[self.well_known.data]);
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
        // WheelEvent shape extends mouse_event_constructed with the 4
        // wheel-specific slots.  Slot order: deltaX, deltaY, deltaZ,
        // deltaMode (matches WebIDL declaration order in UI Events §5.5).
        let wheel_event_constructed = extend(
            self,
            mouse_event_constructed,
            &[
                self.well_known.delta_x,
                self.well_known.delta_y,
                self.well_known.delta_z,
                self.well_known.delta_mode,
            ],
        );

        // D-9 events-modern-input constructor shapes.
        // PointerEvent extends MouseEvent with 12 pointer-specific
        // slots.  Order matches `pointer.rs::parse_pointer_event_members`.
        let pointer_event_constructed = extend(
            self,
            mouse_event_constructed,
            &[
                self.well_known.pointer_id,
                self.well_known.width,
                self.well_known.height,
                self.well_known.pressure,
                self.well_known.tangential_pressure,
                self.well_known.tilt_x,
                self.well_known.tilt_y,
                self.well_known.twist,
                self.well_known.altitude_angle,
                self.well_known.azimuth_angle,
                self.well_known.pointer_type,
                self.well_known.is_primary,
            ],
        );
        // DragEvent extends MouseEvent with `dataTransfer`.
        let drag_event_constructed = extend(
            self,
            mouse_event_constructed,
            &[self.well_known.data_transfer],
        );
        // TouchEvent extends UIEvent with 3 TouchLists + 4 modifier
        // flags.  Order matches `touch.rs::native_touch_event_constructor`.
        let touch_event_constructed = extend(
            self,
            ui_event_constructed,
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
                shape: custom_event,
                interface: EventInterface::Custom,
            },
            ui_event_constructed: EventLayout {
                shape: ui_event_constructed,
                interface: EventInterface::UI,
            },
            mouse_event_constructed: EventLayout {
                shape: mouse_event_constructed,
                interface: EventInterface::Mouse,
            },
            keyboard_event_constructed: EventLayout {
                shape: keyboard_event_constructed,
                interface: EventInterface::Keyboard,
            },
            focus_event_constructed: EventLayout {
                shape: focus_event_constructed,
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
                shape: wheel_event_constructed,
                interface: EventInterface::Wheel,
            },
            pointer_event_constructed: EventLayout {
                shape: pointer_event_constructed,
                interface: EventInterface::Pointer,
            },
            drag_event_constructed: EventLayout {
                shape: drag_event_constructed,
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
