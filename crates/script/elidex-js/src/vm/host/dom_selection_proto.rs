//! `Selection` interface (Selection API §3) — VM thin
//! binding to the engine-independent [`elidex_dom_api::SelectionState`].
//!
//! Selection API §§4.1–4.2 define `document.getSelection()` and
//! `window.getSelection()`. For text selection in input and textarea
//! controls, see [`super::selection_api`] (HTML §4.10.20).
//!
//! ## Layering
//!
//! Per CLAUDE.md "Layering mandate": no spec algorithms live here.
//! Every method dispatches into [`elidex_dom_api::SelectionState`] for
//! the actual state mutation / direction derivation / validity gates.
//! `vm/host/` is restricted to: prototype install, brand check,
//! WebIDL arg coercion (JS → Rust), and DOM-exception mapping for
//! Selection-side error variants.
//!
//! ## Module split
//!
//! This module owns the constructor install (`register_selection_global`),
//! the 8 read-only accessors, the non-mutating methods (`getRangeAt` /
//! `containsNode` / `toString`), and the `selectionchange` dispatch, plus
//! the shared brand-check / error-mapping / arg-coercion helpers.  The
//! 11 mutating methods (`addRange` / `removeRange` / `removeAllRanges` /
//! `empty` / `collapse` / `collapseToStart` / `collapseToEnd` / `extend`
//! / `setBaseAndExtent` / `selectAllChildren` / `deleteFromDocument`) and
//! their two borrow-split helpers live in sibling
//! [`super::dom_selection_mutation`] (1000-line touch-time convention,
//! mirroring the `range_proto` / `range_proto_mutation` precedent).  All
//! 15 methods + 8 accessors are wired onto `Selection.prototype` from
//! `register_selection_global` here.
//!
//! ## Singleton storage
//!
//! Selection state lives in [`super::super::host_data::HostData`]:
//!
//! - `selection_state: Option<SelectionState>` — engine-indep state
//!   machine (current `RangeId`, direction bias).  Lazily created on
//!   the first dispatcher entry that needs it.
//! - `selection_instance: Option<ObjectId>` — canonical
//!   wrapper returned by `window.getSelection()` /
//!   `document.getSelection()`.  A GC root until `Vm::unbind` clears it.
//!
//! Both are `Option<...>` (not maps) because the M4-12 VM is
//! single-Window single-Document.  Multi-document promotion is
//! not implemented (D-15 ShadowRoot / iframe entry).
//!
//! ## GC interaction
//!
//! `ObjectKind::Selection` is payload-free.  The wrapper and the wrapper of
//! its associated `Range` are GC roots (`HostData::gc_root_object_ids`), so
//! the association holds when script keeps neither (Selection API §2).  A
//! range set internally (`collapse(node, 0)`) has no wrapper until
//! `getRangeAt(0)` builds one from the registered `RangeId`.

#![cfg(feature = "engine")]

use crate::vm::event_state::EventInterface;
use elidex_dom_api::{RangeId, SelectionDirection, SelectionError, SelectionState, SelectionType};
use elidex_ecs::Entity;

use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, VmError,
};
use super::super::{NativeFn, VmInner};

impl VmInner {
    /// Allocate `Selection.prototype` chained to `Object.prototype`,
    /// install its 8 accessors + 15 methods, and expose the `Selection`
    /// constructor placeholder on `globalThis` (no user-callable
    /// constructor — `new Selection()` throws per spec, but the
    /// global slot lets `sel instanceof Selection` work).
    ///
    /// Called from `register_globals()` after `register_range_global`
    /// (no hard ordering — `Selection.prototype` chains to
    /// `Object.prototype` only).
    #[allow(clippy::too_many_lines)]
    pub(in crate::vm) fn register_selection_global(&mut self) {
        let object_proto = self
            .object_prototype
            .expect("register_selection_global called before register_prototypes");

        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(object_proto),
            extensible: true,
        });

        let methods: [(_, NativeFn); 15] = [
            (
                self.well_known.get_range_at_method,
                native_selection_get_range_at as NativeFn,
            ),
            (
                self.well_known.add_range_method,
                super::dom_selection_mutation::native_selection_add_range,
            ),
            (
                self.well_known.remove_range_method,
                super::dom_selection_mutation::native_selection_remove_range,
            ),
            (
                self.well_known.remove_all_ranges_method,
                super::dom_selection_mutation::native_selection_remove_all_ranges,
            ),
            (
                self.well_known.empty_method,
                super::dom_selection_mutation::native_selection_empty,
            ),
            (
                self.well_known.collapse_method,
                super::dom_selection_mutation::native_selection_collapse,
            ),
            // setPosition is a spec alias of collapse (Selection API §3).
            (
                self.well_known.set_position_method,
                super::dom_selection_mutation::native_selection_collapse,
            ),
            (
                self.well_known.collapse_to_start_method,
                super::dom_selection_mutation::native_selection_collapse_to_start,
            ),
            (
                self.well_known.collapse_to_end_method,
                super::dom_selection_mutation::native_selection_collapse_to_end,
            ),
            (
                self.well_known.extend_method,
                super::dom_selection_mutation::native_selection_extend,
            ),
            (
                self.well_known.set_base_and_extent_method,
                super::dom_selection_mutation::native_selection_set_base_and_extent,
            ),
            (
                self.well_known.select_all_children_method,
                super::dom_selection_mutation::native_selection_select_all_children,
            ),
            (
                self.well_known.delete_from_document_method,
                super::dom_selection_mutation::native_selection_delete_from_document,
            ),
            (
                self.well_known.contains_node_method,
                native_selection_contains_node,
            ),
            (self.well_known.to_string_method, native_selection_to_string),
        ];
        for (name_sid, func) in methods {
            self.install_native_method(proto_id, name_sid, func, shape::PropertyAttrs::METHOD);
        }

        let accessors: [(_, NativeFn); 8] = [
            (
                self.well_known.anchor_node_attr,
                native_selection_get_anchor_node as NativeFn,
            ),
            (
                self.well_known.anchor_offset_attr,
                native_selection_get_anchor_offset,
            ),
            (
                self.well_known.focus_node_attr,
                native_selection_get_focus_node,
            ),
            (
                self.well_known.focus_offset_attr,
                native_selection_get_focus_offset,
            ),
            (
                self.well_known.is_collapsed_attr,
                native_selection_get_is_collapsed,
            ),
            (
                self.well_known.range_count_attr,
                native_selection_get_range_count,
            ),
            (self.well_known.r#type, native_selection_get_type),
            (
                self.well_known.direction_attr,
                native_selection_get_direction,
            ),
        ];
        let attrs = shape::PropertyAttrs::WEBIDL_RO_ACCESSOR;
        for (name_sid, getter) in accessors {
            self.install_accessor_pair(proto_id, name_sid, getter, None, attrs);
        }

        self.selection_prototype = Some(proto_id);

        // Selection has NO user-callable constructor (Selection API
        // §3; §§4.1–4.2 — instances are obtained via `window.getSelection()` /
        // `document.getSelection()`).  We still expose the global
        // `Selection` constructor function so `sel instanceof
        // Selection` works; invoking it throws `TypeError` per spec
        // "Illegal constructor".
        let ctor = self.create_illegal_constructor_function(
            "Selection",
            super::super::value::native_illegal_constructor_unreachable,
        );
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            ctor,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_id)),
            shape::PropertyAttrs::BUILTIN,
        );
        let ctor_key = PropertyKey::String(self.well_known.constructor);
        self.define_shaped_property(
            proto_id,
            ctor_key,
            PropertyValue::Data(JsValue::Object(ctor)),
            shape::PropertyAttrs::METHOD,
        );
        let name_sid = self.well_known.selection_global;
        self.define_global_property(
            name_sid,
            PropertyValue::Data(JsValue::Object(ctor)),
            shape::PropertyAttrs::METHOD,
        );
    }

    /// Return the wrapper of the document's one `Selection`
    /// (Selection API §2), allocating it on the first `window.getSelection()` /
    /// `document.getSelection()` call.  The wrapper itself is
    /// payload-free (`ObjectKind::Selection`); the actual state is
    /// reached via the `HostData::selection_state` singleton.
    ///
    /// Re-allocates after `Vm::unbind` (which clears
    /// `selection_instance` along with the rest of the per-document
    /// state). A JS reference retained across `Vm::unbind` throws
    /// `InvalidStateError` from its methods while the VM is unbound.
    /// After a rebind they act on the new bind's `selection_state`,
    /// which the first access creates, although `getSelection()`
    /// returns a different wrapper.
    pub(in crate::vm) fn alloc_or_cached_selection(&mut self) -> ObjectId {
        if let Some(host) = self.host_data.as_deref() {
            if let Some(id) = host.selection_instance {
                return id;
            }
        }
        let proto = self
            .selection_prototype
            .expect("alloc_or_cached_selection before register_selection_global");
        let id = self.alloc_object(Object {
            kind: ObjectKind::Selection,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto),
            extensible: true,
        });
        if let Some(host) = self.host_data.as_deref_mut() {
            host.selection_instance = Some(id);
            // Eagerly initialise the SelectionState slot too so
            // subsequent accessor reads don't need to (cheap;
            // `SelectionState::default` is just two `None`s).
            if host.selection_state.is_none() {
                host.selection_state = Some(SelectionState::new());
            }
        }
        id
    }
}

// ---------------------------------------------------------------------------
// Brand check
// ---------------------------------------------------------------------------

/// Confirm `this` is the per-document Selection singleton wrapper.
/// Returns `()` because `ObjectKind::Selection` is payload-free — the
/// state lives in `HostData::selection_state` and is reached via the
/// `read_selection_state` / `mutate_selection_state` helpers below.
///
/// Shared with sibling [`super::dom_selection_mutation`].
pub(super) fn require_selection_receiver(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<(), VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'Selection': Illegal invocation"
        )));
    };
    match ctx.vm.get_object(id).kind {
        ObjectKind::Selection => Ok(()),
        _ => Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'Selection': Illegal invocation"
        ))),
    }
}

// ---------------------------------------------------------------------------
// Error mapping (SelectionError → DOMException)
// ---------------------------------------------------------------------------

/// Map selection errors to DOM exceptions (Selection API §3).
///
/// Shared with sibling [`super::dom_selection_mutation`].
pub(super) fn map_selection_error(
    ctx: &NativeContext<'_>,
    err: SelectionError,
    method: &'static str,
) -> VmError {
    let (sid, label) = match err {
        SelectionError::InvalidNodeType => (
            ctx.vm.well_known.dom_exc_invalid_node_type_error,
            "The node provided is a DocumentType",
        ),
        SelectionError::IndexSize => (
            ctx.vm.well_known.dom_exc_index_size_error,
            "The offset is larger than the node's length",
        ),
        SelectionError::InvalidState => (
            ctx.vm.well_known.dom_exc_invalid_state_error,
            "Selection has no current Range",
        ),
        SelectionError::NotFound => (
            ctx.vm.well_known.dom_exc_not_found_error,
            "The range is not associated with this selection",
        ),
        SelectionError::OutOfRange => (
            ctx.vm.well_known.dom_exc_index_size_error,
            "Index is out of range",
        ),
    };
    VmError::dom_exception(
        sid,
        format!("Failed to execute '{method}' on 'Selection': {label}"),
    )
}

// ---------------------------------------------------------------------------
// State access helpers
// ---------------------------------------------------------------------------

/// Read-only access to the Selection state + LiveRangeRegistry +
/// `&EcsDom` + the active document entity.  Lazily initialises
/// `host_data.selection_state` to a fresh empty state on first access
/// (so `getSelection()` always returns a
/// usable Selection, never null in our single-doc VM).
///
/// Throws `InvalidStateError` if the VM is unbound (retained Selection
/// wrapper across `Vm::unbind()` — same shape as
/// `range_proto::detached_range_error`).
fn read_selection<F, R>(
    ctx: &mut NativeContext<'_>,
    method: &'static str,
    f: F,
) -> Result<R, VmError>
where
    F: FnOnce(
        &SelectionState,
        &mut elidex_dom_api::LiveRangeRegistry,
        &elidex_ecs::EcsDom,
        Entity,
    ) -> R,
{
    if ctx.host_if_bound().is_none() {
        return Err(VmError::dom_exception(
            ctx.vm.well_known.dom_exc_invalid_state_error,
            format!(
                "Failed to execute '{method}' on 'Selection': host environment is not initialised"
            ),
        ));
    }
    let host = ctx.host();
    let doc = host.document();
    if host.selection_state.is_none() {
        host.selection_state = Some(SelectionState::new());
    }
    let (dom, registry, sel_slot) = host.split_dom_live_ranges_and_selection();
    let state = sel_slot.as_ref().expect("just initialised");
    Ok(f(state, registry, dom, doc))
}

// ---------------------------------------------------------------------------
// Arg coercion (shared with sibling `dom_selection_mutation`)
// ---------------------------------------------------------------------------

pub(super) fn arg_node_required(
    ctx: &mut NativeContext<'_>,
    arg: Option<JsValue>,
    method: &'static str,
) -> Result<Entity, VmError> {
    let value = arg.ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to execute '{method}' on 'Selection': 1 argument required"
        ))
    })?;
    if ctx.host_if_bound().is_none() {
        return Err(VmError::dom_exception(
            ctx.vm.well_known.dom_exc_invalid_state_error,
            format!(
                "Failed to execute '{method}' on 'Selection': host environment is not initialised"
            ),
        ));
    }
    super::node_proto::require_node_arg(ctx, value, method)
}

pub(super) fn arg_offset_or_default(
    ctx: &mut NativeContext<'_>,
    arg: Option<JsValue>,
) -> Result<usize, VmError> {
    // Selection `collapse(node, offset)`: offset defaults to 0 per
    // Selection API §3.  Cast through `to_uint32` for the
    // ToUint32 coercion (per WebIDL §3.2.4.6).
    let val = arg.unwrap_or(JsValue::Number(0.0));
    let n = super::super::coerce::to_uint32(ctx.vm, val)?;
    Ok(n as usize)
}

pub(super) fn arg_offset_required(
    ctx: &mut NativeContext<'_>,
    arg: Option<JsValue>,
    method: &'static str,
) -> Result<usize, VmError> {
    let Some(val) = arg else {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'Selection': required argument missing"
        )));
    };
    let n = super::super::coerce::to_uint32(ctx.vm, val)?;
    Ok(n as usize)
}

pub(super) fn arg_range(
    ctx: &NativeContext<'_>,
    arg: Option<JsValue>,
    method: &'static str,
) -> Result<RangeId, VmError> {
    let value = arg.ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to execute '{method}' on 'Selection': 1 argument required"
        ))
    })?;
    let JsValue::Object(id) = value else {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'Selection': parameter is not of type 'Range'."
        )));
    };
    match ctx.vm.get_object(id).kind {
        ObjectKind::Range { range_id } => Ok(RangeId(range_id)),
        _ => Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'Selection': parameter is not of type 'Range'."
        ))),
    }
}

fn arg_bool_optional(ctx: &mut NativeContext<'_>, arg: Option<JsValue>) -> Result<bool, VmError> {
    let val = arg.unwrap_or(JsValue::Boolean(false));
    Ok(super::super::coerce::to_boolean(ctx.vm, val))
}

// ---------------------------------------------------------------------------
// Range wrapper materialisation (getRangeAt)
// ---------------------------------------------------------------------------

/// Build or look up the Range wrapper for `range_id`.
/// Reuses the existing `HostData::range_instances` cache so
/// `sel.getRangeAt(0) === sel.getRangeAt(0)` holds: `getRangeAt()` returns
/// the range this selection is associated with (Selection API §3).
fn wrap_range_id(ctx: &mut NativeContext<'_>, range_id: RangeId) -> ObjectId {
    let host = ctx.host();
    if let Some(&existing) = host.range_instances.get(&range_id.0) {
        return existing;
    }
    let proto = ctx.vm.range_prototype;
    let new_id = ctx.vm.alloc_object(Object {
        kind: ObjectKind::Range {
            range_id: range_id.0,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    ctx.host().range_instances.insert(range_id.0, new_id);
    new_id
}

// ---------------------------------------------------------------------------
// Accessors (8)
// ---------------------------------------------------------------------------

fn native_selection_get_anchor_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "anchorNode")?;
    let anchor = read_selection(ctx, "anchorNode", |s, reg, dom, doc| {
        s.anchor_in_document_tree(reg, dom, doc)
    })?;
    Ok(match anchor {
        Some((entity, _)) => JsValue::Object(ctx.vm.create_element_wrapper(entity)),
        None => JsValue::Null,
    })
}

fn native_selection_get_anchor_offset(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "anchorOffset")?;
    let off = read_selection(ctx, "anchorOffset", |s, reg, dom, doc| {
        s.anchor_in_document_tree(reg, dom, doc)
    })?;
    let n = off.map_or(0, |(_, o)| o);
    #[allow(clippy::cast_precision_loss)]
    Ok(JsValue::Number(n as f64))
}

fn native_selection_get_focus_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "focusNode")?;
    let focus = read_selection(ctx, "focusNode", |s, reg, dom, doc| {
        s.focus_in_document_tree(reg, dom, doc)
    })?;
    Ok(match focus {
        Some((entity, _)) => JsValue::Object(ctx.vm.create_element_wrapper(entity)),
        None => JsValue::Null,
    })
}

fn native_selection_get_focus_offset(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "focusOffset")?;
    let off = read_selection(ctx, "focusOffset", |s, reg, dom, doc| {
        s.focus_in_document_tree(reg, dom, doc)
    })?;
    let n = off.map_or(0, |(_, o)| o);
    #[allow(clippy::cast_precision_loss)]
    Ok(JsValue::Number(n as f64))
}

fn native_selection_get_is_collapsed(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "isCollapsed")?;
    let collapsed = read_selection(ctx, "isCollapsed", |s, reg, dom, _doc| {
        s.is_collapsed(reg, dom)
    })?;
    Ok(JsValue::Boolean(collapsed))
}

fn native_selection_get_range_count(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "rangeCount")?;
    let n = read_selection(ctx, "rangeCount", |s, reg, dom, doc| {
        s.range_count(reg, dom, doc)
    })?;
    Ok(JsValue::Number(f64::from(n)))
}

fn native_selection_get_type(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "type")?;
    let t = read_selection(ctx, "type", |s, reg, dom, doc| {
        s.selection_type(reg, dom, doc)
    })?;
    // Map directly to pre-interned SIDs to avoid per-call intern.
    let sid = match t {
        SelectionType::None => ctx.vm.well_known.selection_type_none,
        SelectionType::Caret => ctx.vm.well_known.selection_type_caret,
        SelectionType::Range => ctx.vm.well_known.selection_type_range,
    };
    Ok(JsValue::String(sid))
}

fn native_selection_get_direction(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "direction")?;
    let d = read_selection(ctx, "direction", |s, _, _, _| s.current_direction())?;
    let sid = match d {
        SelectionDirection::Forward => ctx.vm.well_known.selection_dir_forward,
        SelectionDirection::Backward => ctx.vm.well_known.selection_dir_backward,
        SelectionDirection::Directionless => ctx.vm.well_known.selection_dir_none,
    };
    Ok(JsValue::String(sid))
}

// ---------------------------------------------------------------------------
// Non-mutating methods (getRangeAt / containsNode / toString)
//
// The 11 mutating methods live in sibling `super::dom_selection_mutation`.
// ---------------------------------------------------------------------------

fn native_selection_get_range_at(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "getRangeAt")?;
    let index = arg_offset_required(ctx, args.first().copied(), "getRangeAt")?;
    let range_id = read_selection(ctx, "getRangeAt", |s, reg, dom, doc| {
        s.range_at(index, reg, dom, doc)
    })?;
    let rid = range_id.map_err(|e| map_selection_error(ctx, e, "getRangeAt"))?;
    let wrapper = wrap_range_id(ctx, rid);
    Ok(JsValue::Object(wrapper))
}

fn native_selection_contains_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "containsNode")?;
    let node = arg_node_required(ctx, args.first().copied(), "containsNode")?;
    let allow_partial = arg_bool_optional(ctx, args.get(1).copied())?;
    let res = read_selection(ctx, "containsNode", |s, reg, dom, doc| {
        s.contains_node(reg, dom, doc, node, allow_partial)
    })?;
    Ok(JsValue::Boolean(res))
}

fn native_selection_to_string(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_selection_receiver(ctx, this, "toString")?;
    let s = read_selection(ctx, "toString", |sel, reg, dom, _doc| {
        sel.to_string(reg, dom)
    })?;
    let sid = ctx.intern_utf16(&s.units().collect::<Vec<_>>());
    Ok(JsValue::String(sid))
}

// ---------------------------------------------------------------------------
// selectionchange dispatch (Selection API §6.2.2)
// ---------------------------------------------------------------------------

/// Selection API §6.2.1 steps 1–3. The VM shares its task queue across
/// task sources, including the user interaction task source.
pub(super) fn schedule_selectionchange(vm: &mut VmInner) {
    let Some(host) = vm.host_data.as_deref_mut() else {
        return;
    };
    let Some(document) = host.document_entity_opt() else {
        return;
    };
    if host.selectionchange_pending == Some(document) {
        return;
    }
    host.selectionchange_pending = Some(document);
    vm.queue_task(super::pending_tasks::PendingTask::SelectionChange(document));
}

/// VM-defined checkpoint for Selection API §6.2 live boundary edits.
/// Only the associated range is queried. A queued task covers later edits.
pub(in crate::vm) fn check_selection_boundaries(vm: &mut VmInner) {
    let Some(host) = vm.host_data.as_deref() else {
        return;
    };
    if host.is_bound()
        && host.selectionchange_pending != host.document_entity_opt()
        && host
            .selection_state
            .as_ref()
            .is_some_and(|state| state.boundaries_changed(&host.live_range_registry))
    {
        schedule_selectionchange(vm);
    }
}

/// Selection API §6.2.2 steps 1 and 3. Coalesce through the instant before
/// dispatch. A listener's changes can then schedule another task.
pub(super) fn dispatch_selectionchange(vm: &mut VmInner, document_entity: elidex_ecs::Entity) {
    let Some(host) = vm.host_data.as_deref_mut() else {
        return;
    };
    // A later bracket may have scheduled a task for a different document.
    // A stale task must never clear that document's reservation.
    if host.selectionchange_pending != Some(document_entity) {
        return;
    }
    host.selectionchange_pending = None;
    if host.document_entity_opt() != Some(document_entity) {
        return;
    }
    if let Some(state) = &mut host.selection_state {
        state.observe_boundaries(&host.live_range_registry);
    }
    vm.selectionchange_count = vm.selectionchange_count.saturating_add(1);
    let type_sid = vm.well_known.selectionchange_event;

    // Build a minimal Event (selectionchange is non-bubbling,
    // non-cancelable, no payload per spec).
    let interface = EventInterface::Event;
    let event_id = vm.ua_event(
        type_sid,
        super::events::EventInit::default(),
        interface,
        crate::vm::event_state::EventData::None,
    );
    let mut g = vm.push_temp_root(JsValue::Object(event_id));
    g.dispatched_events.insert(event_id);
    {
        let mut ctx = NativeContext::new_call(&mut g);
        let _ = super::event_target_dispatch::dispatch_script_event(
            &mut ctx,
            event_id,
            document_entity,
        );
    }
    g.dispatched_events.remove(&event_id);
}
