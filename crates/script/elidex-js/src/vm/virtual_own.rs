//! The own properties of an object that are not in its storage, one function
//! for each question that a property path asks (ECMA-262 §10.1). Each begins
//! with a match on the kind. The arms are the module namespace (ECMA-262
//! §10.4.6) and, in `engine` builds, the legacy platform objects of
//! `host/legacy_own.rs` (Web IDL §3.9) and the restricted window (HTML §7.2.3).

use super::array_index::OwnKey;
use super::exotic_define::{Definition, Descriptor};
#[cfg(feature = "engine")]
use super::host::legacy_own;
use super::value::{JsValue, ObjectId, ObjectKind, Property, PropertyKey, StringId, VmError};
use super::VmInner;

/// How far [`set`] has taken a [[Set]].
pub(super) enum SetOutcome {
    /// Not answered: the ordinary steps go on.
    Ordinary,
    /// The value is written.
    #[cfg_attr(not(feature = "engine"), allow(dead_code))]
    Done,
    /// The answer of [[Set]] is false.
    Refused,
}

/// [[Get]] of an own name. `None` has the caller look in the storage.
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

/// [[HasProperty]], own names only. A namespace reads no value.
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
pub(super) fn get_element(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
) -> Option<Result<JsValue, VmError>> {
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
pub(super) fn owns_name(vm: &mut VmInner, id: ObjectId, name: StringId) -> Result<bool, VmError> {
    match &vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(namespace) => Ok(namespace.export(name).is_some()),
        // Step 5.1 has no step for the SecurityError of a name that is not
        // allowed (HTML §7.2.1.3.2). VM-defined: the answer is "no".
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => Ok(vm
            .window_property(id, PropertyKey::String(name))
            .is_ok_and(|value| value.is_some())),
        #[cfg(feature = "engine")]
        kind if legacy_own::supports(kind) => legacy_own::supports_key(vm, id, name),
        _ => Ok(false),
    }
}

/// [[GetOwnProperty]]. `None` has the caller look in the storage.
pub(super) fn own_property(
    vm: &mut VmInner,
    id: ObjectId,
    key: OwnKey,
) -> Result<Option<Property>, VmError> {
    match &vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(_) => match key.materialize(vm) {
            PropertyKey::String(name) => vm.namespace_own_property(id, name),
            PropertyKey::Symbol(_) => Ok(None),
        },
        // HTML §7.2.3.5: not writable, not enumerable, configurable. A name
        // that is not allowed throws (step 7, §7.2.1.3.2).
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => {
            let key = key.materialize(vm);
            Ok(vm.window_property(id, key)?.map(|value| Property {
                configurable: true,
                ..Property::builtin(value)
            }))
        }
        #[cfg(feature = "engine")]
        kind if legacy_own::supports(kind) => legacy_own::descriptor(vm, id, key),
        _ => Ok(None),
    }
}

/// [[OwnPropertyKeys]]. `None` has the caller list the storage.
pub(super) fn keys(vm: &mut VmInner, id: ObjectId) -> Result<Option<Vec<OwnKey>>, VmError> {
    match &vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(_) => Ok(Some(vm.namespace_keys(id))),
        // HTML §7.2.1.3.7.
        #[cfg(feature = "engine")]
        ObjectKind::RestrictedWindow { .. } => Ok(Some(
            vm.window_keys().into_iter().map(OwnKey::Named).collect(),
        )),
        #[cfg(feature = "engine")]
        kind if legacy_own::supports(kind) => legacy_own::keys(vm, id).map(Some),
        _ => Ok(None),
    }
}

/// [[Delete]]. `None` leaves it to the ordinary steps.
pub(super) fn delete(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
) -> Result<Option<bool>, VmError> {
    match &vm.get_object(id).kind {
        // §10.4.6.10 steps 2 to 4.
        ObjectKind::ModuleNamespace(namespace) => Ok(match key {
            PropertyKey::String(name) => Some(namespace.export(name).is_none()),
            PropertyKey::Symbol(_) => None,
        }),
        #[cfg(feature = "engine")]
        kind if legacy_own::supports(kind) => legacy_own::try_delete(vm, id, key),
        _ => Ok(None),
    }
}

/// [[DefineOwnProperty]].
pub(super) fn define(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
    desc: &Descriptor,
) -> Result<Definition, VmError> {
    match &vm.get_object(id).kind {
        ObjectKind::ModuleNamespace(_) => match key {
            PropertyKey::String(name) => vm.namespace_define(id, name, desc),
            PropertyKey::Symbol(_) => Ok(Definition::Ordinary),
        },
        #[cfg(feature = "engine")]
        kind if legacy_own::supports(kind) => {
            let data = desc.value.is_some() || desc.writable.is_some();
            let value = data.then_some(desc.value.unwrap_or(JsValue::Undefined));
            legacy_own::try_define(vm, id, key, value)
        }
        _ => Ok(Definition::Ordinary),
    }
}

/// [[Set]] with the object as the target.
#[cfg_attr(not(feature = "engine"), allow(unused_variables))]
pub(super) fn set(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
    value: JsValue,
    same_receiver: bool,
) -> Result<SetOutcome, VmError> {
    match &vm.get_object(id).kind {
        // §10.4.6.9.
        ObjectKind::ModuleNamespace(_) => Ok(SetOutcome::Refused),
        #[cfg(feature = "engine")]
        kind if legacy_own::supports(kind) => Ok(
            if legacy_own::try_set_index(vm, id, key, value, same_receiver)? {
                SetOutcome::Done
            } else {
                SetOutcome::Ordinary
            },
        ),
        _ => Ok(SetOutcome::Ordinary),
    }
}

/// [[Set]] with the object as a prototype, for a named key: whether its
/// [[Set]] answers false whatever it has (§10.1.9.2 step 1.b, §10.4.6.9).
pub(super) fn refuses_inherited_set(vm: &VmInner, holder: ObjectId) -> bool {
    matches!(vm.get_object(holder).kind, ObjectKind::ModuleNamespace(_))
}

/// [[Set]] with the object as a prototype, for an index: whether the property
/// that it has there is writable. `None` when it has none.
#[cfg_attr(not(feature = "engine"), allow(unused_variables))]
pub(super) fn index_for_set(
    vm: &mut VmInner,
    holder: ObjectId,
    index: usize,
) -> Result<Option<bool>, VmError> {
    match &vm.get_object(holder).kind {
        ObjectKind::ModuleNamespace(_) => Ok(Some(false)),
        #[cfg(feature = "engine")]
        kind if legacy_own::supports(kind) => legacy_own::index_for_set(vm, holder, index),
        _ => Ok(None),
    }
}
