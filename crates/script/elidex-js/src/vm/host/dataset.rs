//! `DOMStringMap.prototype` intrinsic + `HTMLElement.dataset`
//! accessor plumbing (WHATWG HTML §3.2.6 / Web IDL §3.9).
//!
//! Thin binding to the engine-independent
//! `elidex_dom_api::element::attrs` dataset handlers
//! (`dataset.get` / `dataset.set` / `dataset.delete` /
//! `dataset.keys`).  The `data-*` ↔ camelCase conversion lives in
//! the handler crate (`camel_to_data_attr` / `data_attr_to_camel`);
//! this file only routes the named-property exotic
//! \[\[Get\]\] / \[\[Set\]\] / \[\[Delete\]\] / \[\[OwnPropertyKeys\]\] traps to the
//! handler dispatch.
//!
//! ## Backing state
//!
//! [`ObjectKind::DOMStringMap`] carries the owner `Entity` inline
//! (`entity_bits`); there is no per-wrapper side table.  Identity
//! is preserved by interning under `WrapperKind::Dataset` keyed by
//! the owner `Entity`.
//!
//! ## Named-property exotic dispatch
//!
//! The four traps land at four different VM dispatch sites:
//!
//! - `[[Get]]` — `ops_element::get_element` — [`try_get`]
//! - `[[Set]]` — `ops_element::set_element` — [`try_set`]
//! - `[[Delete]]` — `ops_property::try_delete_property` — [`try_delete`]
//! - `[[OwnPropertyKeys]]` / for-in — `coerce_format::collect_own_keys_es_order`
//!   + `dispatch_iter::op_for_in_iterator` — [`collect_keys`]
//!
//! Each helper returns `None` when the receiver is not a
//! `DOMStringMap` (so the dispatch site falls through to ordinary
//! property semantics for non-string keys / Symbol keys / etc.) and
//! `Some(_)` to short-circuit the trap.

#![cfg(feature = "engine")]

use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, VmError,
};
use super::super::wrapper_intern::{WrapperKey, WrapperKind};
use super::super::VmInner;
use super::dom_bridge::invoke_dom_api;

use elidex_ecs::Entity;

impl VmInner {
    /// Allocate `DOMStringMap.prototype` chained to `Object.prototype`.
    /// The prototype carries no own members — every named-property
    /// access dispatches via `ObjectKind` in the four trap sites.
    pub(in crate::vm) fn register_dom_string_map_prototype(&mut self) {
        let obj_proto = self.object_prototype;
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: obj_proto,
            extensible: true,
        });
        self.dom_string_map_prototype = Some(proto_id);
    }

    /// Allocate a `DOMStringMap` wrapper for `owner`, caching by
    /// `owner` so `el.dataset === el.dataset` (WHATWG HTML §3.2.6).
    pub(crate) fn alloc_or_cached_dataset(&mut self, owner: Entity) -> ObjectId {
        self.intern_wrapper(WrapperKey::entity(owner, WrapperKind::Dataset), |vm| {
            let proto = vm
                .dom_string_map_prototype
                .expect("alloc_or_cached_dataset before register_dom_string_map_prototype");
            vm.alloc_object(Object {
                kind: ObjectKind::DOMStringMap {
                    entity_bits: owner.to_bits().get(),
                },
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: Some(proto),
                extensible: true,
            })
        })
    }
}

// ---------------------------------------------------------------------------
// Trap helpers — one per named-property-exotic operation.
// ---------------------------------------------------------------------------

fn entity_from_id(vm: &VmInner, id: ObjectId) -> Option<Entity> {
    let ObjectKind::DOMStringMap { entity_bits } = vm.get_object(id).kind else {
        return None;
    };
    Entity::from_bits(entity_bits)
}

use super::named_property_exotic::{coerce_key_or_none, visible_for_get};

/// `[[HasProperty]]` trap (Web IDL §3.9 named-property exotic).
/// Returns `Some(true)` when the key names a present `data-*`
/// attribute (so `'fooBar' in el.dataset` is true after
/// `el.setAttribute('data-foo-bar', _)`).  Returns `None` in every
/// other case — Symbol / non-coercible keys, absent `data-*` keys,
/// and post-unbind — so the dispatch site falls through to the
/// ordinary `[[HasProperty]]` / prototype walk.
pub(crate) fn try_has(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
) -> Option<Result<bool, VmError>> {
    try_get(vm, id, key).map(|result| result.map(|_| true))
}

/// `[[Get]]` trap (Web IDL §3.9 named-property getter).  Returns
/// `Some(Ok(value))` only when the key names a present `data-*`
/// attribute — `dataset.fooBar` with `data-foo-bar` set.  Returns
/// `None` for Symbol keys, non-string non-numeric keys, and string
/// keys that miss the `data-*` set, so the dispatch site falls
/// through to the ordinary \[\[Get\]\] / prototype-chain walk.
///
/// HTML #domstringmap overrides inherited keys when the attribute exists.
pub(crate) fn try_get(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
) -> Option<Result<JsValue, VmError>> {
    let entity = entity_from_id(vm, id)?;
    let sid = match coerce_key_or_none(vm, key)? {
        Ok(sid) => sid,
        Err(e) => return Some(Err(e)),
    };
    match visible_for_get(vm, id, sid) {
        Ok(false) => return None,
        Err(e) => return Some(Err(e)),
        Ok(true) => {}
    }
    if !vm.is_bound() {
        return None;
    }
    let mut ctx = NativeContext::new_call(vm);
    let result = invoke_dom_api(&mut ctx, "dataset.get", entity, &[JsValue::String(sid)]);
    match result {
        Ok(JsValue::Undefined) => None,
        Ok(v) => Some(Ok(v)),
        Err(e) => Some(Err(e)),
    }
}

/// `[[Set]]` trap.  Symbol keys fall through; string keys route to
/// `dataset.set` after ToString-coercing the value.  Numeric keys
/// are stringified and routed too — same rationale as `try_get`.
pub(crate) fn try_set(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
    value: JsValue,
) -> Option<Result<(), VmError>> {
    let entity = entity_from_id(vm, id)?;
    let key_sid = match coerce_key_or_none(vm, key)? {
        Ok(sid) => sid,
        Err(e) => return Some(Err(e)),
    };
    // Web IDL §3.9.2 step 1.2. Only the receiver invokes its setter.
    let val_sid = match super::super::coerce::to_string(vm, value) {
        Ok(sid) => sid,
        Err(e) => return Some(Err(e)),
    };
    if !vm.is_bound() {
        return Some(Ok(()));
    }
    let mark = vm.element_queue_length();
    let result = invoke_dom_api(
        &mut NativeContext::new_call(vm),
        "dataset.set",
        entity,
        &[JsValue::String(key_sid), JsValue::String(val_sid)],
    );
    let thrown = result
        .as_ref()
        .map_or_else(VmError::thrown_value, |_| JsValue::Undefined);
    vm.leave_element_queue(mark, &[JsValue::Object(id), value, thrown]);
    Some(result.map(|_| ()))
}

/// Web IDL §3.9.4 step 2 invokes the deleter only for visible names.
pub(crate) fn try_delete(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
) -> Option<Result<bool, VmError>> {
    let entity = entity_from_id(vm, id)?;
    let key_sid = match coerce_key_or_none(vm, key)? {
        Ok(sid) => sid,
        Err(e) => return Some(Err(e)),
    };
    match try_has(vm, id, JsValue::String(key_sid))? {
        Ok(true) => {}
        Ok(false) => return None,
        Err(e) => return Some(Err(e)),
    }
    let mark = vm.element_queue_length();
    let result = invoke_dom_api(
        &mut NativeContext::new_call(vm),
        "dataset.delete",
        entity,
        &[JsValue::String(key_sid)],
    );
    let thrown = result
        .as_ref()
        .map_or_else(VmError::thrown_value, |_| JsValue::Undefined);
    vm.leave_element_queue(mark, &[JsValue::Object(id), thrown]);
    Some(result.map(|_| true))
}

/// Collect the supported property names (camelCase keys backing
/// `data-*` attributes) for a DOMStringMap receiver.  Returns
/// `None` when `id` is not a DOMStringMap.  The handler returns the
/// keys terminated by `\0`; this helper splits and re-interns each
/// segment as a `StringId` so the OwnPropertyKeys / for-in dispatch
/// sites can iterate without re-parsing.
pub(crate) fn collect_keys(
    vm: &mut VmInner,
    id: ObjectId,
) -> Option<Result<Vec<super::super::value::StringId>, VmError>> {
    let entity = entity_from_id(vm, id)?;
    if !vm.is_bound() {
        return Some(Ok(Vec::new()));
    }
    let mut ctx = NativeContext::new_call(vm);
    let result = invoke_dom_api(&mut ctx, "dataset.keys", entity, &[]);
    Some(result.and_then(|raw| match raw {
        JsValue::String(sid) => {
            let joined = vm.strings.dom_string(sid);
            let keys: Vec<_> = elidex_dom_api::decode_dataset_keys(&joined)
                .map(|key| vm.strings.intern_dom(&key))
                .collect();
            Ok(keys)
        }
        _ => Err(VmError::type_error(
            "DOMStringMap dataset.keys must return a string",
        )),
    }))
}
