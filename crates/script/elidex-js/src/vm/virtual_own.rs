//! The own properties of an object that are not in its storage, one function
//! for each question that a property path asks (ECMA-262 §10.1). Each begins
//! with `has_virtual_names`, inlined into the path, since most objects have no
//! such names. Then it matches on the kind. The arms are the module namespace
//! (ECMA-262 §10.4.6) and, in `engine` builds, the restricted window (HTML
//! §7.2.3), and for all others the legacy platform objects of
//! `host/legacy_own.rs` (Web IDL §3.9).

use super::array_index::OwnKey;
use super::exotic_define::{Definition, Descriptor};
#[cfg(feature = "engine")]
use super::host::legacy_own;
use super::value::{JsValue, ObjectId, ObjectKind, Property, PropertyKey, StringId, VmError};
use super::VmInner;

/// How far [`set`] has taken a `[[Set]]`.
pub(super) enum SetOutcome {
    /// Not answered: the ordinary steps go on.
    Ordinary,
    /// The value is written.
    #[cfg_attr(not(feature = "engine"), allow(dead_code))]
    Done,
    /// The answer of `[[Set]]` is false.
    Refused,
}

#[inline]
fn asked(vm: &VmInner, id: ObjectId) -> bool {
    vm.get_object(id).kind.has_virtual_names()
}

/// `[[Get]]` of an own name. `None` has the caller look in the storage. The
/// caller has asked for `has_virtual_names`.
#[cold]
#[inline(never)]
pub(super) fn get(
    vm: &mut VmInner,
    holder: ObjectId,
    key: PropertyKey,
) -> Result<Option<JsValue>, VmError> {
    match vm.get_object(holder).kind {
        ObjectKind::ModuleNamespace(_) => match key {
            PropertyKey::String(name) => vm.namespace_get(holder, name),
            PropertyKey::Symbol(_) => Ok(None),
        },
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => vm.window_property(holder, key),
        #[cfg(feature = "engine")]
        _ => match key {
            PropertyKey::String(sid) => vm
                .try_host_property(holder, JsValue::String(sid))
                .transpose(),
            PropertyKey::Symbol(_) => Ok(None),
        },
        #[cfg(not(feature = "engine"))]
        _ => Ok(None),
    }
}

/// `[[HasProperty]]`, own names only. A namespace reads no value.
pub(super) fn has(vm: &mut VmInner, holder: ObjectId, key: PropertyKey) -> Result<bool, VmError> {
    match vm.get_object(holder).kind {
        ObjectKind::ModuleNamespace(_) => Ok(matches!(
            key,
            PropertyKey::String(name) if vm.namespace_export(holder, name).is_some()
        )),
        _ => Ok(get(vm, holder, key)?.is_some()),
    }
}

/// [`get`] for a key that is not converted to a property key.
#[inline]
pub(super) fn get_element(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
) -> Option<Result<JsValue, VmError>> {
    if !asked(vm, id) {
        return None;
    }
    match vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(_) => vm.namespace_get_element(id, key).transpose(),
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => vm
            .to_property_key(key)
            .and_then(|key| vm.window_property(id, key))
            .transpose(),
        #[cfg(feature = "engine")]
        _ => vm.try_host_property(id, key),
        #[cfg(not(feature = "engine"))]
        _ => None,
    }
}

/// Whether the object has an own property `name`, without the visibility of
/// Web IDL §3.9.7: the question of its step 5.1.
#[cfg_attr(not(feature = "engine"), allow(dead_code))]
#[inline]
pub(super) fn owns_name(vm: &mut VmInner, id: ObjectId, name: StringId) -> Result<bool, VmError> {
    if !asked(vm, id) {
        return Ok(false);
    }
    match vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(_) => Ok(vm.namespace_export(id, name).is_some()),
        // Step 5.1 has no step for the SecurityError of a name that is not
        // allowed (HTML §7.2.1.3.2). VM-defined: the answer is "no".
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => Ok(vm
            .window_property(id, PropertyKey::String(name))
            .is_ok_and(|value| value.is_some())),
        #[cfg(feature = "engine")]
        _ => legacy_own::supports_key(vm, id, name),
        #[cfg(not(feature = "engine"))]
        _ => Ok(false),
    }
}

/// `[[GetOwnProperty]]`. `None` has the caller look in the storage.
#[inline]
pub(super) fn own_property(
    vm: &mut VmInner,
    id: ObjectId,
    key: OwnKey,
) -> Result<Option<Property>, VmError> {
    if !asked(vm, id) {
        return Ok(None);
    }
    match vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(_) => match key.materialize(vm) {
            PropertyKey::String(name) => vm.namespace_own_property(id, name),
            PropertyKey::Symbol(_) => Ok(None),
        },
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => window_descriptor(vm, id, key),
        #[cfg(feature = "engine")]
        _ => legacy_own::descriptor(vm, id, key),
        #[cfg(not(feature = "engine"))]
        _ => Ok(None),
    }
}

/// HTML §7.2.3.5: not writable, not enumerable, configurable. A name that is
/// not allowed throws (step 7, §7.2.1.3.2).
#[cfg(feature = "engine")]
fn window_descriptor(
    vm: &mut VmInner,
    id: ObjectId,
    key: OwnKey,
) -> Result<Option<Property>, VmError> {
    let key = key.materialize(vm);
    Ok(vm.window_property(id, key)?.map(|value| Property {
        configurable: true,
        ..Property::builtin(value)
    }))
}

/// `[[OwnPropertyKeys]]`. `None` has the caller list the storage.
#[inline]
pub(super) fn keys(vm: &mut VmInner, id: ObjectId) -> Result<Option<Vec<OwnKey>>, VmError> {
    if !asked(vm, id) {
        return Ok(None);
    }
    match vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(_) => Ok(Some(vm.namespace_keys(id))),
        // HTML §7.2.1.3.7.
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => Ok(Some(
            vm.window_keys().into_iter().map(OwnKey::Named).collect(),
        )),
        #[cfg(feature = "engine")]
        _ => legacy_own::keys(vm, id).map(Some),
        #[cfg(not(feature = "engine"))]
        _ => Ok(None),
    }
}

/// `[[Delete]]`. `None` leaves it to the ordinary steps.
#[inline]
pub(super) fn delete(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
) -> Result<Option<bool>, VmError> {
    if !asked(vm, id) {
        return Ok(None);
    }
    match vm.get_object(id).kind {
        // §10.4.6.10 steps 2 to 4.
        ObjectKind::ModuleNamespace(_) => Ok(match key {
            PropertyKey::String(name) => Some(vm.namespace_export(id, name).is_none()),
            PropertyKey::Symbol(_) => None,
        }),
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => Ok(None),
        #[cfg(feature = "engine")]
        _ => legacy_own::try_delete(vm, id, key),
        #[cfg(not(feature = "engine"))]
        _ => Ok(None),
    }
}

/// `[[DefineOwnProperty]]`.
#[inline]
pub(super) fn define(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
    desc: &Descriptor,
) -> Result<Definition, VmError> {
    if !asked(vm, id) {
        return Ok(Definition::Ordinary);
    }
    match vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(_) => match key {
            PropertyKey::String(name) => vm.namespace_define(id, name, desc),
            PropertyKey::Symbol(_) => Ok(Definition::Ordinary),
        },
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => Ok(Definition::Ordinary),
        #[cfg(feature = "engine")]
        _ => {
            let data = desc.value.is_some() || desc.writable.is_some();
            let value = data.then_some(desc.value.unwrap_or(JsValue::Undefined));
            legacy_own::try_define(vm, id, key, value)
        }
        #[cfg(not(feature = "engine"))]
        _ => Ok(Definition::Ordinary),
    }
}

/// `[[Set]]` with the object as the target.
#[cfg_attr(not(feature = "engine"), allow(unused_variables))]
#[inline]
pub(super) fn set(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
    value: JsValue,
    same_receiver: bool,
) -> Result<SetOutcome, VmError> {
    if !asked(vm, id) {
        return Ok(SetOutcome::Ordinary);
    }
    match vm.get_object(id).kind {
        // §10.4.6.9.
        ObjectKind::ModuleNamespace(_) => Ok(SetOutcome::Refused),
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => Ok(SetOutcome::Ordinary),
        #[cfg(feature = "engine")]
        _ => Ok(
            if legacy_own::try_set_index(vm, id, key, value, same_receiver)? {
                SetOutcome::Done
            } else {
                SetOutcome::Ordinary
            },
        ),
        #[cfg(not(feature = "engine"))]
        _ => Ok(SetOutcome::Ordinary),
    }
}

/// `[[Set]]` with the object as a prototype, for a named key: whether its
/// `[[Set]]` answers false whatever it has (§10.1.9.2 step 1.b, §10.4.6.9).
pub(super) fn refuses_inherited_set(vm: &VmInner, holder: ObjectId) -> bool {
    matches!(vm.get_object(holder).kind, ObjectKind::ModuleNamespace(_))
}

/// `[[Set]]` with the object as a prototype, for an index: whether the property
/// that it has there is writable. `None` when it has none.
#[cfg_attr(not(feature = "engine"), allow(unused_variables))]
#[inline]
pub(super) fn index_for_set(
    vm: &mut VmInner,
    holder: ObjectId,
    index: usize,
) -> Result<Option<bool>, VmError> {
    if !asked(vm, holder) {
        return Ok(None);
    }
    match vm.get_object(holder).kind {
        ObjectKind::ModuleNamespace(_) => Ok(Some(false)),
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => Ok(None),
        #[cfg(feature = "engine")]
        _ => legacy_own::index_for_set(vm, holder, index),
        #[cfg(not(feature = "engine"))]
        _ => Ok(None),
    }
}
