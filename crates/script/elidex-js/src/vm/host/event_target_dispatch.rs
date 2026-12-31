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

use crate::vm::event_state::EventInterface;
use elidex_plugin::{EventPayload, EventPhase};
use elidex_script_session::event_dispatch::phases::{run_phases, ListenerDriver, PhaseDriver};
use elidex_script_session::event_dispatch::{
    build_propagation_path, final_targets, DispatchEvent, DispatchFlags, EventPathItem,
    FinalTargets, ListenerPlanEntry, RelatedEndpoint,
};
use elidex_script_session::{ListenerId, ScriptFailure};

use super::super::event_state::RelatedTarget;
use super::super::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};
use super::dispatch_target::DispatchTarget;
use super::events::EventInit;

/// Inner dispatch walker — assumed preconditions (caller-validated):
/// - `event_id` names a fully initialized `ObjectKind::Event`.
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
    dispatch_node_event(ctx, event_id, target_entity, false)
}

fn dispatch_node_event(
    ctx: &mut NativeContext<'_>,
    event_id: ObjectId,
    target_entity: elidex_ecs::Entity,
    legacy_target_override: bool,
) -> Result<bool, VmError> {
    // ---- A. Extract the event's invariant attributes ----
    // DOM §2.9 reads the internal attributes even under page shadows.
    let ObjectKind::Event {
        type_sid,
        bubbles,
        cancelable,
        composed,
        ref state,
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
    let related = match state.related {
        RelatedTarget::Absent => None,
        RelatedTarget::Node(node, _) => Some(RelatedEndpoint::Node(node)),
        RelatedTarget::Other(_) => Some(RelatedEndpoint::Opaque),
    };
    let mut local = DispatchEvent::new_untrusted(event_type_str, target_entity);
    local.legacy_target_override = legacy_target_override;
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
    local.set_path(&path);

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
        g.seed_composed_path(event_id, &local);
        drop(g);
    }

    // ---- E. Seed `target` slot to the original target wrapper ----
    ctx.vm
        .set_dispatch_target(event_id, Some(saved_target_wrapper_id));

    // Step E seeded the slot. Only crossing a target boundary needs another write.
    let state = NodeState {
        local,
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
            let target = targets.target.map(|node| self.create_element_wrapper(node));
            self.set_dispatch_target(event_id, target);
            if targets.clear_targets {
                self.set_event_related_target(event_id, None);
            } else if let Some(RelatedEndpoint::Node(node)) = targets.related_target {
                self.set_event_related_target(event_id, Some(node));
            }
        }
        self.finish_dispatch(event_id)
    }

    pub(crate) fn update_ua_event(
        &mut self,
        id: ObjectId,
        event: &DispatchEvent,
        target: ObjectId,
        current: ObjectId,
        passive: bool,
    ) {
        self.set_dispatch_target(id, Some(target));
        self.enter_invocation(id, current, event.phase);
        if let elidex_plugin::EventPayload::Focus(focus) = &event.payload {
            self.set_event_related_target(
                id,
                focus.related_target.and_then(elidex_ecs::Entity::from_bits),
            );
        }
        set_event_passive(self, id, passive);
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
    written: elidex_ecs::Entity,
}

impl<S> VmDriver<'_, '_, S> {
    pub(super) fn set_current(&mut self, current: ObjectId, phase: EventPhase) {
        self.ctx.vm.enter_invocation(self.event_id, current, phase);
    }
}

impl PhaseDriver<EventPathItem> for VmDriver<'_, '_, NodeState> {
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
        item.apply(&mut state.local);
        if let Some(RelatedEndpoint::Node(related)) = item.related_target {
            self.ctx
                .vm
                .set_event_related_target(self.event_id, Some(related));
        }
        state.local.phase = phase;
        if state.written != state.local.target {
            let wrapper = self.ctx.vm.create_element_wrapper(state.local.target);
            self.ctx
                .vm
                .set_dispatch_target(self.event_id, Some(wrapper));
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
///
/// The `returnValue` of a `beforeunload` event by the user agent goes to the payload, where
/// *steps to fire beforeunload* (HTML §7.4.2.4) reads it when the event object is gone. A
/// lone surrogate is replaced, so a string that is not empty stays not empty.
fn sync_flags_from_event(
    vm: &super::super::VmInner,
    event_id: ObjectId,
    local: &mut DispatchEvent,
) {
    if let ObjectKind::Event {
        default_prevented,
        propagation_stopped,
        immediate_propagation_stopped,
        ref state,
        ..
    } = vm.get_object(event_id).kind
    {
        local.flags.default_prevented = default_prevented;
        local.flags.propagation_stopped = propagation_stopped;
        local.flags.immediate_propagation_stopped = immediate_propagation_stopped;
        if let EventPayload::BeforeUnload { return_value } = &mut local.payload {
            if let EventInterface::BeforeUnload(value) = state.interface {
                *return_value = vm.strings.get_utf8(value);
            }
        }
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
        entry: &ListenerPlanEntry,
        callable: ObjectId,
    ) -> Result<(), ScriptFailure> {
        // DOM §2.9 inner invoke 2.5 removes a once entry before 2.13.
        // Keep its detached callback through microtasks and error reporting
        // until the driver can prune the ListenerId without running script.
        let mut guard;
        let vm = if entry.once {
            guard = self.ctx.vm.push_temp_root(JsValue::Object(callable));
            &mut *guard
        } else {
            &mut *self.ctx.vm
        };
        let result = vm.call_event_listener(callable, current, self.event_id, entry.is_handler);
        result.map_err(|error| {
            vm.report_exception("JS Listener Error", &error);
            ScriptFailure
        })
    }

    fn prune(&mut self, id: ListenerId) {
        self.ctx.vm.remove_listener_and_prune_back_ref(id);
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
/// Event via the shared UA factory, register it for the dispatch
/// window, walk via [`dispatch_script_event`], unregister.
pub(super) fn dispatch_simple_event(
    ctx: &mut NativeContext<'_>,
    target_entity: elidex_ecs::Entity,
    type_sid: super::super::value::StringId,
    bubbles: bool,
    cancelable: bool,
) -> Result<bool, VmError> {
    let interface = EventInterface::Event;
    let payload = crate::vm::event_state::EventData::None;
    let event_id = ctx.vm.ua_event(
        type_sid,
        EventInit {
            bubbles,
            cancelable,
            composed: false,
        },
        interface,
        payload,
    );
    dispatch_ua_event(ctx, event_id, target_entity)
}

/// Root the event throughout the walk. UA callers ask whether the event
/// was canceled, the inverse of the public dispatchEvent result.
fn dispatch_ua_event(
    ctx: &mut NativeContext<'_>,
    event_id: ObjectId,
    target_entity: elidex_ecs::Entity,
) -> Result<bool, VmError> {
    dispatch_trusted(ctx, event_id, target_entity, false)
}

/// HTML §13.2.7 step 11. Both events target Window with legacy target
/// override. Only pageshow is a bubbling, cancelable PageTransitionEvent.
pub(super) fn dispatch_window_load_event(
    ctx: &mut NativeContext<'_>,
    window: elidex_ecs::Entity,
    pageshow: bool,
) {
    use crate::vm::event_state::EventData;
    let (name, interface, data) = if pageshow {
        (
            "pageshow",
            EventInterface::PageTransition,
            EventData::PageTransition(elidex_plugin::PageTransitionEventInit { persisted: false }),
        )
    } else {
        ("load", EventInterface::Event, EventData::None)
    };
    let sid = ctx.vm.strings.intern(name);
    let id = ctx.vm.ua_event(
        sid,
        EventInit {
            bubbles: pageshow,
            cancelable: pageshow,
            composed: false,
        },
        interface,
        data,
    );
    let _ = dispatch_trusted(ctx, id, window, true);
}

fn dispatch_trusted(
    ctx: &mut NativeContext<'_>,
    event_id: ObjectId,
    target_entity: elidex_ecs::Entity,
    legacy: bool,
) -> Result<bool, VmError> {
    ctx.vm.dispatched_events.insert(event_id);
    let result = dispatch_node_event(ctx, event_id, target_entity, legacy);
    ctx.vm.dispatched_events.remove(&event_id);
    result.map(|not_prevented| !not_prevented)
}

/// Dispatch a trusted ToggleEvent at the details element.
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
/// Keep the old and new states in transition order.
pub(super) fn dispatch_toggle_event(
    ctx: &mut NativeContext<'_>,
    target_entity: elidex_ecs::Entity,
    old_state: &str,
    new_state: &str,
) -> Result<bool, VmError> {
    let interface = EventInterface::Toggle;
    let payload = crate::vm::event_state::EventData::Toggle {
        old_state: ctx.vm.strings.intern(old_state),
        new_state: ctx.vm.strings.intern(new_state),
    };
    let event_id = ctx.vm.ua_event(
        ctx.vm.well_known.toggle,
        EventInit::default(),
        interface,
        payload,
    );
    dispatch_ua_event(ctx, event_id, target_entity)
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
    let interface = EventInterface::Submit;
    let payload = crate::vm::event_state::EventData::Submit(submitter);
    let event_id = ctx.vm.ua_event(
        ctx.vm.well_known.submit_event,
        EventInit {
            bubbles: true,
            cancelable: true,
            composed: false,
        },
        interface,
        payload,
    );
    dispatch_ua_event(ctx, event_id, target_entity)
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
    let interface = EventInterface::FormData;
    let payload = crate::vm::event_state::EventData::FormData(JsValue::Object(form_data_id));
    let event_id = ctx.vm.ua_event(
        ctx.vm.well_known.formdata_event,
        EventInit {
            bubbles: true,
            ..Default::default()
        },
        interface,
        payload,
    );
    dispatch_ua_event(ctx, event_id, target_entity)
}
