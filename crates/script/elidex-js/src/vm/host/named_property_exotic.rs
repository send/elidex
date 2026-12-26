//! Shared helpers for Web IDL §3.9 named-property exotic dispatch.
//!
//! Wrapper types like `DOMStringMap` (`HTMLElement.dataset`) and
//! `Storage` (`localStorage` / `sessionStorage`) implement the named-
//! property exotic protocol: a string-keyed \[\[Get\]\] / \[\[Set\]\] /
//! \[\[Delete\]\] / \[\[HasProperty\]\] / \[\[OwnPropertyKeys\]\] trap that maps
//! supported names to backing storage (data attributes / origin
//! storage / etc.).  The mechanical pieces — string-key coercion that
//! falls through for Symbol keys, prototype-chain shadowing per
//! WebIDL non-`[LegacyOverrideBuiltIns]` semantics, and the bound-
//! state guard for trap helpers that reach into engine-bound state —
//! are identical across implementations and live here so each
//! wrapper module stays focused on its backing-store dispatch.

#![cfg(feature = "engine")]

use super::super::value::{JsValue, ObjectId, ObjectKind, PropertyKey, StringId, VmError};
use super::super::VmInner;

/// Named traps only process strings. Indexed access can still carry a
/// numeric key to avoid interning ordinary array indices.
pub(in crate::vm) fn coerce_key_or_none(
    vm: &mut VmInner,
    key: JsValue,
) -> Option<Result<StringId, VmError>> {
    match key {
        JsValue::String(sid) => Some(Ok(sid)),
        JsValue::Symbol(_) => None,
        _ => match vm.to_property_key(key) {
            Ok(PropertyKey::String(sid)) => Some(Ok(sid)),
            Ok(PropertyKey::Symbol(_)) => None,
            Err(e) => Some(Err(e)),
        },
    }
}

/// Web IDL #dfn-named-property-visibility, steps 2–5. Callers check
/// support separately. HTML DOMStringMap has `[LegacyOverrideBuiltIns]`,
/// whereas DOM NamedNodeMap and HTMLCollection do not.
pub(in crate::vm) fn visible_for_get(
    vm: &mut VmInner,
    id: ObjectId,
    sid: StringId,
) -> Result<bool, VmError> {
    let obj = vm.get_object(id);
    if obj
        .storage
        .get(PropertyKey::String(sid), &vm.shapes)
        .is_some()
    {
        return Ok(false);
    }
    Ok(
        matches!(obj.kind, ObjectKind::DOMStringMap { .. })
            || !key_on_prototype_chain(vm, id, sid)?,
    )
}

/// Web IDL §3.9.7 step 5. A supported name hidden by a higher own
/// property also blocks the receiver: either way some prototype owns
/// the key. Inspect raw support to avoid recursively walking the chain.
pub(super) fn key_on_prototype_chain(
    vm: &mut VmInner,
    receiver_id: ObjectId,
    sid: StringId,
) -> Result<bool, VmError> {
    let key = PropertyKey::String(sid);
    let mut current = vm.get_object(receiver_id).prototype;
    while let Some(id) = current {
        let proto = vm.get_object(id);
        current = proto.prototype;
        let legacy = super::legacy_own::supports(&proto.kind);
        if (sid == vm.well_known.length
            && matches!(
                proto.kind,
                ObjectKind::Array { .. } | ObjectKind::StringWrapper(_)
            ))
            || super::super::array_index::own_property(vm, id, key).is_some()
            || (legacy && super::legacy_own::supports_key(vm, id, sid)?)
        {
            return Ok(true);
        }
    }
    Ok(false)
}
