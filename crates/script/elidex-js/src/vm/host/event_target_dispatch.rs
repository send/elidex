//! Script-initiated `dispatchEvent` walk (WHATWG DOM §2.9 Dispatching events).
//!
//! Split from [`super::event_target`] to keep both files below the
//! 1000-line convention (cleanup tranche 2).  The entry point
//! [`dispatch_script_event`] is invoked by
//! [`super::event_target::native_event_target_dispatch_event`] after
//! receiver brand check and dispatch-flag tracking. The session owns
//! phase and listener ordering. This module updates the VM event slots.
//!
//! See [`super::event_target`]'s module doc for the higher-level
//! `addEventListener` / `removeEventListener` registration path
//! that ultimately routes through this dispatcher when scripts call
//! `target.dispatchEvent(evt)`.

#![cfg(feature = "engine")]

use elidex_plugin::EventPhase;
use elidex_script_session::event_dispatch::phases::{
    run_phases, Checkpoint, ListenerDriver, PhaseDriver,
};
use elidex_script_session::event_dispatch::{
    build_propagation_path, final_targets, DispatchEvent, DispatchFlags, EventPathItem,
    FinalTargets, ListenerPlanEntry,
};
use elidex_script_session::{ListenerId, ScriptFailure};

use super::super::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};
use super::dispatch_target::DispatchTarget;
use super::events::{
    set_event_slot_raw, EVENT_SLOT_CURRENT_TARGET, EVENT_SLOT_EVENT_PHASE, EVENT_SLOT_TARGET,
};

/// Inner dispatch walker — assumed preconditions (caller-validated):
/// - `event_id` names an `ObjectKind::Event` with the PR3.6
///   precomputed-shape layout.
/// - `target_entity` is a bound HostObject's backing entity.
/// - `ctx.vm.dispatched_events` already has `event_id` inserted.
///
/// Return contract: `Ok(!default_prevented)` on normal completion;
/// errors are surfaced only if the VM itself cannot continue
/// (e.g. allocator failure). A listener's exception is reported and leaves
/// the walk running (see [`run_phases`]).
pub(super) fn dispatch_script_event(
    ctx: &mut NativeContext<'_>,
    event_id: ObjectId,
    target_entity: elidex_ecs::Entity,
) -> Result<bool, VmError> {
    // ---- A. Extract the event's invariant attributes ----
    // The `type`, `bubbles`, `cancelable`, `composed` slots never
    // change across dispatch (they are WebIDL `readonly` per §2.2),
    // so one read up front suffices.  `cancelable` is read from
    // the internal slot (same source of truth as
    // `Event.prototype.preventDefault` consults) rather than the
    // data slot — both agree but the internal read is cheaper.
    // Read type / bubbles / cancelable / composed from the
    // authoritative `ObjectKind::Event` internal slots — not from
    // the JS-visible data properties.  WebIDL specifies these as
    // readonly IDL attributes backed by internal slots; browsers
    // use the slot value even when a user did `delete evt.type` or
    // shadowed the accessor on the instance.  Elidex mirrors this
    // by keeping the internal slot authoritative; the data
    // property is a mirror installed for enumeration / ergonomic
    // access but cannot hijack dispatch.
    let ObjectKind::Event {
        type_sid,
        bubbles,
        cancelable,
        composed,
        related_target_bits,
        ..
    } = ctx.vm.get_object(event_id).kind
    else {
        unreachable!("dispatch_script_event: receiver is not ObjectKind::Event")
    };
    let event_type_str = ctx.vm.strings.get_utf8(type_sid);

    // ---- B. Build the local DispatchEvent shim ----
    // The session builds its plan from a DispatchEvent. Project the
    // user's JS event into one (shallow projection — no payload,
    // no composed_path yet) so the shared helpers are reused.
    // Flag bits are loaded from the internal slots so that a
    // user who constructed the event with `default_prevented:
    // true` (impossible via ctor, but possible via direct slot
    // mutation) is respected.
    let initial_flags = {
        let ObjectKind::Event {
            default_prevented,
            propagation_stopped,
            immediate_propagation_stopped,
            ..
        } = ctx.vm.get_object(event_id).kind
        else {
            unreachable!();
        };
        DispatchFlags {
            default_prevented,
            propagation_stopped,
            immediate_propagation_stopped,
        }
    };
    // `DispatchEvent` is `#[non_exhaustive]` (cross-crate boundary —
    // the session crate owns it), so direct struct literal is
    // rejected.  `new_untrusted` sets `is_trusted = false` plus
    // `EventPayload::None` + `EventPhase::None`; we override the
    // user-facing invariants below. The other endpoint is an input to
    // path construction, independent of the JS-visible property.
    let related =
        related_target_bits.and_then(|(current, _)| elidex_ecs::Entity::from_bits(current));
    let mut local = DispatchEvent::new_untrusted(event_type_str, target_entity);
    local.bubbles = bubbles;
    local.cancelable = cancelable;
    local.composed = composed;
    local.flags = initial_flags;

    // Freeze the path before callbacks. Each invocation reads its own listeners.
    let active = ctx.host().active_document();
    let (path, targets) = {
        let dom = ctx.host().dom();
        let path = build_propagation_path(dom, &local, active, related);
        let targets = final_targets(dom, &path, bubbles);
        (path, targets)
    };
    // DOM §2.9 step 6 may leave the path empty. In that case no
    // invocation assigns a target, but the flags still need cleanup.
    if path.is_empty() {
        return Ok(ctx.vm.finish_node_dispatch(event_id, None));
    }
    local.composed_path = path.iter().map(|item| item.invocation).collect();

    // ---- D. Seed the user event's `composed_path` internal slot ----
    // Keep the wrapper list private across calls to composedPath().
    let saved_target_wrapper_id = ctx.vm.create_element_wrapper(target_entity);
    {
        // Guard `saved_target_wrapper_id` across wrapper allocations
        // for the composed-path entries; it's already rooted via
        // `wrapper_cache`, so this is belt-and-braces in case GC
        // trims the cache between allocations.
        let mut g = ctx
            .vm
            .push_temp_root(JsValue::Object(saved_target_wrapper_id));
        g.seed_composed_path(event_id, &local.composed_path);
        drop(g);
    }

    // ---- E. Seed `target` slot to the original target wrapper ----
    set_event_slot_raw(
        ctx.vm,
        event_id,
        EVENT_SLOT_TARGET,
        JsValue::Object(saved_target_wrapper_id),
    );

    // Step E seeded the slot. Only crossing a target boundary needs another write.
    let state = NodeState {
        local,
        saved: target_entity,
        written: target_entity,
    };
    run_phases(
        &mut VmDriver {
            ctx,
            event_id,
            state,
        },
        &path,
        bubbles,
    );

    Ok(ctx.vm.finish_node_dispatch(event_id, targets))
}

impl super::super::VmInner {
    /// DOM §2.9 dispatch cleanup, shared by script and UA events.
    pub(crate) fn finish_node_dispatch(
        &mut self,
        event_id: ObjectId,
        targets: Option<FinalTargets>,
    ) -> bool {
        if let Some(targets) = targets {
            let value = targets.target.map_or(JsValue::Null, |node| {
                JsValue::Object(self.create_element_wrapper(node))
            });
            set_event_slot_raw(self, event_id, EVENT_SLOT_TARGET, value);
            self.set_event_related_target(event_id, targets.related_target);
        }
        set_event_slot_raw(self, event_id, EVENT_SLOT_CURRENT_TARGET, JsValue::Null);
        set_event_slot_raw(self, event_id, EVENT_SLOT_EVENT_PHASE, JsValue::Number(0.0));
        let ObjectKind::Event {
            propagation_stopped,
            immediate_propagation_stopped,
            composed_path,
            default_prevented,
            ..
        } = &mut self.get_object_mut(event_id).kind
        else {
            unreachable!("dispatch requires an Event");
        };
        *propagation_stopped = false;
        *immediate_propagation_stopped = false;
        *composed_path = None;
        !*default_prevented
    }

    fn set_event_current(&mut self, id: ObjectId, current: ObjectId, phase: EventPhase) {
        set_event_slot_raw(
            self,
            id,
            EVENT_SLOT_CURRENT_TARGET,
            JsValue::Object(current),
        );
        set_event_slot_raw(
            self,
            id,
            EVENT_SLOT_EVENT_PHASE,
            JsValue::Number(f64::from(phase as u8)),
        );
    }

    pub(crate) fn update_ua_event(
        &mut self,
        id: ObjectId,
        event: &DispatchEvent,
        target: ObjectId,
        current: ObjectId,
        passive: bool,
    ) {
        set_event_slot_raw(self, id, EVENT_SLOT_TARGET, JsValue::Object(target));
        self.set_event_current(id, current, event.phase);
        if let elidex_plugin::EventPayload::Focus(focus) = &event.payload {
            self.set_event_related_target(
                id,
                focus.related_target.and_then(elidex_ecs::Entity::from_bits),
            );
        }
        set_event_passive(self, id, passive);
    }

    pub(crate) fn read_event_flags(&self, id: ObjectId, event: &mut DispatchEvent) {
        sync_flags_from_event(self, id, event);
    }

    pub(crate) fn leave_ua_listener(&mut self, id: ObjectId, event: &mut DispatchEvent) {
        set_event_passive(self, id, false);
        sync_flags_from_event(self, id, event);
    }
}

/// Both kinds of VM targets use the same callable and event representation.
pub(super) struct VmDriver<'a, 'vm, S> {
    pub(super) ctx: &'a mut NativeContext<'vm>,
    pub(super) event_id: ObjectId,
    pub(super) state: S,
}

struct NodeState {
    local: DispatchEvent,
    saved: elidex_ecs::Entity,
    written: elidex_ecs::Entity,
}

impl<S> VmDriver<'_, '_, S> {
    pub(super) fn set_current(&mut self, current: ObjectId, phase: EventPhase) {
        self.ctx.vm.set_event_current(self.event_id, current, phase);
    }
}

impl PhaseDriver<EventPathItem> for VmDriver<'_, '_, NodeState> {
    const CHECKPOINT: Checkpoint = Checkpoint::AfterPrune;

    fn halted(&self) -> bool {
        let flags = self.state.local.flags;
        flags.propagation_stopped || flags.immediate_propagation_stopped
    }

    fn at_target(item: EventPathItem, _: bool) -> bool {
        item.at_target
    }

    fn snapshot(&mut self, item: EventPathItem, capture: bool) -> Vec<ListenerPlanEntry> {
        DispatchTarget::Node(item.invocation)
            .with_listeners(self.ctx, |listeners| {
                listeners.snapshot_listeners(&self.state.local.event_type, capture)
            })
            .unwrap_or_default()
    }

    fn enter(&mut self, item: EventPathItem, phase: EventPhase) -> Self::Target {
        let state = &mut self.state;
        item.apply(&mut state.local, state.saved);
        if let Some(related) = item.related_target {
            self.ctx
                .vm
                .set_event_related_target(self.event_id, Some(related));
        }
        state.local.phase = phase;
        if state.written != state.local.target {
            let wrapper = self.ctx.vm.create_element_wrapper(state.local.target);
            set_event_slot_raw(
                self.ctx.vm,
                self.event_id,
                EVENT_SLOT_TARGET,
                JsValue::Object(wrapper),
            );
            state.written = state.local.target;
        }
        let current = self.ctx.vm.create_element_wrapper(item.invocation);
        self.set_current(current, phase);
        (DispatchTarget::Node(item.invocation), current)
    }

    fn leave(&mut self) {
        sync_flags_from_event(self.ctx.vm, self.event_id, &mut self.state.local);
    }
}

/// Read whether `stopImmediatePropagation()` has been called on
/// `event_id` (the per-listener break condition in the shared inner
/// invoke).
fn event_immediate_stopped(vm: &super::super::VmInner, event_id: ObjectId) -> bool {
    matches!(
        vm.get_object(event_id).kind,
        ObjectKind::Event {
            immediate_propagation_stopped: true,
            ..
        }
    )
}

/// Set the event's `in passive listener flag` (`ObjectKind::Event.passive`
/// internal slot) around a listener call (WHATWG DOM §2.9 inner invoke:
/// passive is a per-listener bit, toggled onto the reused event object).
fn set_event_passive(vm: &mut super::super::VmInner, event_id: ObjectId, value: bool) {
    if let ObjectKind::Event { passive, .. } = &mut vm.get_object_mut(event_id).kind {
        *passive = value;
    }
}

/// Mirror the event object's dispatch flags into the Node walker's
/// `local` state so the per-entity / per-phase propagation gates respond
/// to listener mutations.  The event object is the source of truth; this
/// keeps the legacy `DispatchEvent`-typed gates (only used for the Node
/// DOM-tree / shadow path) in sync after the shared inner invoke runs.
fn sync_flags_from_event(
    vm: &super::super::VmInner,
    event_id: ObjectId,
    local: &mut DispatchEvent,
) {
    if let ObjectKind::Event {
        default_prevented,
        propagation_stopped,
        immediate_propagation_stopped,
        ..
    } = vm.get_object(event_id).kind
    {
        local.flags.default_prevented = default_prevented;
        local.flags.propagation_stopped = propagation_stopped;
        local.flags.immediate_propagation_stopped = immediate_propagation_stopped;
    }
}

impl<S> ListenerDriver for VmDriver<'_, '_, S> {
    type Target = (DispatchTarget, ObjectId);
    type Callable = ObjectId;

    fn immediate_stopped(&self) -> bool {
        event_immediate_stopped(self.ctx.vm, self.event_id)
    }

    fn remove_once(&mut self, (home, _): Self::Target, id: ListenerId) {
        home.remove_listener_entry(self.ctx, id);
    }

    fn resolve(
        &mut self,
        (home, _): Self::Target,
        entry: &ListenerPlanEntry,
    ) -> Result<Option<ObjectId>, ScriptFailure> {
        home.resolve_callable(self.ctx, entry).map_err(|error| {
            self.ctx.vm.report_exception("JS Listener Error", &error);
            ScriptFailure
        })
    }

    fn set_passive(&mut self, passive: bool) {
        set_event_passive(self.ctx.vm, self.event_id, passive);
    }

    fn call(
        &mut self,
        (_, current): Self::Target,
        _: &ListenerPlanEntry,
        callable: ObjectId,
    ) -> Result<(), ScriptFailure> {
        self.ctx
            .vm
            .invoke_callback(
                callable,
                JsValue::Object(current),
                &[JsValue::Object(self.event_id)],
            )
            .map(|_| ())
            .map_err(|error| {
                self.ctx.vm.report_exception("JS Listener Error", &error);
                ScriptFailure
            })
    }

    fn prune(&mut self, id: ListenerId) {
        self.ctx.vm.remove_listener_and_prune_back_ref(id);
    }

    fn checkpoint(&mut self) {
        self.ctx.vm.drain_microtasks();
    }
}

/// Construct a plain `Event` with the given `type` / `bubbles` /
/// `cancelable` flags and dispatch it on `target_entity`.  Returns
/// `true` when the dispatch was cancelled (default-prevented).
///
/// Shared helper for UA-initiated synthetic Event dispatch:
/// `form.reset()` fires `reset` (bubbles=true, cancelable=true),
/// `checkValidity()` fires `invalid` (bubbles=false,
/// cancelable=true).  Lifecycle bracket matches
/// `super::pending_tasks::deliver_post_message`: alloc the
/// Event, install core-9 own-data slots immediately so a GC
/// triggered by the slot install cannot collect the freshly-
/// returned id, register in `dispatched_events` for the dispatch
/// window, walk via [`dispatch_script_event`], unregister.
pub(super) fn dispatch_simple_event(
    ctx: &mut NativeContext<'_>,
    target_entity: elidex_ecs::Entity,
    type_sid: super::super::value::StringId,
    bubbles: bool,
    cancelable: bool,
) -> Result<bool, VmError> {
    use super::super::value::PropertyValue;

    let event_proto = ctx.vm.event_prototype;
    let target_wrapper = ctx.vm.create_element_wrapper(target_entity);
    let core_shape = ctx
        .vm
        .precomputed_event_shapes
        .as_ref()
        .expect("precomputed_event_shapes built during VM init")
        .core;

    let event_id = ctx.vm.alloc_object(super::super::value::Object {
        kind: ObjectKind::Event {
            default_prevented: false,
            propagation_stopped: false,
            immediate_propagation_stopped: false,
            cancelable,
            passive: false,
            type_sid,
            bubbles,
            composed: false,
            composed_path: None,
            related_target_bits: None,
        },
        storage: super::super::value::PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: event_proto,
        extensible: true,
    });

    // GC safety — root `event_id` *immediately* after allocation
    // by inserting into `dispatched_events`, which `gc/roots.rs`
    // step (j.4) now treats as a real GC root.  This covers both
    // the slot-install phase and any transitive allocation inside
    // `dispatch_script_event` (composedPath wrappers, listener-
    // fired user code, etc.) without the borrow gymnastics needed
    // to thread a `push_temp_root` guard across the dispatch call.
    //
    // Panic safety — the workspace forbids `unsafe` (`-D
    // unsafe-code`), so an RAII guard holding a `*mut VmInner` is
    // not viable, and a safe guard cannot re-borrow `vm` while
    // `dispatch_script_event` holds the active mutable borrow via
    // `NativeContext`.  Instead, the matching `.remove` below
    // runs on the normal-return path.
    //
    // Earlier R22/R24 comments described the
    // `gc/prune.rs` (`prune_side_stores`) sweep-tail block as defensive cleanup
    // if a Rust panic skipped the `.remove`, but that framing was
    // incorrect: `dispatched_events` is now itself a GC root
    // (`gc/roots.rs:215`), so a leaked id keeps its underlying
    // `Event` marked, the sweep-tail `retain(bit_get(...))` keeps
    // the entry, and the leak is permanent. A listener throw sets a flag;
    // VM errors return as Err. Both paths reach cleanup without unwinding.
    // See #11-html-report-an-exception.
    // Do not rely on the sweep-tail to recover from a
    // missed `.remove`; if a future change introduces a real
    // panic path here, refactor around `RefCell<HashSet>` /
    // `catch_unwind` first.
    ctx.vm.dispatched_events.insert(event_id);

    let timestamp_ms = ctx.vm.start_instant.elapsed().as_secs_f64() * 1000.0;
    // Core-9 slot order per `event_shapes.rs::CORE_KEY_COUNT`:
    // type / bubbles / cancelable / eventPhase / target /
    // currentTarget / timeStamp / composed / isTrusted.
    // `defaultPrevented` is NOT a core-9 slot — it lives on
    // `ObjectKind::Event.default_prevented` and is exposed via
    // a prototype accessor, not as an own property.
    let slots: Vec<PropertyValue> = vec![
        PropertyValue::Data(JsValue::String(type_sid)), // type
        PropertyValue::Data(JsValue::Boolean(bubbles)), // bubbles
        PropertyValue::Data(JsValue::Boolean(cancelable)), // cancelable
        PropertyValue::Data(JsValue::Number(0.0)),      // eventPhase
        PropertyValue::Data(JsValue::Object(target_wrapper)), // target
        PropertyValue::Data(JsValue::Object(target_wrapper)), // currentTarget
        PropertyValue::Data(JsValue::Number(timestamp_ms)), // timeStamp
        PropertyValue::Data(JsValue::Boolean(false)),   // composed
        PropertyValue::Data(JsValue::Boolean(true)), // isTrusted (UA-fired synthetic events: reset / invalid)
    ];
    ctx.vm
        .define_with_precomputed_shape(event_id, core_shape, slots);

    let result = dispatch_script_event(ctx, event_id, target_entity);
    ctx.vm.dispatched_events.remove(&event_id);

    // `dispatch_script_event` returns `Ok(!default_prevented)` so
    // Ok(false) means cancellation. Propagate infrastructure errors to the
    // caller. A listener exception is handled inside the walk.
    // See #11-html-report-an-exception.
    result.map(|not_default_prevented| !not_default_prevented)
}

/// Dispatch a `toggle` ToggleEvent at `target_entity`, mirroring the
/// hand-rolled allocation pattern of [`dispatch_simple_event`] but
/// extending the slot Vec with the two ToggleEvent-specific payload
/// values (`newState`, `oldState`).
///
/// HTML §4.11.1 queues a toggle event task when the open attribute is added
/// or removed, including when group exclusivity closes another details element.
/// The VM dispatches directly from the setter (#11-details-toggle-task-scheduling).
///
/// Per spec the `toggle` event is `bubbles=false`, `cancelable=false`.
/// `is_trusted=true` since this is a UA-fired event (the setter is
/// the spec-mandated dispatch site, not a script-side `dispatchEvent`).
///
/// Returns `Ok(true)` when the event was cancelled (bubbles=false +
/// cancelable=false, so always returns `Ok(false)` in practice — but
/// the same contract is preserved for caller symmetry).  `Err` is
/// only returned for VM-level failures.
///
/// No `EventPayload::Toggle` variant is added to elidex-plugin — the
/// dispatch path here is fully VM-side, so the engine-indep
/// `EventPayload` enum stays untouched.
///
/// Parameter order is `(old_state, new_state)` to read naturally at
/// call sites ("closed → open" / "open → closed").  The internal slot
/// order is `(newState, oldState)` per Chrome DevTools enumeration
/// and the `toggle_event` shape transition.  Bindings below mirror
/// the SIGNATURE order on the lines that ToString-intern the values
/// so a reader following the parameter list down the function body
/// doesn't transpose them; the slot-population order is then made
/// explicit at the slot-Vec construction site.
pub(super) fn dispatch_toggle_event(
    ctx: &mut NativeContext<'_>,
    target_entity: elidex_ecs::Entity,
    old_state: &str,
    new_state: &str,
) -> Result<bool, VmError> {
    use super::super::value::PropertyValue;

    let toggle_type_sid = ctx.vm.well_known.toggle;
    // ToggleEvent.prototype is the brand for UA-fired toggles —
    // matches the §C-7 UA-brand fix surface.  Falls back to
    // `Event.prototype` if (somehow) the registration order changed
    // and `toggle_event_prototype` is `None`.
    let toggle_proto = ctx.vm.toggle_event_prototype.or(ctx.vm.event_prototype);
    let target_wrapper = ctx.vm.create_element_wrapper(target_entity);
    let toggle_shape = ctx
        .vm
        .precomputed_event_shapes
        .as_ref()
        .expect("precomputed_event_shapes built during VM init")
        .toggle_event;

    let event_id = ctx.vm.alloc_object(super::super::value::Object {
        kind: ObjectKind::Event {
            default_prevented: false,
            propagation_stopped: false,
            immediate_propagation_stopped: false,
            cancelable: false,
            passive: false,
            type_sid: toggle_type_sid,
            bubbles: false,
            composed: false,
            composed_path: None,
            related_target_bits: None,
        },
        storage: super::super::value::PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: toggle_proto,
        extensible: true,
    });
    // Same GC-rooting strategy as `dispatch_simple_event`: insert into
    // `dispatched_events` so the walker treats `event_id` as a strong
    // root for the duration of the dispatch + remove on the
    // normal-return path.
    ctx.vm.dispatched_events.insert(event_id);

    let timestamp_ms = ctx.vm.start_instant.elapsed().as_secs_f64() * 1000.0;
    // Intern order matches the function signature
    // (`old_state, new_state`) — slot-population order below
    // independently rearranges to `(newState, oldState)` per shape.
    let old_state_sid = ctx.vm.strings.intern(old_state);
    let new_state_sid = ctx.vm.strings.intern(new_state);
    // Slot order: 9 core values then 2 toggle-payload values.
    // Toggle slots match the `toggle_event` shape transition:
    // newState then oldState (matches Chrome DevTools enumeration).
    let slots: Vec<PropertyValue> = vec![
        PropertyValue::Data(JsValue::String(toggle_type_sid)), // type
        PropertyValue::Data(JsValue::Boolean(false)),          // bubbles
        PropertyValue::Data(JsValue::Boolean(false)),          // cancelable
        PropertyValue::Data(JsValue::Number(0.0)),             // eventPhase
        PropertyValue::Data(JsValue::Object(target_wrapper)),  // target
        PropertyValue::Data(JsValue::Object(target_wrapper)),  // currentTarget
        PropertyValue::Data(JsValue::Number(timestamp_ms)),    // timeStamp
        PropertyValue::Data(JsValue::Boolean(false)),          // composed
        PropertyValue::Data(JsValue::Boolean(true)),           // isTrusted (UA-fired)
        PropertyValue::Data(JsValue::String(new_state_sid)),   // newState
        PropertyValue::Data(JsValue::String(old_state_sid)),   // oldState
    ];
    ctx.vm
        .define_with_precomputed_shape(event_id, toggle_shape, slots);

    let result = dispatch_script_event(ctx, event_id, target_entity);
    ctx.vm.dispatched_events.remove(&event_id);

    result.map(|not_default_prevented| !not_default_prevented)
}

/// Dispatch a `submit` `SubmitEvent` at `target_entity` (the `<form>`)
/// from the UA — used by `form.requestSubmit(submitter?)` per WHATWG
/// HTML §4.10.22.3 step 5.6.
///
/// Per spec the `submit` event is `bubbles=true`, `cancelable=true`
/// (a listener calling `preventDefault()` cancels the submission and
/// the subsequent `formdata` event MUST NOT fire).  `is_trusted=true`
/// since this is a UA-fired dispatch from the spec algorithm, not a
/// script-side `dispatchEvent` call.
///
/// Returns `Ok(true)` when the event was cancelled by a listener
/// (default prevented) and `Ok(false)` otherwise. Infrastructure errors
/// propagate to the caller. Listener exceptions stay inside the walk.
/// See #11-html-report-an-exception.
pub(super) fn dispatch_submit_event(
    ctx: &mut NativeContext<'_>,
    target_entity: elidex_ecs::Entity,
    submitter: JsValue,
) -> Result<bool, VmError> {
    use super::super::value::PropertyValue;

    let submit_type_sid = ctx.vm.well_known.submit_event;
    let submit_proto = ctx.vm.submit_event_prototype.or(ctx.vm.event_prototype);
    let target_wrapper = ctx.vm.create_element_wrapper(target_entity);
    let submit_shape = ctx
        .vm
        .precomputed_event_shapes
        .as_ref()
        .expect("precomputed_event_shapes built during VM init")
        .submit_event;

    // Root `submitter` BEFORE the event-object `alloc_object` below
    // — if `submitter` is a GC-tracked Object the alloc could
    // trigger GC and collect it before the slot Vec carries the
    // reference.  `target_wrapper` (above) was looked up via
    // `create_element_wrapper`'s entity-keyed cache; on cache miss
    // it allocates, but the dom-wrapper map keeps the wrapper alive
    // by entity, so it does not need temp-rooting here.  Mirrors
    // the SubmitEvent constructor's push_temp_root precedent in
    // `events_misc.rs::native_submit_event_constructor`.
    let mut g = ctx.vm.push_temp_root(submitter);

    let event_id = g.alloc_object(super::super::value::Object {
        kind: ObjectKind::Event {
            default_prevented: false,
            propagation_stopped: false,
            immediate_propagation_stopped: false,
            cancelable: true,
            passive: false,
            type_sid: submit_type_sid,
            bubbles: true,
            composed: false,
            composed_path: None,
            related_target_bits: None,
        },
        storage: super::super::value::PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: submit_proto,
        extensible: true,
    });
    g.dispatched_events.insert(event_id);

    let timestamp_ms = g.start_instant.elapsed().as_secs_f64() * 1000.0;
    // Core-9 slot order + 1 SubmitEvent payload slot (`submitter`).
    let slots: Vec<PropertyValue> = vec![
        PropertyValue::Data(JsValue::String(submit_type_sid)), // type
        PropertyValue::Data(JsValue::Boolean(true)),           // bubbles
        PropertyValue::Data(JsValue::Boolean(true)),           // cancelable
        PropertyValue::Data(JsValue::Number(0.0)),             // eventPhase
        PropertyValue::Data(JsValue::Object(target_wrapper)),  // target
        PropertyValue::Data(JsValue::Object(target_wrapper)),  // currentTarget
        PropertyValue::Data(JsValue::Number(timestamp_ms)),    // timeStamp
        PropertyValue::Data(JsValue::Boolean(false)),          // composed
        PropertyValue::Data(JsValue::Boolean(true)),           // isTrusted (UA-fired)
        PropertyValue::Data(submitter),                        // submitter
    ];
    g.define_with_precomputed_shape(event_id, submit_shape, slots);
    drop(g);

    let result = dispatch_script_event(ctx, event_id, target_entity);
    ctx.vm.dispatched_events.remove(&event_id);

    result.map(|not_default_prevented| !not_default_prevented)
}

/// Dispatch the `formdata` event during entry-list construction (HTML
/// §4.10.22.4 step 7). For `requestSubmit()`, §4.10.22.3 steps 5.8–5.9
/// require an uncanceled `submit` and a form that can still navigate.
/// The caller checks only cancellation (`#11-form-navigation`).
///
/// Per spec the `formdata` event is `bubbles=true`, `cancelable=false`
/// (listeners receive a chance to mutate the carried `FormData` but
/// cannot abort the dispatch).  `is_trusted=true` since this is a
/// UA-fired dispatch.
///
/// Returns `Ok(false)` in practice (cancelable=false), but preserves
/// the `Result<bool, VmError>` signature for caller symmetry with
/// [`dispatch_submit_event`] and the other UA-dispatch helpers.
pub(super) fn dispatch_formdata_event(
    ctx: &mut NativeContext<'_>,
    target_entity: elidex_ecs::Entity,
    form_data_id: super::super::value::ObjectId,
) -> Result<bool, VmError> {
    use super::super::value::PropertyValue;

    let formdata_type_sid = ctx.vm.well_known.formdata_event;
    let formdata_proto = ctx.vm.formdata_event_prototype.or(ctx.vm.event_prototype);
    let target_wrapper = ctx.vm.create_element_wrapper(target_entity);
    let formdata_shape = ctx
        .vm
        .precomputed_event_shapes
        .as_ref()
        .expect("precomputed_event_shapes built during VM init")
        .formdata_event;

    // Root `form_data_id` BEFORE the event-object `alloc_object`
    // below — see [`dispatch_submit_event`] for the rooting-order
    // rationale (slot Vec is the only owner of the FormData
    // reference between alloc and define).
    let form_data_val = JsValue::Object(form_data_id);
    let mut g = ctx.vm.push_temp_root(form_data_val);

    let event_id = g.alloc_object(super::super::value::Object {
        kind: ObjectKind::Event {
            default_prevented: false,
            propagation_stopped: false,
            immediate_propagation_stopped: false,
            cancelable: false,
            passive: false,
            type_sid: formdata_type_sid,
            bubbles: true,
            composed: false,
            composed_path: None,
            related_target_bits: None,
        },
        storage: super::super::value::PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: formdata_proto,
        extensible: true,
    });
    g.dispatched_events.insert(event_id);

    let timestamp_ms = g.start_instant.elapsed().as_secs_f64() * 1000.0;
    // Core-9 slot order + 1 FormDataEvent payload slot (`formData`).
    let slots: Vec<PropertyValue> = vec![
        PropertyValue::Data(JsValue::String(formdata_type_sid)), // type
        PropertyValue::Data(JsValue::Boolean(true)),             // bubbles
        PropertyValue::Data(JsValue::Boolean(false)),            // cancelable
        PropertyValue::Data(JsValue::Number(0.0)),               // eventPhase
        PropertyValue::Data(JsValue::Object(target_wrapper)),    // target
        PropertyValue::Data(JsValue::Object(target_wrapper)),    // currentTarget
        PropertyValue::Data(JsValue::Number(timestamp_ms)),      // timeStamp
        PropertyValue::Data(JsValue::Boolean(false)),            // composed
        PropertyValue::Data(JsValue::Boolean(true)),             // isTrusted (UA-fired)
        PropertyValue::Data(form_data_val),                      // formData
    ];
    g.define_with_precomputed_shape(event_id, formdata_shape, slots);
    drop(g);

    let result = dispatch_script_event(ctx, event_id, target_entity);
    ctx.vm.dispatched_events.remove(&event_id);

    result.map(|not_default_prevented| !not_default_prevented)
}
