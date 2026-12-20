//! ECMA-262 §10.4.2.4 ArraySetLength. The vector includes holes and
//! is the only length. The length descriptor never enters named storage.

use super::coerce::{to_number, to_uint32};
use super::natives_array::{check_len, index_to_number};
use super::object_kind::ElementIntegrity;
use super::ops::parse_array_index_u16;
use super::value::{JsValue, ObjectId, ObjectKind, PropertyKey, VmError};
use super::VmInner;

impl ObjectKind {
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
    // pop, shift and splice delete trailing properties before Set(length).
    AfterDelete(usize),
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
            LengthWrite::AfterDelete(n) => (Some(n), None),
            _ if was_locked => return Err(read_only()),
            LengthWrite::Set(v) => (Some(self.length_number(id, v)?), None),
            LengthWrite::Resize(n) => (Some(n), None),
        };
        let ObjectKind::Array {
            elements,
            length_writable,
            element_integrity,
        } = &self.get_object(id).kind
        else {
            return Err(VmError::type_error("Expected array"));
        };
        let old = elements.len();
        let new = requested.unwrap_or(old);
        let delete_first = matches!(write, LengthWrite::AfterDelete(_));
        if !delete_first && !length_writable && (writable == Some(true) || new != old) {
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
            actual = self.delete_array_tail(id, actual, old);
        }
        let ObjectKind::Array {
            elements,
            length_writable,
            ..
        } = &mut self.get_object_mut(id).kind
        else {
            unreachable!()
        };
        if delete_first && !*length_writable {
            // A failed final Set leaves holes at already deleted indices.
            elements[actual..].fill(JsValue::Empty);
            return Err(read_only());
        }
        let before = elements.capacity();
        if actual > old {
            elements
                .try_reserve(actual - old)
                .map_err(|_| VmError::range_error("Array allocation failed"))?;
        }
        // Retain capacity across length=0/refill. The GC allocation
        // counter tracks newly reserved bytes, not live element count.
        elements.resize(actual, JsValue::Empty);
        if writable == Some(false) {
            *length_writable = false;
        }
        let bytes = (elements.capacity() - before) * size_of::<JsValue>();
        self.gc_bytes_since_last = self.gc_bytes_since_last.saturating_add(bytes);
        if actual != new {
            return Err(VmError::type_error("Cannot delete array element"));
        }
        Ok(())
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
            self.convert_to_dictionary(id).remove(key);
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
