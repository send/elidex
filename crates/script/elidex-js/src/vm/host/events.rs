//! Event creation, Web IDL registration and shared receiver validation.
//! Both UA and script factories publish internal state before page exposure.

#![cfg(feature = "engine")]

use elidex_plugin::EventPayload;
use elidex_script_session::event_dispatch::{DispatchEvent, DispatchFlags};

use super::super::event_state::{
    EventData, EventDetail, EventInterface, EventState, MouseData, MouseExtra, RelatedTarget,
};
use super::super::natives_event::{
    native_event_attribute, native_event_composed_path, native_event_prevent_default,
    native_event_stop_immediate_propagation, native_event_stop_propagation,
};
use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, StringId, VmError,
};
use super::super::{NativeFn, VmInner};

/// Build the same internal slots for a new event and an in-flight UA event.
fn event_kind(
    state: EventState,
    type_sid: StringId,
    init: EventInit,
    flags: DispatchFlags,
    passive: bool,
) -> ObjectKind {
    ObjectKind::Event {
        state: Box::new(state),
        type_sid,
        passive,
        bubbles: init.bubbles,
        cancelable: init.cancelable,
        composed: init.composed,
        default_prevented: flags.default_prevented,
        propagation_stopped: flags.propagation_stopped,
        immediate_propagation_stopped: flags.immediate_propagation_stopped,
        composed_path: None,
    }
}

impl VmInner {
    /// DOM §2.2 composedPath() starts at the dispatch target. The plan
    /// stores entities in capture order, so reverse them at the JS boundary.
    /// Closed-tree filtering (steps 7–16) still needs per-listener visibility
    /// (#11-shadow-slot-assignment-flat-tree).
    pub(super) fn seed_composed_path(&mut self, event_id: ObjectId, path: &[elidex_ecs::Entity]) {
        let elements = path
            .iter()
            .rev()
            .map(|&entity| JsValue::Object(self.create_element_wrapper(entity)))
            .collect();
        let arr_id = self.create_array_object(elements);
        if let ObjectKind::Event { composed_path, .. } = &mut self.get_object_mut(event_id).kind {
            *composed_path = Some(arr_id);
        }
    }

    /// DOM §2.9 invoke step 4. No page property participates in dispatch.
    pub(super) fn set_event_related_target(
        &mut self,
        event: ObjectId,
        entity: Option<elidex_ecs::Entity>,
    ) {
        let related = match entity {
            Some(node) => {
                if self.event_state_mut(event).related.node() == Some(node) {
                    return;
                }
                RelatedTarget::Node(node, self.create_element_wrapper(node))
            }
            None => RelatedTarget::Absent,
        };
        self.event_state_mut(event).related = related;
    }

    /// Web IDL §3.7.3, §3.7.6 and DOM §2.2. Install attributes before operations.
    pub(in crate::vm) fn register_event_prototype(&mut self) {
        let proto = self.create_object_with_methods(&[]);
        self.event_prototype = Some(proto);
        let w = &self.well_known;
        for name in [
            w.event_type,
            w.target,
            w.src_element,
            w.current_target,
            w.event_phase,
            w.bubbles,
            w.cancelable,
            w.default_prevented,
            w.composed,
            w.time_stamp,
        ] {
            self.install_bound_accessor_pair(
                proto,
                name,
                native_event_attribute,
                None,
                name,
                PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
        self.install_methods(
            proto,
            &[
                ("composedPath", native_event_composed_path as NativeFn),
                ("stopPropagation", native_event_stop_propagation),
                (
                    "stopImmediatePropagation",
                    native_event_stop_immediate_propagation,
                ),
                ("preventDefault", native_event_prevent_default),
            ],
        );
        self.event_trust_shape = self.shape_add_transition(
            shape::ROOT_SHAPE,
            PropertyKey::String(self.well_known.is_trusted),
            PropertyAttrs {
                configurable: false,
                ..PropertyAttrs::WEBIDL_RO_ACCESSOR
            },
        );
        self.event_trust_getter = Some(self.create_native_function_bound(
            "get isTrusted",
            native_event_attribute,
            self.well_known.is_trusted,
        ));
    }

    fn trust_accessor(&self) -> PropertyValue {
        PropertyValue::Accessor {
            getter: Some(self.event_trust_getter.expect("registered Event getter")),
            setter: None,
        }
    }

    /// DOM §2.2. Only the unforgeable isTrusted getter is an own property.
    fn publish_event(&mut self, prototype: Option<ObjectId>, kind: ObjectKind) -> ObjectId {
        self.alloc_object(Object {
            kind,
            storage: PropertyStorage::Shaped {
                shape: self.event_trust_shape,
                transitions: 0,
                slots: vec![self.trust_accessor()],
            },
            prototype,
            extensible: true,
        })
    }

    pub(crate) fn create_event_object(
        &mut self,
        event: &DispatchEvent,
        target: ObjectId,
        current: ObjectId,
        passive: bool,
    ) -> ObjectId {
        let type_sid = self.strings.intern(&event.event_type);
        let mut g = self.push_stack_scope();
        g.stack
            .extend([JsValue::Object(target), JsValue::Object(current)]);
        let interface = match &event.payload {
            EventPayload::BeforeUnload { .. } => EventInterface::BeforeUnload(g.well_known.empty),
            EventPayload::Storage { .. } => EventInterface::Storage,
            EventPayload::Transition(_) => EventInterface::Transition,
            EventPayload::Animation(_) => EventInterface::Animation,
            EventPayload::Message(_) => EventInterface::Message,
            EventPayload::CloseEvent(_) => EventInterface::Close,
            EventPayload::PageTransition(_) => EventInterface::PageTransition,
            EventPayload::HashChange(_) => EventInterface::HashChange,
            EventPayload::Mouse(_) => EventInterface::Mouse,
            EventPayload::Keyboard(_) => EventInterface::Keyboard,
            EventPayload::Focus(_) => EventInterface::Focus,
            EventPayload::Wheel(_) => EventInterface::Wheel,
            EventPayload::Input(_) => EventInterface::Input,
            EventPayload::Clipboard(_) => EventInterface::Clipboard,
            EventPayload::Composition(_) => EventInterface::Composition,
            EventPayload::None | EventPayload::Scroll => EventInterface::Event,
            _ => {
                debug_assert!(false, "unhandled event payload");
                EventInterface::Event
            }
        };
        let prototype = g.prototype_for_payload(interface);
        let mut state = EventState::new(
            interface,
            event.is_trusted,
            g.start_instant.elapsed().as_secs_f64() * 1000.0,
        );
        state.target = Some(target);
        state.current = Some(current);
        state.phase = event.phase;
        let init = EventInit {
            bubbles: event.bubbles,
            cancelable: event.cancelable,
            composed: event.composed,
        };
        g.seed_dispatch_payload(&event.payload, &mut state);
        state.data.visit_values(|value| g.stack.push(value));
        if let Some(related) = state.related.object() {
            g.stack.push(JsValue::Object(related));
        }
        let kind = event_kind(state, type_sid, init, event.flags, passive);
        let id = g.publish_event(prototype, kind);
        if !event.composed_path.is_empty() {
            g.stack.push(JsValue::Object(id));
            g.seed_composed_path(id, &event.composed_path);
        }
        id
    }

    /// Convert host fields once before the caller roots and publishes the event.
    fn seed_dispatch_payload(&mut self, payload: &EventPayload, state: &mut EventState) {
        if matches!(
            payload,
            EventPayload::Mouse(_)
                | EventPayload::Wheel(_)
                | EventPayload::Keyboard(_)
                | EventPayload::Focus(_)
                | EventPayload::Input(_)
                | EventPayload::Composition(_)
        ) {
            state.view = JsValue::Object(self.global_object);
            state.detail = EventDetail::Ui(elidex_plugin::UiEventData::default());
        }
        match payload {
            EventPayload::Keyboard(k) => {
                state.data = EventData::Keyboard(elidex_plugin::KeyboardEventData {
                    key: self.strings.intern(&k.key),
                    code: self.strings.intern(&k.code),
                    location: k.location,
                    ctrl_key: k.ctrl_key,
                    shift_key: k.shift_key,
                    alt_key: k.alt_key,
                    meta_key: k.meta_key,
                    repeat: k.repeat,
                    is_composing: k.is_composing,
                });
            }
            EventPayload::Input(i) => {
                state.data = EventData::Input(
                    elidex_plugin::InputEventData {
                        data: i.data.as_deref().map(|data| self.strings.intern(data)),
                        input_type: self.strings.intern(&i.input_type),
                        is_composing: i.is_composing,
                    },
                    JsValue::Null,
                );
            }
            EventPayload::Composition(c) => {
                state.data = EventData::Composition(elidex_plugin::CompositionEventData {
                    data: self.strings.intern(&c.data),
                });
            }
            EventPayload::Clipboard(_) => state.data = EventData::Clipboard(JsValue::Null),
            EventPayload::Mouse(base) => {
                state.data = EventData::Mouse(Box::new(MouseData {
                    base: base.clone(),
                    extra: MouseExtra::None,
                }));
            }
            EventPayload::Wheel(data) => {
                state.data = EventData::Mouse(Box::new(MouseData {
                    base: elidex_plugin::MouseEventInit::default(),
                    extra: MouseExtra::Wheel(data.clone()),
                }));
            }
            EventPayload::Focus(data) => {
                if let Some(node) = data.related_target.and_then(elidex_ecs::Entity::from_bits) {
                    let wrapper = self.create_element_wrapper(node);
                    state.related = RelatedTarget::Node(node, wrapper);
                }
            }
            _ => state.data = self.non_ui_event_data(payload),
        }
    }

    fn non_ui_event_data(&mut self, payload: &EventPayload) -> EventData {
        match payload {
            EventPayload::Transition(t) => {
                EventData::Transition(elidex_plugin::TransitionEventData {
                    property_name: self.strings.intern(&t.property_name),
                    elapsed_time: t.elapsed_time,
                    pseudo_element: self.strings.intern(&t.pseudo_element),
                })
            }
            EventPayload::Animation(t) => EventData::Animation(elidex_plugin::AnimationEventData {
                animation_name: self.strings.intern(&t.animation_name),
                elapsed_time: t.elapsed_time,
                pseudo_element: self.strings.intern(&t.pseudo_element),
            }),
            EventPayload::PageTransition(p) => EventData::PageTransition(p.clone()),
            EventPayload::HashChange(t) => {
                EventData::HashChange(elidex_plugin::HashChangeEventData {
                    old_url: self.strings.intern(&t.old_url),
                    new_url: self.strings.intern(&t.new_url),
                })
            }
            #[cfg(feature = "compat-webapi")]
            EventPayload::Storage {
                key,
                old_value,
                new_value,
                url,
            } => {
                let mut text = |s: &Option<String>| {
                    s.as_ref()
                        .map_or(JsValue::Null, |s| JsValue::String(self.strings.intern(s)))
                };
                EventData::Storage {
                    key: text(key),
                    old_value: text(old_value),
                    new_value: text(new_value),
                    url: JsValue::String(self.strings.intern(url)),
                    storage_area: JsValue::Null,
                }
            }
            EventPayload::Message(message) => {
                let fields = elidex_plugin::MessageEventData {
                    data: JsValue::String(self.strings.intern(&message.data)),
                    origin: self.strings.intern(&message.origin),
                    last_event_id: self.strings.intern(&message.last_event_id),
                };
                let ports = JsValue::Object(self.create_array_object(Vec::new()));
                EventData::Message {
                    fields,
                    source: JsValue::Null,
                    ports,
                }
            }
            EventPayload::CloseEvent(close) => EventData::Close(elidex_plugin::CloseEventData {
                code: close.code,
                reason: self.strings.intern(&close.reason),
                was_clean: close.was_clean,
            }),
            _ => EventData::None,
        }
    }

    /// Construct returns a new branded Event. A preallocated receiver can also
    /// be a live upgrade wrapper or an earlier super() result. Never promote it.
    pub(super) fn typed_event(
        &mut self,
        construction: Option<(JsValue, super::super::value::CallMode)>,
        type_sid: StringId,
        init: EventInit,
        interface: EventInterface,
        data: EventData,
    ) -> ObjectId {
        let prototype = match construction {
            Some((JsValue::Object(id), super::super::value::CallMode::Construct { .. })) => {
                self.get_object(id).prototype
            }
            _ => self.prototype_for_payload(interface),
        };
        let mut state = EventState::new(
            interface,
            construction.is_none(),
            self.start_instant.elapsed().as_secs_f64() * 1000.0,
        );
        let mut roots = self.push_stack_scope();
        data.visit_values(|value| roots.stack.push(value));
        state.data = data;
        let kind = event_kind(state, type_sid, init, DispatchFlags::default(), false);
        roots.publish_event(prototype, kind)
    }

    pub(super) fn ua_event(
        &mut self,
        type_sid: StringId,
        init: EventInit,
        interface: EventInterface,
        data: EventData,
    ) -> ObjectId {
        self.typed_event(None, type_sid, init, interface, data)
    }

    /// Preserve the validated wrapper even for a non-Node EventTarget.
    pub(super) fn seed_related_target(&mut self, id: ObjectId, related: JsValue) {
        let JsValue::Object(other) = related else {
            return;
        };
        let endpoint = match self.get_object(other).kind {
            ObjectKind::HostObject { entity_bits } => RelatedTarget::Node(
                elidex_ecs::Entity::from_bits(entity_bits).expect("validated related target"),
                other,
            ),
            _ => RelatedTarget::Other(other),
        };
        self.event_state_mut(id).related = endpoint;
    }

    pub(super) fn event_state_mut(&mut self, id: ObjectId) -> &mut EventState {
        let ObjectKind::Event { state, .. } = &mut self.get_object_mut(id).kind else {
            unreachable!("validated Event")
        };
        state
    }

    pub(super) fn set_dispatch_target(&mut self, id: ObjectId, target: Option<ObjectId>) {
        self.event_state_mut(id).target = target;
    }

    pub(super) fn enter_invocation(
        &mut self,
        id: ObjectId,
        current: ObjectId,
        phase: elidex_plugin::EventPhase,
    ) {
        let state = self.event_state_mut(id);
        state.current = Some(current);
        state.phase = phase;
    }

    pub(super) fn finish_dispatch(&mut self, id: ObjectId) -> bool {
        let ObjectKind::Event {
            state,
            composed_path,
            propagation_stopped,
            immediate_propagation_stopped,
            default_prevented,
            ..
        } = &mut self.get_object_mut(id).kind
        else {
            unreachable!("validated Event")
        };
        state.current = None;
        state.phase = elidex_plugin::EventPhase::None;
        *composed_path = None;
        *propagation_stopped = false;
        *immediate_propagation_stopped = false;
        !*default_prevented
    }

    pub(in crate::vm) fn register_event_global(&mut self) {
        let proto_id = self
            .event_prototype
            .expect("register_event_global called before register_event_prototype");
        let ctor = self.create_constructor_only_function("Event", native_event_constructor);
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            ctor,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_id)),
            PropertyAttrs::BUILTIN,
        );
        let ctor_key = PropertyKey::String(self.well_known.constructor);
        self.define_shaped_property(
            proto_id,
            ctor_key,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
        let name = self.well_known.event_global;
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
    }

    /// Install `CustomEvent.prototype` (chained to `Event.prototype`),
    /// `CustomEvent.prototype.detail` accessor, `.constructor`
    /// back-pointer, and the `CustomEvent` global.  Must run after
    /// [`Self::register_event_global`] (which sets
    /// `self.event_prototype.constructor`).
    pub(in crate::vm) fn register_custom_event_global(&mut self) {
        let event_proto = self
            .event_prototype
            .expect("register_custom_event_global called before register_event_prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(event_proto),
            extensible: true,
        });
        self.install_accessor_pair(
            proto_id,
            self.well_known.detail,
            native_custom_event_get_detail,
            None,
            PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        self.custom_event_prototype = Some(proto_id);

        let ctor =
            self.create_constructor_only_function("CustomEvent", native_custom_event_constructor);
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            ctor,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_id)),
            PropertyAttrs::BUILTIN,
        );
        let ctor_key = PropertyKey::String(self.well_known.constructor);
        self.define_shaped_property(
            proto_id,
            ctor_key,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
        let name = self.well_known.custom_event_global;
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
    }
}

// ---------------------------------------------------------------------
// Constructors + init-dict parsers
// ---------------------------------------------------------------------

/// Extract the required `type` first-argument from a ctor call.
/// Absent arg → TypeError; Symbol or other non-string values pass
/// through `coerce::to_string` (Symbol throws per ECMA-262 §7.1.19).
pub(super) fn type_arg(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    interface: &str,
) -> Result<StringId, VmError> {
    let v = args.first().copied().ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to construct '{interface}': 1 argument required, but only 0 present.",
        ))
    })?;
    super::super::coerce::to_string(ctx.vm, v)
}

/// Web IDL §3.7.6–7 checks the implemented interface even after a prototype change.
pub(in crate::vm) fn require_event_subclass_receiver<S: std::fmt::Display>(
    ctx: &NativeContext<'_>,
    this: JsValue,
    expected: EventInterface,
    interface: &str,
    member: impl FnOnce() -> S,
    kind: BrandCheckKind<'_>,
) -> Result<ObjectId, VmError> {
    if let JsValue::Object(id) = this {
        if ctx
            .vm
            .get_object(id)
            .kind
            .implements_event_interface(expected)
        {
            return Ok(id);
        }
    }
    let member = member();
    let msg = match kind {
        BrandCheckKind::Attribute(op) => format!(
            "Failed to {op} '{member}' property from '{interface}': \
             Illegal invocation",
        ),
        BrandCheckKind::Operation => format!(
            "Failed to execute '{member}' on '{interface}': \
             Illegal invocation",
        ),
    };
    Err(VmError::type_error(msg))
}

/// Distinguishes the two brand-check error message templates
/// [`require_event_subclass_receiver`] supports.  Modelled as an enum
/// so the call site is forced to make an explicit choice; passing a
/// freeform `op: &str` would let callers accidentally compose the
/// wrong wording (R8 finding — operations were getting the
/// `"property from"` template intended for accessors).
#[derive(Clone, Copy)]
pub(in crate::vm) enum BrandCheckKind<'a> {
    /// IDL `attribute` getter (`"read"`) or setter (`"set"`).
    Attribute(&'a str),
    /// IDL operation / method (e.g. `getTargetRanges()`).
    Operation,
}

/// Wire a ctor function object to its prototype + the `name` global.
///
/// Shared between `Event` / `CustomEvent` (this module), the UIEvent
/// family ([`super::events_ui`]) and the direct-Event descendants
/// ([`super::events_extras`]) — all four register sites installed the
/// same three-step pattern: create the native ctor function, set
/// `ctor.prototype = proto_id` with BUILTIN attrs, set
/// `proto_id.constructor = ctor` with METHOD attrs, expose it as the
/// `name` global.  Returns the constructor, for its statics.
///
/// `shape` selects the [`CallShape`](crate::vm::value::CallShape) for the underlying NativeFunction:
/// [`CallShape::ConstructorOnly`](crate::vm::value::CallShape::ConstructorOnly) for WebIDL Interface ctors (`new`-only,
/// bare-call rejected at dispatch via the WebIDL §3.7.1 (Interface object)
/// creation algorithm step 1.2), or [`CallShape::IllegalConstructor`](crate::vm::value::CallShape::IllegalConstructor) for the
/// illegal-ctor wrappers reused for IDL types with no public constructor
/// (`TouchList` / `FileList` / `DataTransferItem` / `DataTransferItemList`
/// / `CanvasRenderingContext2D` / `OffscreenCanvasRenderingContext2D`)
/// where both `new Foo()` and bare `Foo()` throw "Illegal constructor"
/// at the gate (WebIDL §3.7.1 (Interface object) creation algorithm step 1.1).
pub(super) fn install_ctor(
    vm: &mut VmInner,
    proto_id: ObjectId,
    name: &str,
    func: NativeFn,
    global_sid: StringId,
    shape: super::super::value::CallShape,
) -> ObjectId {
    let ctor = match shape {
        super::super::value::CallShape::ConstructorOnly => {
            vm.create_constructor_only_function(name, func)
        }
        super::super::value::CallShape::IllegalConstructor => {
            vm.create_illegal_constructor_function(name, func)
        }
        super::super::value::CallShape::Ordinary => vm.create_constructable_function(name, func),
        super::super::value::CallShape::CallableOnly => {
            // install_ctor builds the `ctor.prototype` / `proto_id.constructor`
            // back-edge below, which is structurally meaningless on a
            // CallableOnly function (`new Foo()` would be rejected by
            // the construct admission, `VmInner::admit_construct`).  Reject at
            // install-time rather than producing a half-formed interface
            // object — if a CallableOnly Interface lands in future, give
            // it a sibling helper with no prototype back-edge.
            unreachable!(
                "install_ctor with CallShape::CallableOnly — \
                 use a CallableOnly-specific installer instead",
            );
        }
    };
    let proto_key = PropertyKey::String(vm.well_known.prototype);
    vm.define_shaped_property(
        ctor,
        proto_key,
        PropertyValue::Data(JsValue::Object(proto_id)),
        PropertyAttrs::BUILTIN,
    );
    let ctor_key = PropertyKey::String(vm.well_known.constructor);
    vm.define_shaped_property(
        proto_id,
        ctor_key,
        PropertyValue::Data(JsValue::Object(ctor)),
        PropertyAttrs::METHOD,
    );
    vm.define_global_property(
        global_sid,
        PropertyValue::Data(JsValue::Object(ctor)),
        PropertyAttrs::METHOD,
    );
    ctor
}

/// `EventInit` dictionary (WHATWG DOM §2.2).  Defaults: all `false`.
///
/// Both base and specialized constructors use [`parse_event_init`].
#[derive(Default, Clone, Copy)]
pub(crate) struct EventInit {
    pub(crate) bubbles: bool,
    pub(crate) cancelable: bool,
    pub(crate) composed: bool,
}

/// WHATWG DOM §2.2: parse an `EventInit` dictionary from `val`.
///
/// - `undefined` / `null` / missing → all flags `false`.
/// - Object → read `bubbles`, `cancelable`, `composed` (boolean coercion;
///   missing keys default to `false`).  Getter side-effects on the
///   init object are observable.
/// - Other (string / number / etc.) → `TypeError` matching WebIDL
///   dictionary coercion.
///
/// `interface` names the constructor for the error message
/// (`Event` / `CustomEvent`).
pub(super) fn parse_event_init(
    ctx: &mut NativeContext<'_>,
    val: JsValue,
    interface: &str,
) -> Result<EventInit, VmError> {
    match val {
        JsValue::Undefined | JsValue::Null => Ok(EventInit::default()),
        JsValue::Object(opts_id) => {
            // Read order is WebIDL §3.2.17 step 4.1 (lexicographic): bubbles,
            // cancelable, composed.
            // Each `get_property_value` may fire user getters; side
            // effects on the init object are observable.
            let mut out = EventInit::default();
            for (key_sid, slot) in [
                (ctx.vm.well_known.bubbles, &mut out.bubbles),
                (ctx.vm.well_known.cancelable, &mut out.cancelable),
                (ctx.vm.well_known.composed, &mut out.composed),
            ] {
                let v = ctx
                    .vm
                    .get_property_value(opts_id, PropertyKey::String(key_sid))?;
                *slot = super::super::coerce::to_boolean(ctx.vm, v);
            }
            Ok(out)
        }
        _ => Err(VmError::type_error(format!(
            "Failed to construct '{interface}': \
             The provided value is not of type '{interface}Init'.",
        ))),
    }
}

/// `new Event(type, eventInitDict?)` (WHATWG DOM §2.5).
///
/// - `type` required; absent → `TypeError`.  Non-string values
///   coerce via `ToString` (Symbol throws).
/// - `eventInitDict` optional; see [`parse_event_init`].
/// - `new` required; call-mode (`Event('click')`) → `TypeError`
///   (WebIDL §3.7.1 interface object: NewTarget undefined → TypeError).
fn native_event_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let type_arg = args.first().copied().ok_or_else(|| {
        VmError::type_error("Failed to construct 'Event': 1 argument required, but only 0 present.")
    })?;
    let type_sid = super::super::coerce::to_string(ctx.vm, type_arg)?;
    let init = parse_event_init(
        ctx,
        args.get(1).copied().unwrap_or(JsValue::Undefined),
        "Event",
    )?;
    let interface = EventInterface::Event;
    let mode = ctx.mode;
    let id = ctx.vm.typed_event(
        Some((this, mode)),
        type_sid,
        init,
        interface,
        crate::vm::event_state::EventData::None,
    );
    Ok(JsValue::Object(id))
}

/// `new CustomEvent(type, customEventInitDict?)` (WHATWG DOM §2.4).
///
/// Extends `EventInit` with `detail: any = null`.  Missing `detail`
/// defaults to `null` (WHATWG default); an explicit `{detail:
/// undefined}` is also `null` (WebIDL dictionary default applies when Get
/// returns `undefined`; see the in-body comment).
fn native_custom_event_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let type_arg = args.first().copied().ok_or_else(|| {
        VmError::type_error(
            "Failed to construct 'CustomEvent': 1 argument required, but only 0 present.",
        )
    })?;
    let type_sid = super::super::coerce::to_string(ctx.vm, type_arg)?;
    let init_arg = args.get(1).copied().unwrap_or(JsValue::Undefined);
    let base = parse_event_init(ctx, init_arg, "CustomEvent")?;
    // Read `detail` separately.  A missing key yields
    // `Undefined` from `get_property_value`; the WHATWG default is
    // `null`.  Both collapse to `null`: WebIDL §3.2.17 step 4.1.5 applies
    // the `= null` default when Get returns `undefined`, so an explicit
    // `{detail: undefined}` is also `null` (no own-key distinction
    // exists to add).
    let detail = match init_arg {
        JsValue::Object(opts_id) => {
            let v = ctx
                .vm
                .get_property_value(opts_id, PropertyKey::String(ctx.vm.well_known.detail))?;
            if matches!(v, JsValue::Undefined) {
                JsValue::Null
            } else {
                v
            }
        }
        _ => JsValue::Null,
    };
    let interface = EventInterface::Custom;
    let mode = ctx.mode;
    let mut vm = ctx.vm.push_temp_root(detail);
    let id = vm.typed_event(
        Some((this, mode)),
        type_sid,
        base,
        interface,
        crate::vm::event_state::EventData::None,
    );
    vm.event_state_mut(id).detail = EventDetail::Custom(detail);
    Ok(JsValue::Object(id))
}

/// DOM §2.4 CustomEvent.detail holds an arbitrary value.
fn native_custom_event_get_detail(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_event_subclass_receiver(
        ctx,
        this,
        EventInterface::Custom,
        "CustomEvent",
        || "detail",
        BrandCheckKind::Attribute("read"),
    )?;
    let EventDetail::Custom(value) = ctx.vm.event_state_mut(id).detail else {
        unreachable!("validated CustomEvent")
    };
    Ok(value)
}
