//! `NamedNodeMap.prototype` intrinsic (WHATWG DOM §4.9.1).
//!
//! Backs `element.attributes`, exposing a **live** indexed /
//! named view over the owner Element's `Attributes` ECS component.
//! Mutations through `element.setAttribute` / `removeAttribute` /
//! `NamedNodeMap.{setNamedItem, removeNamedItem}` are visible to
//! previously-obtained NamedNodeMap instances; no caching layer.
//!
//! ## Backing state
//!
//! `ObjectKind::NamedNodeMap` is payload-free; the owner Entity
//! lives in [`VmInner::named_node_map_states`].  Every accessor
//! re-reads the owner's `Attributes` component on demand, keyed
//! by attribute name.  This keeps `NamedNodeMap` semantics
//! aligned with HTMLCollection / NodeList (spec-matching
//! per-access re-resolution, no invalidation surface).
//!
//! ## Phase 2 simplification
//!
//! NS-aware variants follow their WebIDL signatures:
//! `getNamedItemNS(namespace, localName)` and
//! `removeNamedItemNS(namespace, localName)` take an explicit
//! `namespaceURI` string / `null`; only the `null` namespace is
//! supported — any other `namespace` yields `null` / `NotFoundError`
//! respectively.  `setNamedItemNS(attr)` takes only an `Attr` (the
//! namespace lives on the Attr itself); since every Phase 2 Attr
//! has `namespaceURI = null` it is a straight alias for
//! `setNamedItem`.  Full XML namespace handling lands in Phase 3
//! (plan §Deferred #21).
//!
//! ## Brand check
//!
//! Every accessor / method routes through
//! [`require_named_node_map_receiver`]; non-NamedNodeMap
//! receivers throw "Illegal invocation" TypeError, matching
//! WebIDL brand semantics.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom, Entity};

use super::super::shape;
use super::super::value::ARRAY_ITER_KIND_VALUES;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, VmError,
};
use super::super::{NativeFn, StringId, VmInner};

impl VmInner {
    /// Allocate `NamedNodeMap.prototype` with `Object.prototype`
    /// as parent.  Must run after `register_attr_prototype` (so
    /// NamedNodeMap methods can construct Attr wrappers).
    pub(in crate::vm) fn register_named_node_map_prototype(&mut self) {
        let obj_proto = self.object_prototype;
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: obj_proto,
            extensible: true,
        });
        self.named_node_map_prototype = Some(proto_id);

        // `length` getter.
        self.install_accessor_pair(
            proto_id,
            self.well_known.length,
            native_nnm_length_get,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );

        // Methods.
        for (name_sid, func) in [
            (self.well_known.item, native_nnm_item as NativeFn),
            (self.well_known.get_named_item, native_nnm_get_named_item),
            (self.well_known.set_named_item, native_nnm_set_named_item),
            (
                self.well_known.remove_named_item,
                native_nnm_remove_named_item,
            ),
            (
                self.well_known.get_named_item_ns,
                native_nnm_get_named_item_ns,
            ),
            (
                self.well_known.set_named_item_ns,
                native_nnm_set_named_item_ns,
            ),
            (
                self.well_known.remove_named_item_ns,
                native_nnm_remove_named_item_ns,
            ),
        ] {
            self.install_native_method(proto_id, name_sid, func, shape::PropertyAttrs::METHOD);
        }

        // `[Symbol.iterator]` — values iterator over attr wrappers.
        let iter_fn = self.create_native_function("[Symbol.iterator]", native_nnm_symbol_iterator);
        let iter_key = PropertyKey::Symbol(self.well_known_symbols.iterator);
        self.define_shaped_property(
            proto_id,
            iter_key,
            PropertyValue::Data(JsValue::Object(iter_fn)),
            shape::PropertyAttrs::METHOD,
        );
    }

    /// Allocate a `NamedNodeMap` wrapper for `owner`.
    pub(crate) fn alloc_named_node_map(&mut self, owner: Entity) -> ObjectId {
        let proto = self
            .named_node_map_prototype
            .expect("alloc_named_node_map before register_named_node_map_prototype");
        let id = self.alloc_object(Object {
            kind: ObjectKind::NamedNodeMap,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto),
            extensible: true,
        });
        self.named_node_map_states.insert(id, owner);
        id
    }
}

// -------------------------------------------------------------------------
// Brand check
// -------------------------------------------------------------------------

fn require_named_node_map_receiver(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<(ObjectId, Entity), VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'NamedNodeMap': Illegal invocation"
        )));
    };
    if !matches!(ctx.vm.get_object(id).kind, ObjectKind::NamedNodeMap) {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'NamedNodeMap': Illegal invocation"
        )));
    }
    let owner = *ctx.vm.named_node_map_states.get(&id).ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to execute '{method}' on 'NamedNodeMap': Illegal invocation"
        ))
    })?;
    Ok((id, owner))
}

// -------------------------------------------------------------------------
// Attribute-list accessors (shared by every method)
// -------------------------------------------------------------------------

/// Only the iterator snapshots all names. Individual reads borrow one entry.
fn attribute_names_snapshot(dom: &EcsDom, owner: Entity) -> Vec<elidex_plugin::DomString> {
    dom.world()
        .get::<&Attributes>(owner)
        .ok()
        .map(|attrs| attrs.iter().map(|(k, _)| k.clone()).collect())
        .unwrap_or_default()
}

/// Unbind-safe variant of [`attribute_names_snapshot`]: returns an
/// empty `Vec` when the VM has no bound `HostData`.  Required by
/// natives invoked on NamedNodeMap wrappers retained across
/// `Vm::unbind()` — `HostData::dom()` would otherwise assert
/// `is_bound()` and panic.
pub(super) fn attribute_names_snapshot_if_bound(
    ctx: &mut NativeContext<'_>,
    owner: Entity,
) -> Vec<elidex_plugin::DomString> {
    let Some(host) = ctx.host_if_bound() else {
        return Vec::new();
    };
    attribute_names_snapshot(host.dom(), owner)
}

// -------------------------------------------------------------------------
// length
// -------------------------------------------------------------------------

fn native_nnm_length_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, owner) = require_named_node_map_receiver(ctx, this, "length")?;
    // Post-unbind access returns `0` — `HostData::dom()` would
    // otherwise assert `is_bound()` and panic.
    let count = attribute_count_if_bound(ctx, owner);
    #[allow(clippy::cast_precision_loss)]
    Ok(JsValue::Number(count as f64))
}

pub(super) fn attribute_count_if_bound(ctx: &mut NativeContext<'_>, owner: Entity) -> usize {
    ctx.host_if_bound().map_or(0, |host| {
        host.dom()
            .world()
            .get::<&Attributes>(owner)
            .map_or(0, |a| a.len())
    })
}

// -------------------------------------------------------------------------
// item(index)
// -------------------------------------------------------------------------

fn native_nnm_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, owner) = require_named_node_map_receiver(ctx, this, "item")?;
    let index = match args.first() {
        Some(JsValue::Number(n)) if n.is_finite() && *n >= 0.0 => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let idx = n.trunc() as usize;
            idx
        }
        Some(v) => {
            let n = super::super::coerce::to_int32(ctx.vm, *v)?;
            if n < 0 {
                return Ok(JsValue::Null);
            }
            #[allow(clippy::cast_sign_loss)]
            let idx = n as usize;
            idx
        }
        None => return Ok(JsValue::Null),
    };
    let name = ctx.host_if_bound().and_then(|host| {
        let attrs = host.dom().world().get::<&Attributes>(owner).ok()?;
        let (name, _) = attrs.iter().nth(index)?;
        Some(name.clone())
    });
    let Some(name) = name else {
        return Ok(JsValue::Null);
    };
    let qname_sid = ctx.vm.strings.intern_dom(&name);
    let attr_id = ctx.vm.cached_or_alloc_attr_live(owner, qname_sid);
    Ok(JsValue::Object(attr_id))
}

// -------------------------------------------------------------------------
// getNamedItem / setNamedItem / removeNamedItem
// -------------------------------------------------------------------------

/// Selects how a `NamedNodeMap` lookup maps the passed name to the stored
/// attribute key. The by-qualified-name methods (`getNamedItem` /
/// `removeNamedItem`) `Resolve` through `EcsDom::resolve_attribute_qname`
/// (HTML-namespace-gated lowercase, SVG / MathML case-preserved); the
/// by-namespace+local-name methods (`getNamedItemNS` / `removeNamedItemNS`)
/// match the local name `Verbatim` — DOM §4.9.1 NS methods do NOT lowercase.
#[derive(Clone, Copy)]
enum NameLookup {
    Resolve,
    Verbatim,
}

fn native_nnm_get_named_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, owner) = require_named_node_map_receiver(ctx, this, "getNamedItem")?;
    let key_value = args.first().copied().unwrap_or(JsValue::Undefined);
    get_named_item_impl(ctx, owner, key_value, NameLookup::Resolve)
}

/// Shared body for `getNamedItem` (by qualified name) and `getNamedItemNS`
/// (by namespace + local name); `lookup` selects the name→key mapping (see
/// [`NameLookup`]).
fn get_named_item_impl(
    ctx: &mut NativeContext<'_>,
    owner: Entity,
    key_value: JsValue,
    lookup: NameLookup,
) -> Result<JsValue, VmError> {
    let key_sid = super::super::coerce::to_string(ctx.vm, key_value)?;
    let raw = ctx.vm.strings.dom_string(key_sid);
    // `Resolve` keys BOTH the `has_attribute` probe AND the wrapper cache via
    // the ONE resolved binding (§8 I-CACHE-KEY) — `getNamedItem('ID')` on an
    // HTML element finds `id`. Post-unbind: case-preserve via the non-element
    // arm (the resolver reads only the `Namespace` component, which survives
    // unbind). `Verbatim` matches the local name as passed (§4.9.1 NS path).
    let key = match lookup {
        NameLookup::Resolve => ctx.host_if_bound().map_or_else(
            || raw.clone(),
            |host| host.dom().resolve_attribute_qname(owner, &raw).into_owned(),
        ),
        NameLookup::Verbatim => raw.clone(),
    };
    // Post-unbind lookup returns null — no attribute visible.
    let exists = ctx
        .host_if_bound()
        .is_some_and(|host| host.dom().has_attribute(owner, &key));
    if !exists {
        return Ok(JsValue::Null);
    }
    // Cache key is `intern(resolved)` — the resolved form the storage lookup
    // uses, matching `nnm.item` / `[Symbol.iterator]` (which derive it from
    // the DOM-stored, already-resolved names) — the only form shared by every
    // hit / invalidation site.
    let qname_sid = ctx.vm.strings.intern_dom(&key);
    let attr_id = ctx.vm.cached_or_alloc_attr_live(owner, qname_sid);
    Ok(JsValue::Object(attr_id))
}

fn native_nnm_set_named_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, owner) = require_named_node_map_receiver(ctx, this, "setNamedItem")?;
    super::element_attrs::set_attribute_node(ctx, owner, args)
}

fn native_nnm_remove_named_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, owner) = require_named_node_map_receiver(ctx, this, "removeNamedItem")?;
    let key_value = args.first().copied().unwrap_or(JsValue::Undefined);
    remove_named_item_impl(ctx, owner, key_value, NameLookup::Resolve)
}

/// Shared body for `removeNamedItem` (by qualified name) and
/// `removeNamedItemNS` (by namespace + local name); `lookup` selects the
/// name→key mapping (see [`NameLookup`]).
fn remove_named_item_impl(
    ctx: &mut NativeContext<'_>,
    owner: Entity,
    key_value: JsValue,
    lookup: NameLookup,
) -> Result<JsValue, VmError> {
    let key_sid = super::super::coerce::to_string(ctx.vm, key_value)?;
    let raw = ctx.vm.strings.dom_string(key_sid);
    // The resolved key identifies both the wrapper and the attribute removed.
    // `Resolve` =
    // HTML-namespace-gated lowercase (by-name path); `Verbatim` = local name
    // as passed (§4.9.1 NS path — no lowercase).
    let key = match lookup {
        NameLookup::Resolve => ctx.host_if_bound().map_or_else(
            || raw.clone(),
            |host| host.dom().resolve_attribute_qname(owner, &raw).into_owned(),
        ),
        NameLookup::Verbatim => raw.clone(),
    };
    let qname = ctx.vm.strings.intern_dom(&key);
    super::element_attrs::remove_attribute_via_node(ctx, owner, &key, qname, None)
}

// -------------------------------------------------------------------------
// NS variants — Phase 2 supports null namespace only.
// -------------------------------------------------------------------------

/// Return `true` if `ns_value` is a null namespace reference
/// (`null` / `undefined` / empty string).  Any non-null namespace
/// argument is treated as an unsupported XML namespace request
/// in Phase 2 — callers map to `null` / no-op depending on the
/// operation.
fn is_null_namespace(ctx: &mut NativeContext<'_>, ns: JsValue) -> Result<bool, VmError> {
    Ok(super::dom_bridge::nullable_dom_string(ctx, ns)?
        .is_none_or(|id| ctx.vm.strings.dom_string(id).is_empty()))
}

fn native_nnm_get_named_item_ns(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, owner) = require_named_node_map_receiver(ctx, this, "getNamedItemNS")?;
    let ns = args.first().copied().unwrap_or(JsValue::Undefined);
    if !is_null_namespace(ctx, ns)? {
        return Ok(JsValue::Null);
    }
    // DOM §4.9.1 "get an attribute by namespace and local name": match the
    // local name VERBATIM — the NS methods do NOT perform the by-name path's
    // HTML-namespace qualified-name lowercasing, so on an HTML element
    // `getNamedItemNS(null, 'ID')` misses the stored lowercase `id`.
    let local = args.get(1).copied().unwrap_or(JsValue::Undefined);
    get_named_item_impl(ctx, owner, local, NameLookup::Verbatim)
}

fn native_nnm_set_named_item_ns(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // WebIDL: argument is an Attr; namespace is intrinsic to the
    // Attr itself.  Under Phase 2 every Attr has `namespaceURI =
    // null`, so this is a straight alias for `setNamedItem`.
    native_nnm_set_named_item(ctx, this, args)
}

fn native_nnm_remove_named_item_ns(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, owner) = require_named_node_map_receiver(ctx, this, "removeNamedItemNS")?;
    let ns = args.first().copied().unwrap_or(JsValue::Undefined);
    if !is_null_namespace(ctx, ns)? {
        let not_found = ctx.vm.well_known.dom_exc_not_found_error;
        return Err(VmError::dom_exception(
            not_found,
            "Failed to execute 'removeNamedItemNS' on 'NamedNodeMap': non-null namespace is not supported"
                .to_string(),
        ));
    }
    // DOM §4.9.1 by-namespace+local-name removal: match the local name
    // VERBATIM (no HTML-namespace lowercase, unlike `removeNamedItem`).
    let local = args.get(1).copied().unwrap_or(JsValue::Undefined);
    remove_named_item_impl(ctx, owner, local, NameLookup::Verbatim)
}

// -------------------------------------------------------------------------
// `[Symbol.iterator]` — values iterator over Attr wrappers.
// -------------------------------------------------------------------------

fn native_nnm_symbol_iterator(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, owner) = require_named_node_map_receiver(ctx, this, "@@iterator")?;
    let names = attribute_names_snapshot_if_bound(ctx, owner);
    let mut values = Vec::with_capacity(names.len());
    for name in names {
        let qname_sid = ctx.vm.strings.intern_dom(&name);
        let attr_id = ctx.vm.cached_or_alloc_attr_live(owner, qname_sid);
        values.push(JsValue::Object(attr_id));
    }
    let array_id = ctx.vm.create_array_object(values);
    let proto = ctx.vm.array_iterator_prototype;
    let iter_obj = ctx.vm.alloc_object(Object {
        kind: ObjectKind::ArrayIterator(super::super::value::ArrayIterState {
            array_id: Some(array_id),
            index: 0,
            kind: ARRAY_ITER_KIND_VALUES,
        }),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    Ok(JsValue::Object(iter_obj))
}

// -------------------------------------------------------------------------
// Indexed + named property access (called from `ops_element::get_element`)
// -------------------------------------------------------------------------

/// Try to resolve `nnm[key]` for a NamedNodeMap receiver.
/// Returns `Some((owner, qname_sid))` when the key is a valid
/// numeric index or a string matching an attribute name; `None`
/// when the caller should fall through to the prototype chain
/// (so `.length` / `.getNamedItem` still see the prototype
/// accessor / method).
///
/// Returns pre-wrapper data (owner Entity + qualified-name
/// `StringId`) rather than allocating the `Attr` wrapper inline.
/// `alloc_attr` mutably borrows `VmInner::attr_states`, which
/// aliases through the same `VmInner` that owns the shared
/// reborrow chain backing the caller's `&EcsDom` — splitting the
/// phases lets the caller drop the DOM borrow before allocation.
pub(crate) fn try_indexed_get(
    vm: &mut VmInner,
    dom: &EcsDom,
    id: ObjectId,
    key: JsValue,
) -> Option<(Entity, StringId)> {
    let owner = *vm.named_node_map_states.get(&id)?;
    let names = dom.world().get::<&Attributes>(owner).ok()?;

    match key {
        JsValue::Number(n) => {
            let idx = super::super::ops::try_as_array_index(n)?;
            let (name, _) = names.iter().nth(idx)?;
            let qname_sid = vm.strings.intern_dom(name);
            Some((owner, qname_sid))
        }
        JsValue::String(sid) => {
            // Canonical array-index parse (ECMA-262 §7.1.22 CanonicalNumericIndexString):
            // rejects "01" / "+1" / "1.0" so `attrs['01']` falls
            // through to attribute-name lookup rather than aliasing
            // `attrs[1]`.  Mirrors the HTMLCollection / NodeList
            // indexed-string path in `dom_collection.rs`.
            let key_units = vm.strings.get(sid);
            if let Some(idx_u32) = super::super::coerce_format::parse_array_index_u32(key_units) {
                let idx = idx_u32 as usize;
                let (name, _) = names.iter().nth(idx)?;
                let qname_sid = vm.strings.intern_dom(name);
                return Some((owner, qname_sid));
            }
            let key_str = vm.strings.dom_string(sid);
            // Bracket access uses the original ID without HTML case folding.
            (names.contains(&key_str)
                && elidex_dom_api::live_collection::supports_attribute_name(dom, owner, &key_str))
            .then_some((owner, sid))
        }
        _ => None,
    }
}
