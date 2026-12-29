//! Attribute manipulation members of `Element.prototype`
//! (WHATWG DOM §4.9 + §4.9.2).
//!
//! Carries the attribute getter / setter / remover / toggle /
//! names natives, the Attr-typed entry points
//! (`getAttributeNode` / `setAttributeNode` /
//! `removeAttributeNode`), the `attributes` NamedNodeMap accessor,
//! `tagName`, and the reflected-string `id` / `className`
//! accessors.  Split out of `element_proto.rs` so that module
//! stays under the project's 1000-line convention.
//!
//! `install_element_attributes` on [`crate::vm::VmInner`] (defined
//! in `element_proto.rs`) walks the native-fn table exposed here
//! via `pub(super)` visibility.

#![cfg(feature = "engine")]

use super::super::value::{JsValue, NativeContext, ObjectId, ObjectKind, StringId, VmError};
use super::super::wrapper_intern::{WrapperKey, WrapperKind};
use super::attr_proto::AttrBinding;
use super::dom_bridge::{coerce_first_arg_to_string_id, dom_api_error_to_vm_error, invoke_dom_api};
use super::event_target::entity_from_this;

use elidex_ecs::Entity;
use elidex_script_session::{
    apply_remove_attribute, apply_remove_attribute_node, apply_set_attribute,
    apply_set_attribute_node, AttributeNodeSet,
};

// ---------------------------------------------------------------------------
// Natives: attribute manipulation + id / className / tagName
// ---------------------------------------------------------------------------

pub(super) fn native_element_get_tag_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    };
    // WHATWG DOM §4.9 tagName: HTML elements are uppercase.  Every
    // document we bind is treated as HTML in Phase 2.  Uppercase the
    // tag inside the borrow so the eventual `intern` only sees the
    // already-uppercased copy.
    let upper = ctx
        .host()
        .dom()
        .with_tag_name(entity, |t| t.map(str::to_ascii_uppercase));
    match upper {
        Some(s) => {
            let sid = ctx.vm.strings.intern(&s);
            Ok(JsValue::String(sid))
        }
        None => Ok(JsValue::String(ctx.vm.well_known.empty)),
    }
}

/// HTML §2.6.1 and Web IDL §3.2.12. Only USVString reflectors replace
/// isolated surrogates, on the IDL side of both reads and writes. Ordinary
/// getAttribute/setAttribute and DOMString reflectors retain every unit.
macro_rules! usv_string_attr {
    ($receiver:ident, $get:ident, $set:ident, $attr:literal, $label:literal) => {
        fn $get(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            _args: &[JsValue],
        ) -> Result<JsValue, super::super::value::VmError> {
            let empty = ctx.vm.well_known.empty;
            let Some(entity) = $receiver(ctx, this, $label)? else {
                return Ok(JsValue::String(empty));
            };
            let Some((dom, strings)) = ctx.dom_and_strings_if_bound() else {
                return Ok(JsValue::String(empty));
            };
            let sid = dom.with_attribute(entity, $attr, |v| {
                v.map_or(empty, |s| strings.intern(&s.to_scalar()))
            });
            Ok(JsValue::String(sid))
        }

        fn $set(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            args: &[JsValue],
        ) -> Result<JsValue, super::super::value::VmError> {
            let Some(entity) = $receiver(ctx, this, $label)? else {
                return Ok(JsValue::Undefined);
            };
            let value = super::dom_bridge::coerce_first_arg_to_string(ctx, args)?;
            super::element_attrs::attr_set(ctx, entity, $attr, value);
            Ok(JsValue::Undefined)
        }
    };
}
pub(super) use usv_string_attr;

/// Read attribute `name` on `entity` as a String, or `None` if absent.
///
/// Thin shim around [`elidex_ecs::EcsDom::get_attribute`]; retained here
/// to keep call sites terse and to enforce the `NativeContext` borrow
/// discipline.
pub(super) fn attr_get(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    name: &str,
) -> Option<elidex_plugin::DomString> {
    ctx.host().dom().get_attribute(entity, name)
}

/// Coerce arg 0 to a string and resolve it through the single canonical
/// [`EcsDom::resolve_attribute_qname`](elidex_ecs::EcsDom::resolve_attribute_qname)
/// (HTML-namespace-gated lowercase, SVG/MathML case-preserved) — the shared
/// "coerce + resolve attribute name" idiom for the VM name-based attribute
/// natives (`removeAttribute` / `getAttributeNode` / `toggleAttribute`).
///
/// §8 I-CACHE-KEY: callers thread the ONE resolved name through both the
/// storage key (the handler's removal / lookup) and the wrapper-cache key
/// (`intern(name)` for the `Attr` snapshot / invalidation) so a resolved-vs-raw
/// key mismatch can't leak a stale cached `Attr` (e.g. `removeAttribute('ID')`
/// resolving to `id` on an HTML element, while `viewBox` is case-preserved on an
/// SVG element).
fn coerce_resolved_attr_name(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    args: &[JsValue],
) -> Result<elidex_plugin::DomString, VmError> {
    let sid = coerce_first_arg_to_string_id(ctx, args)?;
    let raw = ctx.vm.strings.dom_string(sid);
    Ok(ctx
        .host()
        .dom()
        .resolve_attribute_qname(entity, &raw)
        .into_owned())
}

/// Marshal an enumerated attribute whose missing and invalid defaults coincide.
pub(super) fn enumerated_attr_reflect(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    attr: &str,
    valid: &[&'static str],
    default: &'static str,
) -> super::super::value::StringId {
    let raw = attr_get(ctx, entity, attr);
    let canonical = elidex_dom_api::element::enumerated_reflect::canonicalize_enumerated_attr(
        raw.as_ref().and_then(elidex_plugin::DomString::as_scalar),
        valid,
        default,
        default,
    );
    ctx.vm.strings.intern(canonical)
}

/// Set attribute `name` = `value` on `entity`, emitting the WHATWG DOM
/// §4.9 "attributes" MutationObserver record. The record-producing
/// convergence point for **every** reflected IDL setter in `vm/host/`
/// (B2-Slice-2): the write routes through the shared
/// [`elidex_script_session::apply_set_attribute`] primitive, which calls the
/// `EcsDom::set_attribute` chokepoint (full fan-out preserved) and builds the
/// step-1 record from the surfaced pre-write `oldValue`. Returns `false` when
/// the entity has been destroyed / the host is unbound (no write landed).
pub(super) fn attr_set<'a>(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    name: impl Into<elidex_ecs::AttributeKey<'a>>,
    value: impl Into<elidex_plugin::DomString>,
) -> bool {
    let record = ctx
        .host_if_bound()
        .and_then(|host| apply_set_attribute(host.dom(), entity, name, value));
    let did_set = record.is_some();
    // Commit (push + drain as one indivisible step) — the reflected setters
    // bypass `invoke_dom_api`, so they self-commit through the shared
    // `commit_notify_records` chokepoint (which binds the push to the drain so a
    // record can't be stranded for the flush leak-guard; plan §4.1 / I9).
    ctx.vm.commit_notify_records(record.into_iter().collect());
    did_set
}

/// VM-local `Attr`-wrapper bookkeeping captured BEFORE a wrapper-aware
/// attribute removal, applied by [`freeze_detached_attr_wrapper`] AFTER the
/// removal lands. This is the *marshalling* half of an attribute removal that
/// the engine-independent `removeAttribute` / `toggleAttribute` handler cannot
/// do — it has no access to the per-VM JS wrapper cache / `attr_states`.
pub(super) struct AttrWrapperSnapshot {
    /// `intern(name)` — the wrapper-cache key (`getAttributeNode`,
    /// `nnm.{item,getNamedItem,…}` all cache under `intern_dom(name)`, so this
    /// re-intern lands on the same `StringId` and the invalidation is observed).
    qname_sid: StringId,
    /// The JS-held `Attr` wrapper for `(entity, qname_sid)`, if any.
    cached_attr_id: Option<ObjectId>,
    /// The attribute's interned value at snapshot time (`None` = unbound OR the
    /// attribute was already absent — both skip the freeze).
    prev_sid: Option<StringId>,
}

/// Capture the [`AttrWrapperSnapshot`] for a pending removal of `name` on
/// `entity` (`qname_sid == intern(name)`, passed in so the caller can reuse it
/// for the handler dispatch). Snapshots the prior value via the disjoint
/// DOM/strings split borrow (intern lands on the borrowed `&str`, no
/// `String::from` clone) and probes the wrapper cache — `.copied()` drops the
/// `&ObjectId` so a later `attr_states.get_mut` is conflict-free.
pub(super) fn snapshot_attr_wrapper<'a>(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    name: impl Into<elidex_ecs::AttributeKey<'a>>,
    qname_sid: StringId,
) -> AttrWrapperSnapshot {
    let empty = ctx.vm.well_known.empty;
    let prev_sid = ctx.dom_and_strings_if_bound().and_then(|(dom, strings)| {
        dom.with_attribute(entity, name, |v| {
            v.map(|s| strings.intern_or_alias(empty, s))
        })
    });
    snapshot_attr_wrapper_with_value(ctx, entity, qname_sid, prev_sid)
}

/// A caller that already read the attribute (dataset deletion) can
/// reuse its value without looking up the same DOM attribute again.
pub(super) fn snapshot_attr_wrapper_with_value(
    ctx: &NativeContext<'_>,
    entity: Entity,
    qname_sid: StringId,
    prev_sid: Option<StringId>,
) -> AttrWrapperSnapshot {
    let cached_attr_id = ctx.vm.get_wrapper(WrapperKey::entity_named(
        entity,
        WrapperKind::Attr,
        qname_sid,
    ));
    AttrWrapperSnapshot {
        qname_sid,
        cached_attr_id,
        prev_sid,
    }
}

/// Freeze any JS-held `Attr` wrapper at its removal-time value + invalidate the
/// wrapper cache, AFTER the removal has landed. Matches WHATWG DOM §4.9.2
/// (an Attr's value is its own): through a `removeAttribute(name)` → optional same-name
/// `setAttribute` cycle, a previously-cached `Attr`'s `.value` keeps reporting
/// the value the attribute held when it was removed (without the snapshot the
/// JS-held Attr would read live DOM state and appear to re-attach to the new
/// write). `attr_set` deliberately does NOT snapshot — same-name value writes
/// preserve Attr identity, so removal is the only observable detach point.
pub(super) fn freeze_detached_attr_wrapper(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    snap: &AttrWrapperSnapshot,
) {
    if let (Some(attr_id), Some(prev_sid)) = (snap.cached_attr_id, snap.prev_sid) {
        let document = ctx
            .host_if_bound()
            .and_then(|host| host.dom().node_document(entity));
        if let Some(state_mut) = ctx.vm.attr_states.get_mut(&attr_id) {
            state_mut.binding = AttrBinding::Detached {
                document,
                value: prev_sid,
            };
        }
    }
    ctx.vm.invalidate_attr_cache_entry(entity, snap.qname_sid);
}

/// Remove attribute `name` from `entity` through the `EcsDom` chokepoint while
/// keeping any JS-held `Attr` wrapper in sync (snapshot → remove → freeze) and
/// emitting the WHATWG DOM §4.9 "attributes" MutationObserver record.
///
/// This is the wrapper-aware removal helper the **reflected boolean-attribute
/// detach** sites (`el.hidden = false`, `<input>.checked = false`, …) route
/// through; B2-Slice-2 makes it record-producing by routing the chokepoint
/// remove through [`elidex_script_session::apply_remove_attribute`] (records
/// only when something was removed — remove-of-absent → `None` → no record,
/// I11). The generic `removeAttribute` / `toggleAttribute(off)` natives use the
/// record-producing `invoke_dom_api` path instead (B2-Slice-1, F2), reusing the
/// same [`snapshot_attr_wrapper`] / [`freeze_detached_attr_wrapper`]
/// marshalling. Freeze (VM wrapper state) and drain (microtask queue) are
/// independent, so drain after freeze (plan §4.1 / I9).
pub(super) fn attr_remove(ctx: &mut NativeContext<'_>, entity: Entity, name: &str) {
    let qname_sid = ctx.vm.strings.intern(name);
    let snap = snapshot_attr_wrapper(ctx, entity, name, qname_sid);
    // snapshot → remove → freeze → commit. Post-unbind callers no-op (matching
    // the snapshot's `None` fall-through). The record is committed AFTER the
    // freeze: the freeze is VM wrapper state and the commit's drain is the
    // microtask queue, so their order is independent, but the snapshot→remove→
    // freeze sequence must be preserved (plan §4.1 / I9).
    let record = ctx
        .host_if_bound()
        .and_then(|host| apply_remove_attribute(host.dom(), entity, name));
    freeze_detached_attr_wrapper(ctx, entity, &snap);
    ctx.vm.commit_notify_records(record.into_iter().collect());
}

/// DOM §4.9 remove step 3 and replace step 5. Return the original
/// attribute object, allocating a wrapper only if nobody held it.
fn detached_result(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    qname: StringId,
    old_value: Option<&elidex_plugin::DomString>,
) -> JsValue {
    let Some(old_value) = old_value else {
        return JsValue::Null;
    };
    let value = ctx.vm.strings.intern_dom(old_value);
    let snap = snapshot_attr_wrapper_with_value(ctx, entity, qname, Some(value));
    freeze_detached_attr_wrapper(ctx, entity, &snap);
    JsValue::Object(snap.cached_attr_id.unwrap_or_else(|| {
        let document = ctx.host().dom().node_document(entity);
        ctx.vm.alloc_attr(super::attr_proto::AttrState {
            child_nodes: None,
            qualified_name: snap.qname_sid,
            binding: AttrBinding::Detached { document, value },
        })
    }))
}

/// DOM §4.9 removeAttributeNode step 1 requires the specific node.
/// NamedNodeMap removal instead selects the current attribute by name.
pub(super) fn remove_attribute_via_node(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    name: &elidex_plugin::DomString,
    qname_sid: StringId,
    expected: Option<ObjectId>,
) -> Result<JsValue, VmError> {
    let key = WrapperKey::entity_named(entity, WrapperKind::Attr, qname_sid);
    let is_current = expected.is_none_or(|id| ctx.vm.get_wrapper(key) == Some(id));
    let Some(host) = ctx.host_if_bound() else {
        return Err(dom_api_error_to_vm_error(
            ctx.vm,
            elidex_script_session::DomApiError::not_found("element not bound"),
        ));
    };
    let record = apply_remove_attribute_node(host.dom(), entity, name, is_current)
        .map_err(|err| dom_api_error_to_vm_error(ctx.vm, err))?;
    let result = detached_result(ctx, entity, qname_sid, record.old_value.as_ref());
    ctx.vm.commit_notify_records(vec![record]);
    Ok(result)
}

pub(super) fn native_element_get_attribute(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Null);
    };
    // Spec-precise ToString runs at call site (handler's
    // `require_string_arg` rejects `ObjectRef`).
    let name_sid = coerce_first_arg_to_string_id(ctx, args)?;
    invoke_dom_api(ctx, "getAttribute", entity, &[JsValue::String(name_sid)])
}

pub(super) fn native_element_set_attribute(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Undefined);
    };
    // Coerce BOTH args (name then value) per WebIDL ToString — handler
    // path expects pre-stringified values.
    let name_sid = coerce_first_arg_to_string_id(ctx, args)?;
    let value_arg = args.get(1).copied().unwrap_or(JsValue::Undefined);
    let value_sid = super::super::coerce::to_string(ctx.vm, value_arg)?;
    invoke_dom_api(
        ctx,
        "setAttribute",
        entity,
        &[JsValue::String(name_sid), JsValue::String(value_sid)],
    )
}

pub(super) fn native_element_remove_attribute(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Undefined);
    };
    // Resolve the name through the single canonical
    // `EcsDom::resolve_attribute_qname` (B2-Slice-3 / §8 I-CACHE-KEY) so the
    // VM-local Attr-wrapper snapshot / invalidation below keys on the SAME
    // resolved name the `removeAttribute` handler removes (see
    // `coerce_resolved_attr_name`).
    let name = coerce_resolved_attr_name(ctx, entity, args)?;
    // B2-Slice-1 / F2: route the removal through the record-producing
    // `removeAttribute` handler (chokepoint remove + §4.9 "attributes" record
    // + record drain) instead of the bare
    // `attr_remove` chokepoint shim. The VM-local Attr-wrapper snapshot stays
    // here — the engine-independent handler cannot touch the per-VM
    // `attr_states` / wrapper cache (#399: identity bookkeeping is VM-side
    // marshalling): snapshot before, freeze after.
    let qname_sid = ctx.vm.strings.intern_dom(&name);
    let snap = snapshot_attr_wrapper(ctx, entity, &name, qname_sid);
    invoke_dom_api(
        ctx,
        "removeAttribute",
        entity,
        &[JsValue::String(qname_sid)],
    )?;
    freeze_detached_attr_wrapper(ctx, entity, &snap);
    Ok(JsValue::Undefined)
}

pub(super) fn native_element_has_attribute(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Boolean(false));
    };
    // B2-Slice-3 / §4.2: converge onto the engine-independent `hasAttribute`
    // handler — it resolves the name through the single canonical
    // `EcsDom::resolve_attribute_qname` (HTML-namespace-gated lowercase, SVG /
    // MathML case-preserved). The prior raw `Attributes::contains` read here
    // bypassed casing entirely, so `el.hasAttribute('ID')` (VM) diverged from
    // the dom-api `HasAttribute` lowercase path; routing through the handler
    // makes the two paths identical (no path-dependence).
    let name_sid = coerce_first_arg_to_string_id(ctx, args)?;
    invoke_dom_api(ctx, "hasAttribute", entity, &[JsValue::String(name_sid)])
}

pub(super) fn native_element_get_attribute_names(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        // DOM §4.9 defines Element.getAttributeNames(). This VM branch returns
        // an empty Array when the receiver has no bound entity (VM-defined).
        return Ok(JsValue::Object(ctx.vm.create_array_object(Vec::new())));
    };
    let names: Vec<elidex_plugin::DomString> = {
        let dom = ctx.host().dom();
        dom.world()
            .get::<&elidex_ecs::Attributes>(entity)
            .ok()
            .map(|attrs| attrs.iter().map(|(k, _)| k.to_owned()).collect())
            .unwrap_or_default()
    };
    let values: Vec<JsValue> = names
        .into_iter()
        .map(|n| {
            let sid = ctx.vm.strings.intern_dom(&n);
            JsValue::String(sid)
        })
        .collect();
    Ok(JsValue::Object(ctx.vm.create_array_object(values)))
}

// --- Attr-typed helpers (WHATWG §4.9.2) ------------------------------

/// `element.attributes` accessor — returns a live `NamedNodeMap`
/// keyed by the receiver's Entity.  Per-access allocation matches
/// the HTMLCollection pattern; identity is NOT preserved across
/// reads (`el.attributes !== el.attributes`).  Live semantics come
/// from the NamedNodeMap's re-resolution against the backing
/// `Attributes` ECS component on each method / accessor call.
pub(super) fn native_element_get_attributes(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Null);
    };
    let id = ctx.vm.alloc_named_node_map(entity);
    Ok(JsValue::Object(id))
}

/// `element.classList` getter — return an identity-preserving
/// [`crate::vm::value::ObjectKind::DOMTokenList`] wrapper backed by
/// the element's `class` attribute (WHATWG DOM §3.5).  Repeated
/// reads return the same `ObjectId` via
/// [`crate::vm::VmInner::alloc_or_cached_class_list`].
pub(super) fn native_element_get_class_list(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Null);
    };
    let id = ctx.vm.alloc_or_cached_class_list(entity);
    Ok(JsValue::Object(id))
}

/// `element.getAttributeNode(name)` — return an Attr wrapper for
/// the named attribute, or `null` when absent.  Repeated calls for
/// the same `(entity, qualified_name)` return the same `ObjectId`
/// via [`crate::vm::VmInner::cached_or_alloc_attr_live`].
pub(super) fn native_element_get_attribute_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Null);
    };
    // B2-Slice-3 / §4.2: resolve the lookup name through the single canonical
    // `EcsDom::resolve_attribute_qname` so `getAttributeNode('ID')` on an HTML
    // element finds `id` (was a latent miss). The ONE resolved binding keys BOTH
    // the `has_attribute` probe AND the wrapper cache (§8 I-CACHE-KEY — see
    // `coerce_resolved_attr_name`).
    let name = coerce_resolved_attr_name(ctx, entity, args)?;
    if !ctx.host().dom().has_attribute(entity, &name) {
        return Ok(JsValue::Null);
    }
    // Cache key is `intern(resolved)` — the same resolved form the storage
    // lookup uses, and what `nnm.item` / `[Symbol.iterator]` derive from the
    // DOM-stored (already-resolved) attribute names — so identity holds across
    // all paths even for isolated surrogates.
    let qname_sid = ctx.vm.strings.intern_dom(&name);
    let attr_id = ctx.vm.cached_or_alloc_attr_live(entity, qname_sid);
    Ok(JsValue::Object(attr_id))
}

pub(super) fn native_element_set_attribute_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Null);
    };
    set_attribute_node(ctx, entity, args)
}

/// DOM §4.9 set an attribute, shared by Element and NamedNodeMap,
/// including their namespace variants.
pub(super) fn set_attribute_node(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(&JsValue::Object(id)) = args.first() else {
        return Err(VmError::type_error("argument is not an Attr".to_owned()));
    };
    let Some(state) = ctx.vm.attr_states.get(&id) else {
        return Err(VmError::type_error("argument is not an Attr".to_owned()));
    };
    let qname = state.qualified_name;
    let binding = state.binding;
    let name = ctx.vm.strings.dom_string(qname);
    let Some(host) = ctx.host_if_bound() else {
        return Ok(JsValue::Null);
    };
    let (attached, value) = match binding {
        AttrBinding::Detached { value, .. } => (None, value),
        AttrBinding::Live(owner) => {
            let present = host.dom().has_attribute(owner, &name);
            if !present {
                // A removal outside the VM supplies no snapshot. Match Attr.value.
                ctx.vm.invalidate_attr_cache_entry(owner, qname);
            }
            (present.then_some(owner), ctx.vm.well_known.empty)
        }
    };
    let value = ctx.vm.strings.dom_string(value);
    let result = apply_set_attribute_node(ctx.host().dom(), entity, &name, attached, value)
        .map_err(|err| dom_api_error_to_vm_error(ctx.vm, err))?;
    let AttributeNodeSet::Written(record) = result else {
        return Ok(JsValue::Object(id));
    };
    let result = detached_result(ctx, entity, qname, record.old_value.as_ref());
    let state = ctx.vm.attr_states.get_mut(&id).expect("validated Attr");
    state.binding = AttrBinding::Live(entity);
    ctx.vm.set_wrapper(
        WrapperKey::entity_named(entity, WrapperKind::Attr, qname),
        id,
    );
    ctx.vm.commit_notify_records(vec![record]);
    Ok(result)
}

pub(super) fn native_element_remove_attribute_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Null);
    };
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(attr_id) = arg else {
        return Err(VmError::type_error(
            "Failed to execute 'removeAttributeNode' on 'Element': argument is not an Attr"
                .to_string(),
        ));
    };
    if !matches!(ctx.vm.get_object(attr_id).kind, ObjectKind::Attr) {
        return Err(VmError::type_error(
            "Failed to execute 'removeAttributeNode' on 'Element': argument is not an Attr"
                .to_string(),
        ));
    }
    let Some(state) = ctx.vm.attr_states.get(&attr_id) else {
        return Err(VmError::type_error(
            "Failed to execute 'removeAttributeNode' on 'Element': Attr has no backing state"
                .to_string(),
        ));
    };
    let qname = state.qualified_name;
    let name = ctx.vm.strings.dom_string(qname);
    remove_attribute_via_node(ctx, entity, &name, qname, Some(attr_id))
}

pub(super) fn native_element_toggle_attribute(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Boolean(false));
    };
    // Resolve the name through the single canonical
    // `EcsDom::resolve_attribute_qname` (B2-Slice-3 / §8 I-CACHE-KEY) so the
    // `currently_present` probe + the Attr-wrapper detach snapshot below key on
    // the SAME resolved name the `toggleAttribute` handler operates on (see
    // `coerce_resolved_attr_name`).
    let name = coerce_resolved_attr_name(ctx, entity, args)?;

    // `force` (second arg): undefined = toggle, true = ensure present,
    // false = ensure absent.  DOM §4.9, Element.toggleAttribute().
    let force: Option<bool> = match args.get(1).copied().unwrap_or(JsValue::Undefined) {
        JsValue::Undefined => None,
        v => Some(super::super::coerce::to_boolean(ctx.vm, v)),
    };

    let currently_present = {
        let dom = ctx.host().dom();
        dom.world()
            .get::<&elidex_ecs::Attributes>(entity)
            .is_ok_and(|attrs| attrs.contains(&name))
    };

    let qname_sid = ctx.vm.strings.intern_dom(&name);
    // If this toggle may REMOVE the attribute (present + not a force-add),
    // snapshot the JS-held Attr wrapper BEFORE the handler removes it — the
    // VM-local marshalling the engine-independent handler cannot do (mirrors
    // `attr_remove` / `native_element_remove_attribute`).
    let detach_snapshot = (currently_present && force != Some(true))
        .then(|| snapshot_attr_wrapper(ctx, entity, &name, qname_sid));

    // F2 (B2-Slice-1): converge onto the engine-independent `toggleAttribute`
    // handler — the §4.9 toggle algorithm + the "attributes" MutationObserver
    // record + record drain — instead of re-implementing the force /
    // present-check / set-remove dance here via the record-less `attr_set` /
    // `attr_remove` shims. The handler returns the final presence (Boolean).
    let mut handler_args = vec![JsValue::String(qname_sid)];
    if let Some(force) = force {
        handler_args.push(JsValue::Boolean(force));
    }
    let result = invoke_dom_api(ctx, "toggleAttribute", entity, &handler_args)?;

    // If the toggle actually removed the attribute (was present, now absent),
    // freeze the snapshotted Attr wrapper at its removal-time value.
    if let Some(snap) = detach_snapshot {
        if matches!(result, JsValue::Boolean(false)) {
            freeze_detached_attr_wrapper(ctx, entity, &snap);
        }
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// id / className (reflected as the underlying attribute)
// ---------------------------------------------------------------------------

/// Shared body for reflected-string-attribute getters (`id`,
/// `className`).  Missing attribute returns the empty string (not
/// `null` like `getAttribute`) per WHATWG §4.9.
pub(super) fn reflected_string_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    attr_name: &str,
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    };
    let val = attr_get(ctx, entity, attr_name).unwrap_or_default();
    if val.is_empty() {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    }
    let sid = ctx.vm.strings.intern_dom(&val);
    Ok(JsValue::String(sid))
}

/// Shared body for reflected-string-attribute setters.
pub(super) fn reflected_string_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    attr_name: &str,
) -> Result<JsValue, VmError> {
    let Some(entity) = entity_from_this(ctx, this) else {
        return Ok(JsValue::Undefined);
    };
    let sid = coerce_first_arg_to_string_id(ctx, args)?;
    let value = ctx.vm.strings.dom_string(sid);
    attr_set(ctx, entity, attr_name, value);
    Ok(JsValue::Undefined)
}

pub(super) fn native_element_get_id(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    reflected_string_get(ctx, this, "id")
}

pub(super) fn native_element_set_id(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    reflected_string_set(ctx, this, args, "id")
}

pub(super) fn native_element_get_class_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    reflected_string_get(ctx, this, "class")
}

pub(super) fn native_element_set_class_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    reflected_string_set(ctx, this, args, "class")
}
