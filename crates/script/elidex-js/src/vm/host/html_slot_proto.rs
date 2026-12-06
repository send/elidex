//! `HTMLSlotElement.prototype` intrinsic (WHATWG HTML §4.12.4).
//!
//! Members:
//! - `name` accessor — reflects the `name` content attribute (string,
//!   default `""`).
//! - `assign(...nodes)` — record ordered manual input after converting every
//!   WebIDL Element-or-Text argument (HTML §4.12.4).
//! - `assignedNodes(options?)` — fresh arrays of stored direct assignment or
//!   live shallow expansion. Recursive flattening belongs to `#11-shadow-slot-flatten`.
//! - `assignedElements(options?)` — same as `assignedNodes` filtered to
//!   Element nodes.
//!
//! Inherits `HTMLElement.prototype`.  Identity for `<slot>` wrappers
//! reuses the generic element-wrapper identity backed by
//! `HostData::wrapper_cache` (no per-slot wrapper cache needed —
//! `create_element_wrapper` is already identity-stable per
//! `(entity, ComponentKind::Element)`).
//!
//! ## Deferred
//!
//! VM signal scheduling for native mutations belongs to
//! `#11-slotchange-signal-scheduling`. This binding schedules changes from
//! the synchronous manual assignment call.
//!
//! ## Layering
//!
//! Per CLAUDE.md "Layering mandate", marshalling-only.  Distribution
//! state lives in [`elidex_ecs::EcsDom::slot_assign`] /
//! [`elidex_ecs::EcsDom::assigned_nodes`]; this file only coerces JS
//! values and dispatches.

#![cfg(feature = "engine")]

use elidex_ecs::{Entity, NodeKind};

use super::super::shape;
use super::super::value::{JsValue, NativeContext, PropertyKey, VmError};
use super::super::VmInner;
use super::dom_bridge::{coerce_first_arg_to_string_id, invoke_dom_api, wrap_entities_as_array};

impl VmInner {
    /// Append `slot` to the signal-slots set and ensure the
    /// "notify mutation observers" microtask is queued (WHATWG DOM
    /// §4.2.2.5 + §4.3 step 1).  Deduplicated linear scan — the
    /// set is typically tiny (a handful of slots per microtask
    /// burst) so avoiding `HashSet` overhead pays off in the common
    /// case.  The microtask is coalesced via
    /// [`Self::mutation_observer_microtask_queued`]: the first signal
    /// of a tick enqueues a `Microtask::NotifyMutationObservers`;
    /// subsequent signals piggy-back on the same checkpoint without
    /// re-enqueuing.  Ordering with `Promise.then` reactions is
    /// preserved because the microtask lands in `microtask_queue`
    /// at signal time, NOT at drain-tail.
    pub(crate) fn signal_slot_change(&mut self, slot: Entity) {
        if !self.pending_slot_change_signals.contains(&slot) {
            self.pending_slot_change_signals.push_back(slot);
        }
        if !self.mutation_observer_microtask_queued {
            self.mutation_observer_microtask_queued = true;
            self.microtask_queue
                .push_back(super::super::natives_promise::Microtask::NotifyMutationObservers);
        }
    }

    /// Allocate `HTMLSlotElement.prototype` chained to
    /// `HTMLElement.prototype` and install the `name` accessor plus
    /// `assign` / `assignedNodes` / `assignedElements` methods.
    pub(in crate::vm) fn register_html_slot_prototype(&mut self) {
        let parent = self
            .html_element_prototype
            .expect("register_html_slot_prototype before register_html_element_prototype");
        let proto_id = self.alloc_html_subclass_prototype(parent);
        self.html_slot_prototype = Some(proto_id);

        let attrs = shape::PropertyAttrs::WEBIDL_RO_ACCESSOR;

        let name_sid = self.well_known.name;
        self.install_accessor_pair(
            proto_id,
            name_sid,
            slot_get_name,
            Some(slot_set_name),
            attrs,
        );

        let assign_sid = self.strings.intern("assign");
        self.install_native_method(
            proto_id,
            assign_sid,
            slot_assign,
            shape::PropertyAttrs::METHOD,
        );

        let assigned_nodes_sid = self.well_known.assigned_nodes;
        self.install_native_method(
            proto_id,
            assigned_nodes_sid,
            slot_assigned_nodes,
            shape::PropertyAttrs::METHOD,
        );

        let assigned_elements_sid = self.well_known.assigned_elements;
        self.install_native_method(
            proto_id,
            assigned_elements_sid,
            slot_assigned_elements,
            shape::PropertyAttrs::METHOD,
        );
    }
}

// -------------------------------------------------------------------------
// Brand check
// -------------------------------------------------------------------------

fn require_slot_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<Option<Entity>, VmError> {
    // Pre-throw for non-wrapper receivers (`{}` / primitives /
    // unrelated Object) so the WebIDL brand check fires before
    // falling into the unbound-wrapper silent-no-op branch.
    // `require_receiver`'s `Ok(None)` collapses non-wrapper AND
    // unbound-wrapper into one case; only the latter should silent-
    // no-op per the elidex unbound-receiver policy.
    if !super::event_target::this_is_node_wrapper(ctx.vm, this) {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'HTMLSlotElement': Illegal invocation"
        )));
    }
    let Some(entity) =
        super::event_target::require_receiver(ctx, this, "HTMLSlotElement", method, |k| {
            k == NodeKind::Element
        })?
    else {
        return Ok(None);
    };
    if !ctx.host().dom_shared().is_slot_element(entity) {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'HTMLSlotElement': Illegal invocation"
        )));
    }
    Ok(Some(entity))
}

// -------------------------------------------------------------------------
// `name` accessor (reflects the `name` content attribute)
// -------------------------------------------------------------------------

fn slot_get_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_slot_receiver(ctx, this, "name")? else {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    };
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    }
    let attr_sid = ctx.vm.well_known.name;
    invoke_dom_api(ctx, "getAttribute", entity, &[JsValue::String(attr_sid)]).map(|v| match v {
        JsValue::Null => JsValue::String(ctx.vm.well_known.empty),
        other => other,
    })
}

fn slot_set_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_slot_receiver(ctx, this, "name")? else {
        return Ok(JsValue::Undefined);
    };
    let value_sid = coerce_first_arg_to_string_id(ctx, args)?;
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Undefined);
    }
    let attr_sid = ctx.vm.well_known.name;
    invoke_dom_api(
        ctx,
        "setAttribute",
        entity,
        &[JsValue::String(attr_sid), JsValue::String(value_sid)],
    )
}

// -------------------------------------------------------------------------
// `assign(...nodes)` method
// -------------------------------------------------------------------------

/// Coerce a single JS argument to a host-tracked `Entity` of an
/// Element-or-Text node.  Returns `Err(TypeError)` per WebIDL union
/// semantics when the value isn't a host wrapper at all or its
/// `NodeKind` isn't `Element` / `Text` (HTML §4.2.2.5 step 1).
fn coerce_element_or_text(ctx: &NativeContext<'_>, value: JsValue) -> Result<Entity, VmError> {
    let entity = super::event_target::entity_from_this(ctx, value).ok_or_else(|| {
        VmError::type_error(
            "Failed to execute 'assign' on 'HTMLSlotElement': \
             argument is not of type (Element or Text)"
                .to_string(),
        )
    })?;
    // `entity_from_this` only confirmed HostObject wrapping; we still
    // need a Node-kind check, read from the entity's `NodeKind` (an
    // entity without one is not a Node).
    let host = ctx.vm.host_data.as_deref().expect(
        "coerce_element_or_text invoked after entity_from_this returned Some, \
         which requires host_data to be bound",
    );
    let kind = host.dom_shared().node_kind(entity).ok_or_else(|| {
        VmError::type_error(
            "Failed to execute 'assign' on 'HTMLSlotElement': \
             argument is not of type (Element or Text)"
                .to_string(),
        )
    })?;
    if !matches!(
        kind,
        NodeKind::Element | NodeKind::Text | NodeKind::CdataSection
    ) {
        return Err(VmError::type_error(
            "Failed to execute 'assign' on 'HTMLSlotElement': \
             argument is not of type (Element or Text)"
                .to_string(),
        ));
    }
    Ok(entity)
}

fn slot_assign(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(slot) = require_slot_receiver(ctx, this, "assign")? else {
        return Ok(JsValue::Undefined);
    };
    // Web IDL §3.2.25: convert each (Element or Text) before running assign.
    let mut nodes: Vec<Entity> = Vec::with_capacity(args.len());
    for &arg in args {
        nodes.push(coerce_element_or_text(ctx, arg)?);
    }
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Undefined);
    }
    // HTML §4.12.4 publishes before the binding signals the changed slots.
    let changed_slots = ctx
        .host()
        .with_session_and_dom(|session, dom| session.assign_slot(dom, slot, nodes))
        .map_err(|error| {
            let reason = match error {
                elidex_ecs::SlotAssignError::NotASlot => "Illegal invocation",
                elidex_ecs::SlotAssignError::InvalidNodeKind => {
                    "argument is not a slottable Element or Text"
                }
            };
            VmError::type_error(format!(
                "Failed to execute 'assign' on 'HTMLSlotElement': {reason}"
            ))
        })?;
    for changed in changed_slots {
        ctx.vm.signal_slot_change(changed);
    }
    Ok(JsValue::Undefined)
}

// -------------------------------------------------------------------------
// `assignedNodes(options?)` / `assignedElements(options?)`
// -------------------------------------------------------------------------

/// Parse the `flatten` option from an `AssignedNodesOptions`
/// dictionary.  Per WebIDL dictionary conversion (§3.2.18):
/// - missing / `undefined` / `null` → empty dict → `flatten=false`
/// - any other non-Object primitive (number / string / boolean / …)
///   → throw `TypeError`
/// - Object with no `flatten` key OR key value `undefined` → `false`
/// - Object with `flatten` key → `ToBoolean`-coerce per WebIDL
fn read_flatten_option(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    method: &str,
) -> Result<bool, VmError> {
    let Some(&first) = args.first() else {
        return Ok(false);
    };
    let opts_id = match first {
        JsValue::Undefined | JsValue::Null => return Ok(false),
        JsValue::Object(id) => id,
        _ => {
            return Err(VmError::type_error(format!(
                "Failed to execute '{method}' on 'HTMLSlotElement': \
                 argument 1 is not of type 'AssignedNodesOptions'"
            )));
        }
    };
    let key = PropertyKey::String(ctx.vm.well_known.flatten);
    let raw = ctx.vm.get_property_value(opts_id, key)?;
    if matches!(raw, JsValue::Undefined) {
        return Ok(false);
    }
    Ok(super::super::coerce::to_boolean(ctx.vm, raw))
}

fn slot_assigned_nodes(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(slot) = require_slot_receiver(ctx, this, "assignedNodes")? else {
        return Ok(JsValue::Object(ctx.vm.create_array_object(Vec::new())));
    };
    let flatten = read_flatten_option(ctx, args, "assignedNodes")?;
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Object(ctx.vm.create_array_object(Vec::new())));
    }
    let entities = ctx.host().dom().assigned_nodes_exclusive(slot, flatten);
    // `create_element_wrapper` dispatches on `NodeKind` internally,
    // so a Text entity here chains through `Text.prototype` — the
    // helper name is historical, not Element-only.
    Ok(wrap_entities_as_array(ctx.vm, &entities))
}

fn slot_assigned_elements(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(slot) = require_slot_receiver(ctx, this, "assignedElements")? else {
        return Ok(JsValue::Object(ctx.vm.create_array_object(Vec::new())));
    };
    let flatten = read_flatten_option(ctx, args, "assignedElements")?;
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Object(ctx.vm.create_array_object(Vec::new())));
    }
    let raw = ctx.host().dom().assigned_nodes_exclusive(slot, flatten);
    // Filter to Element entities BEFORE wrapper allocation to avoid
    // allocating wrappers for nodes that won't be returned.
    let dom = ctx.host().dom();
    let elements: Vec<Entity> = raw.into_iter().filter(|&e| dom.is_element(e)).collect();
    Ok(wrap_entities_as_array(ctx.vm, &elements))
}

// -------------------------------------------------------------------------
// slotchange dispatch (microtask checkpoint tail)
// -------------------------------------------------------------------------

/// Drain [`VmInner::pending_slot_change_signals`] and fire a
/// `slotchange` Event (bubbles=true, composed=false) at each slot.
///
/// Dispatched by the [`super::super::natives_promise::Microtask::NotifyMutationObservers`]
/// microtask variant — enqueued at signal time by
/// [`VmInner::signal_slot_change`] and coalesced per-tick via
/// [`VmInner::mutation_observer_microtask_queued`].  Drain pass
/// processes it FIFO with `Promise.then` reactions and
/// `queueMicrotask` callbacks, so a `Promise.then(cb)` registered
/// AFTER `slot.assign()` observes the post-slotchange state, while
/// one registered BEFORE the assign still fires first (WHATWG DOM
/// §4.3 step 1).  Mutation observer callbacks themselves remain
/// embedder-driven via `Vm::deliver_mutation_records`; the
/// slotchange half is fully spec-correct.
///
/// The signal-slots set is **snapshotted before dispatch** per spec
/// §4.3 "notify mutation observers" steps 4–5 + 7 ("let signalSet be
/// a clone of signal slots; empty signal slots; ... for each slot of
/// signalSet: fire an event named `slotchange` at slot").  Signals
/// enqueued by a `slotchange` listener body (re-entrant
/// `slot.assign()` calls) re-arm the coalescing flag and enqueue a
/// fresh notify-MO microtask, which runs later in the SAME drain
/// pass.  Returns the number of events actually fired (telemetry /
/// tests).
/// Clone-and-empty the signal-slots set (WHATWG DOM §4.3 "notify mutation
/// observers" steps 4–5). Must run **before** the mutation-observer callbacks
/// (step 6) so a slot signaled by a callback body (re-entrant `slot.assign()`)
/// is NOT in this checkpoint's snapshot — it re-arms the coalescing flag and
/// fires from a fresh notify-MO microtask instead (Codex PR379 R2). Returns an
/// empty vec when nothing is pending or the VM is unbound.
pub(in crate::vm) fn snapshot_pending_slot_change_signals(vm: &mut VmInner) -> Vec<Entity> {
    if vm.pending_slot_change_signals.is_empty() {
        return Vec::new();
    }
    if !vm.is_bound() {
        // Defensive — `Vm::unbind` clears `pending_slot_change_signals`
        // (see `vm_api.rs`), so this branch is only reachable on a
        // torn-down VM that somehow re-enters `drain_microtasks`.
        // Drop the queue silently rather than panic in `host()` /
        // `dom()`.
        vm.pending_slot_change_signals.clear();
        return Vec::new();
    }
    vm.pending_slot_change_signals.drain(..).collect()
}

/// Fire a `slotchange` Event at each slot in a previously-taken `snapshot`
/// (WHATWG DOM §4.3 step 7). Slots destroyed before the fire are skipped.
pub(in crate::vm) fn fire_slot_change_signals(vm: &mut VmInner, snapshot: Vec<Entity>) -> usize {
    if snapshot.is_empty() {
        return 0;
    }
    let type_sid = vm.well_known.slotchange_event;
    let mut fired = 0usize;
    for slot in snapshot {
        // `slot.assign()` followed by tree mutation
        // (`parent.removeChild(slot)`) before the microtask drains
        // can destroy the entity; drop without firing.
        if !vm
            .host_data
            .as_deref()
            .is_some_and(|hd| hd.dom_shared().contains(slot))
        {
            continue;
        }
        let mut ctx = NativeContext::new_call(vm);
        let _ = super::event_target_dispatch::dispatch_simple_event(
            &mut ctx, slot, type_sid, true, false,
        );
        fired += 1;
    }
    fired
}
