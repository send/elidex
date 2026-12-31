//! Property lookup on a prototype chain (ECMA-262 §10.1.8, §10.1.9).

use super::value::{JsValue, ObjectId, PropertyKey, VmError};
use super::VmInner;

// ---------------------------------------------------------------------------
// Property lookup helper
// ---------------------------------------------------------------------------

/// Result of a prototype-chain property lookup.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PropertyResult {
    /// A plain data value.
    Data(JsValue),
    /// An accessor getter function that the caller must invoke.
    Getter(ObjectId),
}

impl PropertyResult {
    /// What a read of the stored property `slot` gives.
    pub(super) fn of(slot: &super::value::PropertyValue) -> Self {
        match slot {
            super::value::PropertyValue::Data(v) => Self::Data(*v),
            super::value::PropertyValue::Accessor {
                getter: Some(g), ..
            } => Self::Getter(*g),
            super::value::PropertyValue::Accessor { getter: None, .. } => {
                Self::Data(JsValue::Undefined)
            }
        }
    }
}

/// A property found on a prototype chain.
#[derive(Clone, Copy, Debug)]
pub(super) struct FoundProperty {
    pub(super) result: PropertyResult,
    pub(super) place: PropertyPlace,
}

/// Where a property was found, for the inline caches.
#[derive(Clone, Copy, Debug)]
pub(super) struct PropertyPlace {
    pub(super) holder: ObjectId,
    /// Prototype links from the start of the walk to `holder`.
    pub(super) hops: usize,
    /// The position in the named storage of `holder`. `None` for an element or
    /// the length of an array and for a virtual own property.
    pub(super) position: Option<usize>,
}

impl PropertyPlace {
    /// An own property of `holder` that is not in its named storage.
    #[cfg(feature = "engine")]
    pub(super) fn unstored_own(holder: ObjectId) -> Self {
        Self {
            holder,
            hops: 0,
            position: None,
        }
    }
}

/// Maximum prototype-chain depth walked by any VM prototype traversal
/// (property lookup, `instanceof`, iterator-protocol probing, host brand
/// checks). The canonical VM-wide limit — a hop cap that doubles as the
/// acyclicity guard, since prototype chains are acyclic in normal operation.
/// All prototype walks reference this single constant so the bound stays
/// consistent across the engine.
///
/// The walks of a write and of an index read throw
/// ([`prototype_chain_too_deep`]) when the limit stops them. The others still
/// answer as at the end of a chain: the slot `#11-vm-prototype-walk-limit`.
pub(crate) const PROTO_CHAIN_LIMIT: usize = 10_000;

/// The error of a walk that [`PROTO_CHAIN_LIMIT`] stopped while a prototype was
/// left. The limit and the message are VM-defined; the walks without this error
/// are the slot `#11-vm-prototype-walk-limit`.
pub(super) fn prototype_chain_too_deep() -> VmError {
    VmError::range_error("Prototype chain depth exceeded")
}

/// Read stored data for initialization, diagnostics and generator prototypes.
/// Script property reads use GetV, which also sees getters and host names.
pub(super) fn data_without_getters_or_host(
    vm: &VmInner,
    obj_id: ObjectId,
    key: PropertyKey,
) -> Option<JsValue> {
    match locate_property(vm, obj_id, key)?.result {
        PropertyResult::Data(value) => Some(value),
        PropertyResult::Getter(_) => None,
    }
}

/// Locate a stored property without consulting virtual host names.
pub(super) fn locate_property(
    vm: &VmInner,
    obj_id: ObjectId,
    key: PropertyKey,
) -> Option<FoundProperty> {
    let Ok(found) =
        super::ops_property::walk_property(vm, obj_id, key, PropertyResult::of, |_, _| {
            Ok::<_, std::convert::Infallible>(None)
        });
    found.map(|(result, place)| FoundProperty { result, place })
}

/// Result of looking up an inherited property on the prototype chain.
///
/// Used by `set_property_val` to implement §10.1.9 OrdinarySet:
/// - Setter: invoke the setter.
/// - WritableFalse: reject the set (TypeError in strict, silent in sloppy).
/// - AccessorNoSetter: reject the set (same as WritableFalse).
/// - None: no inherited property found; create own property.
pub(crate) enum InheritedProperty {
    #[cfg(feature = "engine")]
    InvalidTypedIndex,
    Setter(ObjectId),
    WritableFalse,
    AccessorNoSetter,
    None,
}

fn inherited_descriptor(val: &super::value::PropertyValue, writable: bool) -> InheritedProperty {
    match val {
        super::value::PropertyValue::Accessor {
            setter: Some(s), ..
        } => InheritedProperty::Setter(*s),
        super::value::PropertyValue::Accessor { setter: None, .. } => {
            InheritedProperty::AccessorNoSetter
        }
        super::value::PropertyValue::Data(_) if !writable => InheritedProperty::WritableFalse,
        super::value::PropertyValue::Data(_) => InheritedProperty::None,
    }
}

/// Look up an inherited property on an object's prototype chain (§10.1.9).
///
/// Skips the object's own properties and walks prototypes only.
pub(crate) fn find_inherited_property(
    vm: &mut VmInner,
    obj_id: ObjectId,
    key: PropertyKey,
) -> Result<InheritedProperty, VmError> {
    // Start from the prototype, not the object itself.
    let start = vm.objects[obj_id.0 as usize]
        .as_ref()
        .and_then(|o| o.prototype);
    if let PropertyKey::String(sid) = key {
        if let Some(i) = super::ops::parse_array_index_u16(vm.strings.get(sid)) {
            return Ok(match super::array_index::lookup(vm, start, i, Some(key))? {
                super::array_index::Lookup::Found(p) => inherited_descriptor(&p.slot, p.writable),
                super::array_index::Lookup::Virtual { writable: false } => {
                    InheritedProperty::WritableFalse
                }
                super::array_index::Lookup::Virtual { writable: true } => InheritedProperty::None,
                super::array_index::Lookup::Missing => InheritedProperty::None,
                #[cfg(feature = "engine")]
                super::array_index::Lookup::InvalidTypedIndex => {
                    InheritedProperty::InvalidTypedIndex
                }
            });
        }
    }
    let mut current = start;
    for _ in 0..PROTO_CHAIN_LIMIT {
        let Some(id) = current else { break };
        #[cfg(feature = "engine")]
        vm.check_window_write(id)?;
        #[cfg(feature = "engine")]
        if vm.invalid_typed_index(id, key) == Some(true) {
            return Ok(InheritedProperty::InvalidTypedIndex);
        }
        if super::virtual_own::refuses_inherited_set(vm, id) {
            return Ok(InheritedProperty::WritableFalse);
        }
        if let Some(obj) = vm.objects[id.0 as usize].as_ref() {
            if key == PropertyKey::String(vm.well_known.length) {
                if let Some((_, length_writable)) = vm.array_length_descriptor(id) {
                    return Ok(if length_writable {
                        InheritedProperty::None
                    } else {
                        InheritedProperty::WritableFalse
                    });
                }
            }
            if let Some((val, attrs)) = obj.storage.get(key, &vm.shapes) {
                return Ok(inherited_descriptor(val, attrs.writable));
            }
            current = obj.prototype;
        } else {
            current = None;
            break;
        }
    }
    if current.is_some() {
        return Err(prototype_chain_too_deep());
    }
    Ok(InheritedProperty::None)
}
