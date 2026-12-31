//! The own properties of an object that are not in its storage, one function
//! for each question that a property path asks (ECMA-262 §10.1). Each begins
//! with `has_virtual_names`, inlined into the path, since most objects have no
//! such names. Then it matches on the kind. The arms are host kinds: the
//! restricted window (HTML §7.2.3), and for all others the legacy platform
//! objects of `host/legacy_own.rs` (Web IDL §3.9).

use super::array_index::OwnKey;
use super::exotic_define::{Definition, Descriptor};
use super::host::legacy_own;
use super::value::{JsValue, ObjectId, ObjectKind, Property, PropertyKey, StringId, VmError};
use super::VmInner;

/// How far [`set`] has taken a [[Set]].
pub(super) enum SetOutcome {
    /// Not answered: the ordinary steps go on.
    Ordinary,
    /// The value is written.
    Done,
}

#[inline]
fn asked(vm: &VmInner, id: ObjectId) -> bool {
    vm.get_object(id).kind.has_virtual_names()
}

/// [[Get]] of an own name. `None` has the caller look in the storage. The
/// caller has asked for `has_virtual_names`.
#[cold]
#[inline(never)]
pub(super) fn get(
    vm: &mut VmInner,
    holder: ObjectId,
    key: PropertyKey,
) -> Result<Option<JsValue>, VmError> {
    match vm.get_object(holder).kind {
        ObjectKind::RestrictedWindow { .. } => vm.window_property(holder, key),
        _ => match key {
            PropertyKey::String(sid) => vm
                .try_host_property(holder, JsValue::String(sid))
                .transpose(),
            PropertyKey::Symbol(_) => Ok(None),
        },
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
        ObjectKind::RestrictedWindow { .. } => vm
            .to_property_key(key)
            .and_then(|key| vm.window_property(id, key))
            .transpose(),
        _ => vm.try_host_property(id, key),
    }
}

/// Whether the object has an own property `name`, without the visibility of
/// Web IDL §3.9.7: the question of its step 5.1.
#[inline]
pub(super) fn owns_name(vm: &mut VmInner, id: ObjectId, name: StringId) -> Result<bool, VmError> {
    if !asked(vm, id) {
        return Ok(false);
    }
    match vm.get_object(id).kind {
        // Step 5.1 has no step for the SecurityError of a name that is not
        // allowed (HTML §7.2.1.3.2). VM-defined: the answer is "no".
        ObjectKind::RestrictedWindow { .. } => Ok(vm
            .window_property(id, PropertyKey::String(name))
            .is_ok_and(|value| value.is_some())),
        _ => legacy_own::supports_key(vm, id, name),
    }
}

/// [[GetOwnProperty]]. `None` has the caller look in the storage.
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
        ObjectKind::RestrictedWindow { .. } => window_descriptor(vm, id, key),
        _ => legacy_own::descriptor(vm, id, key),
    }
}

/// HTML §7.2.3.5: not writable, not enumerable, configurable. A name that is
/// not allowed throws (step 7, §7.2.1.3.2).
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

/// [[OwnPropertyKeys]]. `None` has the caller list the storage.
#[inline]
pub(super) fn keys(vm: &mut VmInner, id: ObjectId) -> Result<Option<Vec<OwnKey>>, VmError> {
    if !asked(vm, id) {
        return Ok(None);
    }
    match vm.get_object(id).kind {
        // HTML §7.2.1.3.7.
        ObjectKind::RestrictedWindow { .. } => Ok(Some(
            vm.window_keys().into_iter().map(OwnKey::Named).collect(),
        )),
        _ => legacy_own::keys(vm, id).map(Some),
    }
}

/// [[Delete]]. `None` leaves it to the ordinary steps.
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
        ObjectKind::RestrictedWindow { .. } => Ok(None),
        _ => legacy_own::try_delete(vm, id, key),
    }
}

/// [[DefineOwnProperty]].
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
        ObjectKind::RestrictedWindow { .. } => Ok(Definition::Ordinary),
        _ => {
            let data = desc.value.is_some() || desc.writable.is_some();
            let value = data.then_some(desc.value.unwrap_or(JsValue::Undefined));
            legacy_own::try_define(vm, id, key, value)
        }
    }
}

/// [[Set]] with the object as the target.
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
        ObjectKind::RestrictedWindow { .. } => Ok(SetOutcome::Ordinary),
        _ => Ok(
            if legacy_own::try_set_index(vm, id, key, value, same_receiver)? {
                SetOutcome::Done
            } else {
                SetOutcome::Ordinary
            },
        ),
    }
}

/// [[Set]] with the object as a prototype, for an index: whether the property
/// that it has there is writable. `None` when it has none.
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
        ObjectKind::RestrictedWindow { .. } => Ok(None),
        _ => legacy_own::index_for_set(vm, holder, index),
    }
}
