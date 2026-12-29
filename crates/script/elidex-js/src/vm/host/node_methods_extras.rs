//! PR4e additions to `Node.prototype` — split out of `node_proto.rs`
//! so that file stays under the project's 1000-line convention.
//!
//! Installed by `install_node_methods` / `install_node_ro_accessors`
//! via the `pub(super)` native-fn pointers below.  Implementation
//! bodies only; the shape of `Node.prototype` itself is defined in
//! `node_proto.rs`.
//!
//! Members:
//!
//! - Accessors: `ownerDocument`.
//! - Methods:   `isSameNode`, `getRootNode`, `compareDocumentPosition`,
//!   `isEqualNode`, `cloneNode`, `normalize`.
//!
//! All members are thin bindings around the corresponding
//! `elidex-dom-api` / `elidex-ecs` handlers via
//! [`super::dom_bridge::invoke_dom_api`] — the algorithm proper lives
//! engine-independently per the CLAUDE.md Layering mandate.
//! A Document clone's wrapper gets `Document.prototype` from
//! `create_element_wrapper` like every Document wrapper.

#![cfg(feature = "engine")]

use super::super::value::{JsValue, NativeContext, PropertyKey, VmError};
use super::event_target::entity_from_this;
use super::node_proto::require_node_arg;

// ---------------------------------------------------------------------------
// ownerDocument / isSameNode / getRootNode (WHATWG DOM §4.4)
// ---------------------------------------------------------------------------

/// `Node.prototype.ownerDocument` — WHATWG §4.4.
///
/// Dispatches to the `ownerDocument.get` handler in `elidex-dom-api`,
/// which reads the node's stored node document (`EcsDom::node_document`:
/// set at creation, re-homed by every insertion's adopt) — null for a
/// Document and for a node without one; there is no bound-document
/// fallback.
pub(super) fn native_node_get_owner_document(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    if super::attr_proto::is_attr(ctx, this) {
        return super::attr_proto::native_attr_get_owner_document(ctx, this, &[]);
    }
    // Web IDL §3.7.6. A genuine node can outlive the binding.
    if !ctx.vm.is_bound()
        && matches!(this, JsValue::Object(id) if id != ctx.vm.global_object)
        && super::event_target::this_is_node_wrapper(ctx.vm, this)
    {
        return Ok(JsValue::Null);
    }
    let entity = require_node_arg(ctx, this, "ownerDocument")?;
    super::dom_bridge::invoke_dom_api(ctx, "ownerDocument.get", entity, &[])
}

/// `Node.prototype.isSameNode(other)` — WHATWG §4.4.  Legacy alias of
/// `===`: returns true iff `this` and `other` are the same wrapper.
///
/// WebIDL signature is `boolean isSameNode(Node? otherNode)`:
/// `null` / `undefined` ⇒ `false`, non-Node object ⇒ `TypeError`
/// (the same brand-check seam every Node-arg method uses).
pub(super) fn native_node_is_same_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    use super::attr_proto::{attribute_relation, Relation};
    if let Some(value) = attribute_relation(ctx, this, args, Relation::Same)? {
        return Ok(value);
    }
    let Some(self_entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Boolean(false));
    };
    let other = args.first().copied().unwrap_or(JsValue::Undefined);
    if matches!(other, JsValue::Null | JsValue::Undefined) {
        return Ok(JsValue::Boolean(false));
    }
    // Brand check before dispatch so `node.isSameNode({})` raises
    // TypeError rather than returning a stable handler result.
    require_node_arg(ctx, other, "isSameNode")?;
    super::dom_bridge::invoke_dom_api(ctx, "isSameNode", self_entity, &[other])
}

/// `Node.prototype.getRootNode(options?)` — WHATWG §4.4.  Returns the
/// root of the composed tree if `{composed: true}`, otherwise the
/// light-tree root (shadow boundary respected).
pub(super) fn native_node_get_root_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = entity_from_this(ctx, this);
    if entity.is_none() && !super::attr_proto::is_attr(ctx, this) {
        return Ok(JsValue::Null);
    }
    // Web IDL §3.2.17 step 1. Only null and undefined default to an empty dictionary.
    let composed = match args.first().copied() {
        Some(JsValue::Object(opts_id)) => {
            let v = ctx
                .vm
                .get_property_value(opts_id, PropertyKey::String(ctx.vm.well_known.composed))?;
            super::super::coerce::to_boolean(ctx.vm, v)
        }
        None | Some(JsValue::Null | JsValue::Undefined) => false,
        _ => {
            return Err(VmError::type_error(
                "Expected GetRootNodeOptions dictionary",
            ))
        }
    };
    let Some(entity) = entity else {
        return Ok(this);
    };
    super::dom_bridge::invoke_dom_api(ctx, "getRootNode", entity, &[JsValue::Boolean(composed)])
}

// ---------------------------------------------------------------------------
// compareDocumentPosition (WHATWG DOM §4.4)
// ---------------------------------------------------------------------------

/// `Node.prototype.compareDocumentPosition(other)` — returns the
/// WHATWG §4.4 bitmask for `other`'s position relative to `this`.
///
/// Thin binding over the `compareDocumentPosition` handler in
/// `elidex-dom-api` (which delegates to
/// [`elidex_ecs::EcsDom::compare_document_position`]).  Unbound
/// receiver (no `HostObject` brand) silently returns the
/// "disconnected, preceding" bitmask matching elidex's softer
/// unbound-receiver policy; browsers throw TypeError here.  Non-Node
/// `other` argument is rejected at the bridge boundary —
/// `prepare_arg` requires `JsValue::Object` to wrap a `HostObject`
/// (TypeError otherwise) and `PreVal::materialize` /
/// `arg_component_kind` rejects Window-as-Node — so no
/// method-specific brand check is needed at the VM seam.
pub(super) fn native_node_compare_document_position(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    use super::attr_proto::{attribute_relation, Relation};
    use elidex_ecs::{
        DOCUMENT_POSITION_DISCONNECTED, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC,
        DOCUMENT_POSITION_PRECEDING,
    };
    if let Some(value) = attribute_relation(ctx, this, args, Relation::Position)? {
        return Ok(value);
    }
    let Some(self_entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Number(f64::from(
            DOCUMENT_POSITION_DISCONNECTED
                | DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC
                | DOCUMENT_POSITION_PRECEDING,
        )));
    };
    let other_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    super::dom_bridge::invoke_dom_api(ctx, "compareDocumentPosition", self_entity, &[other_arg])
}

// ---------------------------------------------------------------------------
// isEqualNode (WHATWG DOM §4.4 "equals" algorithm)
// ---------------------------------------------------------------------------

/// `Node.prototype.isEqualNode(other)` — structural deep equality.
///
/// Thin binding over the `isEqualNode` handler in `elidex-dom-api`
/// (which delegates to [`elidex_ecs::EcsDom::nodes_equal`]).  WebIDL
/// `Node? other`: null / undefined return `false` without dispatch.
/// Unbound receiver returns `false`.  Non-Node `other` is rejected
/// at the bridge boundary with a generic TypeError.
pub(super) fn native_node_is_equal_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    use super::attr_proto::{attribute_relation, Relation};
    if let Some(value) = attribute_relation(ctx, this, args, Relation::Equal)? {
        return Ok(value);
    }
    let Some(self_entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Boolean(false));
    };
    let other_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    if matches!(other_arg, JsValue::Null | JsValue::Undefined) {
        return Ok(JsValue::Boolean(false));
    }
    super::dom_bridge::invoke_dom_api(ctx, "isEqualNode", self_entity, &[other_arg])
}

// ---------------------------------------------------------------------------
// cloneNode (WHATWG DOM §4.4 "clone a node")
// ---------------------------------------------------------------------------

/// `Node.prototype.cloneNode(deep?)` — marshalling shim over the
/// engine-indep dom-api `CloneNode` handler (dispatched by name via
/// [`super::dom_bridge::invoke_dom_api`]), which runs the full WHATWG
/// DOM §4.4 "clone a node" algorithm
/// (`elidex_dom_api::clone_node_with_shadow_honor`).
///
/// Behaviour (owned by the handler, summarized here):
/// - `deep` is coerced via `ToBoolean` at this call site; default is
///   `false` (shallow).
/// - The clone carries the ECS clone-policy copy-set (payload +
///   `Namespace` / `InlineStyle` / `IframeData`), a fresh
///   `Undefined` `CustomElementState` when the source had one
///   (identity propagates, lifecycle state resets), and — when the
///   source (or, for deep clones, any descendant) is a shadow host
///   with a `clonable` shadow root — a replicated shadow tree
///   (DOM §4.4 clone-a-node step 6).
/// - A cloned `<input>` / `<textarea>` carries its source's live form
///   state (value / dirty value flag / checkedness / indeterminateness)
///   per the HTML §4.10.5 / §4.10.11 cloning steps, applied at clone
///   time by `FormControlReconciler`'s `MutationEvent::SubtreeCreated` arm
///   (dispatched inside the cloner, before `invoke_dom_api` returns).
/// - A cloned custom element whose definition lookup is non-null has its
///   clone-time `Upgrade` reaction enqueued by the custom-element
///   consumer's `SubtreeCreated` arm, likewise at clone time; this native
///   runs no clone step of its own.
/// - The returned wrapper's entity has no parent or siblings (the
///   clone-a-node `parent` argument defaults to null — the clone is
///   an orphan).
/// - Event listeners are not cloned: no clone-a-node step copies the
///   listener list (the algorithm gates only shadow replication
///   explicitly).
/// - A cloned Document's wrapper has `Document.prototype` (chosen by
///   `create_element_wrapper`), so `document.cloneNode(true).createElement(...)`
///   works with no clone-specific step.
pub(super) fn native_node_clone_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    if super::attr_proto::is_attr(ctx, this) {
        return super::attr_proto::copy_attr(ctx, this, None);
    }
    let Some(src) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Null);
    };
    let deep_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let deep = super::super::coerce::to_boolean(ctx.vm, deep_arg);
    super::dom_bridge::invoke_dom_api(ctx, "cloneNode", src, &[JsValue::Boolean(deep)])
}

// ---------------------------------------------------------------------------
// Node.prototype.normalize — WHATWG DOM §4.4
// ---------------------------------------------------------------------------

/// `Node.prototype.normalize()` — WHATWG DOM §4.4.
///
/// Dispatches to the `normalize` handler in `elidex-dom-api`. The handler
/// recurses through `this`'s descendants, removing empty Text nodes and
/// merging adjacent Text siblings — see `Normalize::normalize_entity`
/// (`crates/dom/elidex-dom-api/src/node_methods/core.rs`). Unbound
/// receivers (no `HostObject` brand) silently no-op, matching every
/// other Node method here; Window wrappers never reach this native
/// because `Window.prototype` does not chain through `Node.prototype`.
///
/// For a nonempty merge, the live Range bridge applies DOM §4.4
/// steps 6–9 before removal. Empty Text follows step 1 and the
/// ordinary live range pre-remove steps (DOM §5.6).
pub(super) fn native_node_normalize(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(root) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Undefined);
    };
    super::dom_bridge::invoke_dom_api(ctx, "normalize", root, &[])
}
