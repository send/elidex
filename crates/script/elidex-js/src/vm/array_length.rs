//! ECMA-262 §10.4.2.4 ArraySetLength. The vector includes holes and
//! is the only length. The length descriptor never enters named storage.

use super::coerce::{to_number, to_uint32};
use super::natives_array::{check_len, index_to_number};
use super::object_kind::ElementIntegrity;
use super::ops::parse_array_index_u16;
use super::value::{JsValue, ObjectId, ObjectKind, PropertyKey, VmError};
use super::VmInner;

impl ObjectKind {
    pub(super) fn array_len(&self) -> Option<usize> {
        match self {
            Self::Array { elements, .. } => Some(elements.len()),
            _ => None,
        }
    }
    pub(super) fn frozen_elements(&self) -> bool {
        matches!(
            self,
            Self::Array {
                element_integrity: ElementIntegrity::Frozen,
                ..
            }
        )
    }

    pub(crate) fn array(elements: Vec<JsValue>) -> Self {
        Self::Array {
            elements,
            length_writable: true,
            element_integrity: ElementIntegrity::Ordinary,
            indexed_descriptors: 0,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum LengthWrite {
    Set(JsValue),
    Define {
        value: Option<JsValue>,
        writable: Option<bool>,
        invalid_attrs: bool,
    },
    // Internal Set with an already validated integer, e.g. push.
    Resize(usize),
}

fn read_only() -> VmError {
    VmError::type_error("Cannot redefine array length")
}

impl VmInner {
    pub(super) fn is_array_length(&self, id: ObjectId, key: PropertyKey) -> bool {
        key == PropertyKey::String(self.well_known.length)
            && matches!(self.get_object(id).kind, ObjectKind::Array { .. })
    }

    // §10.4.2.4 steps 3–6. The first conversion may detach the value
    // from its owner. Keep it and the receiver alive across both calls.
    #[allow(clippy::float_cmp)]
    fn length_number(&mut self, id: ObjectId, value: JsValue) -> Result<usize, VmError> {
        let mut roots = self.push_stack_scope();
        roots.stack.extend([JsValue::Object(id), value]);
        let n = to_uint32(&mut roots, value)?;
        if f64::from(n) != to_number(&mut roots, value)? {
            return Err(VmError::range_error("Invalid array length"));
        }
        Ok(n as usize)
    }

    pub(super) fn array_set_length(
        &mut self,
        id: ObjectId,
        write: LengthWrite,
    ) -> Result<(), VmError> {
        // Ordinary Set rejects a non-writable property before conversion.
        let was_locked = matches!(
            self.get_object(id).kind,
            ObjectKind::Array {
                length_writable: false,
                ..
            }
        );
        let (requested, writable) = match write {
            LengthWrite::Define {
                value,
                writable,
                invalid_attrs,
            } => {
                let n = value.map(|v| self.length_number(id, v)).transpose()?;
                if invalid_attrs {
                    return Err(read_only());
                }
                (n, writable)
            }
            _ if was_locked => return Err(read_only()),
            LengthWrite::Set(v) => (Some(self.length_number(id, v)?), None),
            LengthWrite::Resize(n) => (Some(n), None),
        };
        let ObjectKind::Array {
            elements,
            length_writable,
            element_integrity,
            indexed_descriptors,
        } = &self.get_object(id).kind
        else {
            return Err(VmError::type_error("Expected array"));
        };
        let old = elements.len();
        let new = requested.unwrap_or(old);
        if !length_writable && (writable == Some(true) || new != old) {
            return Err(read_only());
        }
        // CS #11-vm-array-index-property-single-store stage 4b will represent
        // sparse lengths. Check before reserving even one hole.
        if new > old {
            check_len(new)?;
        }
        let mut actual = new;
        if new < old {
            if *element_integrity != ElementIntegrity::Ordinary {
                if let Some(last) = elements[new..].iter().rposition(|v| !v.is_empty()) {
                    actual = new + last + 1;
                }
            }
            if *indexed_descriptors != 0 {
                actual = self.delete_array_tail(id, actual, old);
            }
        } else if new > elements.capacity() {
            self.reserve_array_growth(id, new, elements.capacity())?;
        }
        let ObjectKind::Array {
            elements,
            length_writable,
            ..
        } = &mut self.get_object_mut(id).kind
        else {
            unreachable!()
        };
        // Retain capacity across length=0/refill. The GC allocation
        // counter tracks newly reserved bytes, not live element count.
        elements.resize(actual, JsValue::Empty);
        if writable == Some(false) {
            *length_writable = false;
        }
        if actual != new {
            return Err(VmError::type_error("Cannot delete array element"));
        }
        Ok(())
    }

    // Charge before reserving. Only alloc_object may collect: bytecode
    // can hold popped operands in Rust locals across a length write.
    fn reserve_array_growth(
        &mut self,
        id: ObjectId,
        new: usize,
        capacity: usize,
    ) -> Result<(), VmError> {
        let target = new.max((capacity * 2).clamp(4, super::ops::DENSE_ARRAY_LEN_LIMIT - 1));
        let bytes = (target - capacity) * size_of::<JsValue>();
        let before = self.gc_bytes_since_last;
        self.gc_bytes_since_last = before.saturating_add(bytes);
        let ObjectKind::Array { elements, .. } = &mut self.get_object_mut(id).kind else {
            unreachable!()
        };
        if elements.try_reserve_exact(target - elements.len()).is_err() {
            self.gc_bytes_since_last = before;
            return Err(VmError::range_error("Array allocation failed"));
        }
        let extra = (elements.capacity() - target) * size_of::<JsValue>();
        self.gc_bytes_since_last = self.gc_bytes_since_last.saturating_add(extra);
        Ok(())
    }

    pub(super) fn array_index_key(&self, id: ObjectId, key: PropertyKey) -> Option<usize> {
        if !matches!(self.get_object(id).kind, ObjectKind::Array { .. }) {
            return None;
        }
        let PropertyKey::String(s) = key else {
            return None;
        };
        parse_array_index_u16(self.strings.get(s))
    }

    // Until the single store lands, a redefinition can leave an older
    // dense value under a named data or accessor descriptor.
    pub(super) fn dense_index(&self, id: ObjectId, i: usize) -> Option<JsValue> {
        let obj = self.get_object(id);
        let ObjectKind::Array {
            elements,
            indexed_descriptors,
            ..
        } = &obj.kind
        else {
            return None;
        };
        let v = *elements.get(i)?;
        if v.is_empty()
            || (*indexed_descriptors != 0
                && self
                    .strings
                    .lookup(&i.to_string())
                    .is_some_and(|s| obj.storage.has(PropertyKey::String(s), &self.shapes)))
        {
            return None;
        }
        Some(v)
    }

    // §7.3.5 requests a fully mutable data property. Never invoke an
    // existing setter. A configurable named index moves to dense storage.
    pub(super) fn create_array_index(
        &mut self,
        id: ObjectId,
        key: PropertyKey,
        i: usize,
        val: JsValue,
    ) -> Result<bool, VmError> {
        let obj = self.get_object(id);
        let ObjectKind::Array {
            elements,
            element_integrity,
            length_writable,
            ..
        } = &obj.kind
        else {
            unreachable!()
        };
        let named = obj
            .storage
            .get(key, &self.shapes)
            .map(|(_, a)| a.configurable);
        let dense = elements.get(i).is_some_and(|v| !v.is_empty());
        if named == Some(false)
            || (dense && *element_integrity != ElementIntegrity::Ordinary)
            || (!dense && named.is_none() && !obj.extensible)
            || (i >= elements.len() && !length_writable)
        {
            return Ok(false);
        }
        self.write_array_index(id, i, val)?;
        if named.is_some() {
            self.remove_index_descriptor(id, key);
        }
        Ok(true)
    }

    pub(super) fn delete_array_index(&mut self, id: ObjectId, key: PropertyKey, i: usize) -> bool {
        let obj = self.get_object(id);
        let named = obj
            .storage
            .get(key, &self.shapes)
            .map(|(_, a)| a.configurable);
        if named == Some(false) {
            return false;
        }
        if !self.delete_dense_slot(id, i) {
            return false;
        }
        if named.is_some() {
            self.remove_index_descriptor(id, key);
        }
        true
    }

    // Delete cannot invoke an inherited setter. Without an own named
    // descriptor, neither a hole nor a dense value needs an interned name.
    pub(super) fn try_delete_array_slot(&mut self, id: ObjectId, index: u64) -> Option<bool> {
        let ObjectKind::Array {
            indexed_descriptors,
            ..
        } = &self.get_object(id).kind
        else {
            return None;
        };
        if index >= u64::from(u32::MAX) {
            return None;
        }
        let i = usize::try_from(index).ok()?;
        if *indexed_descriptors != 0 {
            if let Some(sid) = self.strings.lookup(&i.to_string()) {
                return Some(self.delete_array_index(id, PropertyKey::String(sid), i));
            }
        }
        Some(self.delete_dense_slot(id, i))
    }

    fn delete_dense_slot(&mut self, id: ObjectId, i: usize) -> bool {
        let ObjectKind::Array {
            elements,
            element_integrity,
            ..
        } = &mut self.get_object_mut(id).kind
        else {
            unreachable!()
        };
        if let Some(slot) = elements.get_mut(i) {
            if !slot.is_empty() && *element_integrity != ElementIntegrity::Ordinary {
                return false;
            }
            *slot = JsValue::Empty;
        }
        true
    }

    pub(super) fn remove_index_descriptor(&mut self, id: ObjectId, key: PropertyKey) {
        let ObjectKind::Array {
            indexed_descriptors,
            ..
        } = &mut self.get_object_mut(id).kind
        else {
            unreachable!()
        };
        *indexed_descriptors -= 1;
        self.convert_to_dictionary(id).remove(key);
    }

    // §10.4.2.4 steps 18–19. Only named descriptors can individually
    // block deletion. Dense slots above the last blocker truncate together.
    fn delete_array_tail(&mut self, id: ObjectId, start: usize, old: usize) -> usize {
        let mut keys: Vec<_> = self
            .get_object(id)
            .storage
            .iter_keys(&self.shapes)
            .filter_map(|(key, attrs)| {
                let PropertyKey::String(s) = key else {
                    return None;
                };
                let i = parse_array_index_u16(self.strings.get(s))?;
                (start..old)
                    .contains(&i)
                    .then_some((i, key, attrs.configurable))
            })
            .collect();
        keys.sort_unstable_by_key(|k| std::cmp::Reverse(k.0));
        for (i, key, configurable) in keys {
            if !configurable {
                return i + 1;
            }
            self.remove_index_descriptor(id, key);
        }
        start
    }

    pub(super) fn array_length_descriptor(&self, id: ObjectId) -> Option<(JsValue, bool)> {
        match &self.get_object(id).kind {
            ObjectKind::Array {
                elements,
                length_writable,
                ..
            } => Some((index_to_number(elements.len()), *length_writable)),
            _ => None,
        }
    }
}

/// A contiguous run from the next index in traversal order. A hole may
/// invoke inherited code, so never carry a run across a property lookup.
/// The returned slice is always in storage order, even for lastIndexOf.
pub(super) fn dense_run(
    kind: &ObjectKind,
    range: std::ops::Range<u64>,
    reverse: bool,
) -> &[JsValue] {
    let ObjectKind::Array {
        elements,
        indexed_descriptors: 0,
        ..
    } = kind
    else {
        return &[];
    };
    let start = usize::try_from(range.start).unwrap_or(usize::MAX);
    let end = usize::try_from(range.end).unwrap_or(usize::MAX);
    // A coercion or getter can shrink the source after length was read.
    let end = if reverse {
        end
    } else {
        end.min(elements.len())
    };
    let Some(slice) = elements.get(start..end) else {
        return &[];
    };
    if reverse {
        let first = slice
            .iter()
            .rposition(|v| v.is_empty())
            .map_or(0, |i| i + 1);
        &slice[first..]
    } else {
        let count = slice
            .iter()
            .position(|v| v.is_empty())
            .unwrap_or(slice.len());
        &slice[..count]
    }
}

// Transitional storage contract for §4b. No VM calls while the range is borrowed.
impl VmInner {
    pub(super) fn with_dense_range(
        &mut self,
        id: ObjectId,
        len: u64,
        range: std::ops::Range<u64>,
        op: impl FnOnce(&mut [JsValue]),
    ) -> bool {
        let obj = self.get_object_mut(id);
        let ObjectKind::Array {
            elements,
            element_integrity: ElementIntegrity::Ordinary,
            indexed_descriptors: 0,
            ..
        } = &mut obj.kind
        else {
            return false;
        };
        if elements.len() as u64 != len || range.end > len {
            return false;
        }
        let Some(slots) = elements.get_mut(
            usize::try_from(range.start).unwrap_or(usize::MAX)
                ..usize::try_from(range.end).unwrap_or(usize::MAX),
        ) else {
            return false;
        };
        if slots.iter().any(|v| v.is_empty()) {
            return false;
        }
        op(slots);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::Vm;

    #[test]
    fn failed_reservation_restores_charge() {
        let mut vm = Vm::new();
        let id = vm.inner.create_array_object(Vec::new());
        let before = vm.inner.gc_bytes_since_last;
        // Exceed Vec's byte bound without overflowing the usize charge.
        let slots = usize::MAX / size_of::<JsValue>();
        let error = vm.inner.reserve_array_growth(id, slots, 0).unwrap_err();
        assert!(matches!(
            error.kind,
            crate::vm::value::VmErrorKind::RangeError
        ));
        assert_eq!(vm.inner.gc_bytes_since_last, before);
    }
}
