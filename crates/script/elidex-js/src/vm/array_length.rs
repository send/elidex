//! ECMA-262 §10.4.2.4 ArraySetLength and array builders.
use super::array_store::ArrayStore;
use super::coerce::{to_number, to_uint32};
use super::natives_array::{check_len, index_to_number};
use super::value::{Property, PropertyDictionary, PropertyValue};

use super::ops::parse_array_index_u16;
use super::value::{JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, VmError};
use super::VmInner;

impl ObjectKind {
    pub(super) fn array_len(&self) -> Option<usize> {
        match self {
            Self::Array { store } => Some(store.length as usize),
            _ => None,
        }
    }
    pub(super) fn array(elements: Vec<JsValue>) -> Self {
        Self::Array {
            store: ArrayStore::new(elements),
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
    // Account for actual storage installed by builders, including spare
    // capacity. Collection can only run at the next object allocation.
    fn charge_array_capacity(&mut self, slots: usize) {
        self.gc_bytes_since_last = self
            .gc_bytes_since_last
            .saturating_add(slots * size_of::<JsValue>());
    }

    /// Allocate an `ObjectKind::Array` with the standard prototype.
    pub(crate) fn create_array_object(&mut self, elements: Vec<JsValue>) -> ObjectId {
        // `alloc_object` can trigger GC *before* the new object is
        // inserted into `self.objects`.  At that point `elements` lives
        // only in the Rust-local `Object` struct — not a GC root — so
        // any `JsValue::Object` entries could be collected mid-call.
        // Push a temporary rooted copy onto the VM stack for the
        // allocation window; GC scans `self.stack`, so every element
        // stays alive.  After the new object is installed in
        // `self.objects`, its elements are reachable via the object
        // and the stack copy can go.
        let capacity = elements.capacity();
        let stack_root = self.stack.len();
        self.stack.extend_from_slice(&elements);
        let obj = self.alloc_object(Object {
            kind: ObjectKind::array(elements),
            storage: PropertyStorage::shaped(super::shape::ROOT_SHAPE),
            prototype: self.array_prototype,
            extensible: true,
        });
        self.stack.truncate(stack_root);
        self.charge_array_capacity(capacity);
        obj
    }

    /// Promote an existing Ordinary instance into an Array in place.  Same
    /// motivation as `promote_to_string_wrapper`: reuse the object slot
    /// pre-allocated by `do_new` instead of allocating a fresh array.
    pub(crate) fn promote_to_array(
        &mut self,
        id: ObjectId,
        elements: Vec<JsValue>,
    ) -> Result<(), VmError> {
        let mut bytes = elements.capacity() * size_of::<JsValue>();
        let mut store = ArrayStore::new(elements);
        let obj = self.get_object(id);
        let count = obj.storage.iter_keys(&self.shapes).count();
        if count > 0 {
            let mut names = PropertyDictionary::reserved(count)?;
            for (key, slot, attrs) in obj.storage.iter_properties(&self.shapes) {
                let p = Property::from_attrs(*slot, attrs);
                if let PropertyKey::String(s) = key {
                    if s == self.well_known.length {
                        continue;
                    }
                    if let Some(i) =
                        super::coerce_format::parse_array_index_u32(self.strings.get(s))
                    {
                        store.put(i, p, &mut bytes)?;
                        continue;
                    }
                }
                names.insert(key, p);
            }
            self.get_object_mut(id).storage = PropertyStorage::Dictionary(names);
        }
        self.gc_bytes_since_last = self.gc_bytes_since_last.saturating_add(bytes);
        self.get_object_mut(id).kind = ObjectKind::Array { store };
        Ok(())
    }

    pub(super) fn put_array_property(
        &mut self,
        id: ObjectId,
        i: usize,
        p: Property,
    ) -> Result<(), VmError> {
        let ObjectKind::Array { store } = &mut self.objects[id.0 as usize].as_mut().unwrap().kind
        else {
            unreachable!()
        };
        store.put(
            u32::try_from(i).map_err(|_| VmError::range_error("Invalid array index"))?,
            p,
            &mut self.gc_bytes_since_last,
        )
    }

    pub(super) fn write_array_index(
        &mut self,
        id: ObjectId,
        i: usize,
        val: JsValue,
    ) -> Result<(), VmError> {
        if val.is_empty() {
            let old = self.get_object(id).kind.array_len().unwrap();
            if i >= old {
                self.array_set_length(id, LengthWrite::Resize(i + 1))?;
            }
            return Ok(());
        }
        self.put_array_property(id, i, Property::data(val))
    }

    // §23.1.3.23. With a pristine prototype chain, each Set appends
    // default data. No callback or GC can intervene before the final
    // length Set. Overflow uses the scalar path for its partial effects.
    pub(super) fn push_packed(
        &mut self,
        id: ObjectId,
        values: &[JsValue],
    ) -> Result<Option<u32>, VmError> {
        let obj = self.get_object(id);
        let ObjectKind::Array { store } = &obj.kind else {
            return Ok(None);
        };
        let Some(end) = u32::try_from(values.len())
            .ok()
            .and_then(|n| store.length.checked_add(n))
        else {
            return Ok(None);
        };
        if store.occupied != store.length
            || !obj.extensible
            || !store.length_writable
            || end as usize >= super::ops::DENSE_ARRAY_LEN_LIMIT
            || !self.plain_array_chain(id)
        {
            return Ok(None);
        }
        let ObjectKind::Array { store } = &mut self.objects[id.0 as usize].as_mut().unwrap().kind
        else {
            unreachable!()
        };
        for &value in values {
            store.put(
                store.length,
                Property::data(value),
                &mut self.gc_bytes_since_last,
            )?;
        }
        self.array_set_length(id, LengthWrite::Resize(end as usize))?;
        Ok(Some(end))
    }

    /// Copy into a fresh result. Split borrows prevent script or collection
    /// between selecting the source run and installing the copied values.
    pub(super) fn append_dense_run(
        &mut self,
        id: ObjectId,
        dest: ObjectId,
        range: std::ops::Range<u64>,
    ) -> Result<usize, VmError> {
        let [source, result] = self
            .objects
            .get_disjoint_mut([id.0 as usize, dest.0 as usize])
            .expect("distinct source and result");
        let ObjectKind::Array { store } = &mut result.as_mut().unwrap().kind else {
            unreachable!()
        };
        // The fresh result appends at length. All table keys are below
        // length, so none can overlap the target run, even after holes.
        if store.elements.len() != store.length as usize {
            return Ok(0);
        }
        let run = dense_run(&source.as_ref().expect("rooted source").kind, range, false);
        if run.is_empty() {
            return Ok(0);
        }
        let count = run.len();
        check_len(store.elements.len() + count)?;
        store.reserve_dense(count, &mut self.gc_bytes_since_last)?;
        store.elements.extend_from_slice(run);
        store.length = u32::try_from(store.elements.len()).unwrap();
        store.occupied += u32::try_from(count).unwrap();
        Ok(count)
    }

    /// Populate an unpublished builder with capacity charged at creation.
    #[cfg(feature = "engine")]
    pub(super) fn append_reserved_element(&mut self, id: ObjectId, value: JsValue) {
        let ObjectKind::Array { store } = &mut self.get_object_mut(id).kind else {
            unreachable!()
        };
        assert!(store.elements.len() < store.elements.capacity());
        store.elements.push(value);
        store.occupied += u32::from(!value.is_empty());
        store.length += 1;
    }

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
        let was_locked =
            matches!(&self.get_object(id).kind,ObjectKind::Array{store} if !store.length_writable);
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
        let ObjectKind::Array { store } = &mut self.get_object_mut(id).kind else {
            return Err(VmError::type_error("Expected array"));
        };
        let new = u32::try_from(requested.unwrap_or(store.length as usize))
            .map_err(|_| VmError::range_error("Invalid array length"))?;
        if !store.length_writable && (writable == Some(true) || new != store.length) {
            return Err(read_only());
        }
        store.resize(new, writable == Some(false))
    }

    #[inline]
    pub(super) fn array_index_key(&self, id: ObjectId, key: PropertyKey) -> Option<usize> {
        if !matches!(self.get_object(id).kind, ObjectKind::Array { .. }) {
            return None;
        }
        let PropertyKey::String(s) = key else {
            return None;
        };
        parse_array_index_u16(self.strings.get(s))
    }

    /// The length of an Array; its element slots from index 0 on, which hold only
    /// data properties with the default attributes, `Empty` where there is none; and
    /// whether it has no own property beside these and `length`.
    #[cfg(all(test, feature = "engine"))]
    pub(super) fn array_parts(&self, id: ObjectId) -> Option<(u32, &[JsValue], bool)> {
        let object = self.get_object(id);
        let ObjectKind::Array { store } = &object.kind else {
            return None;
        };
        let no_others = store.sparse.as_ref().is_none_or(|table| table.is_empty())
            && object.storage.iter_keys(&self.shapes).next().is_none();
        Some((store.length, &store.elements, no_others))
    }

    pub(super) fn dense_index(&self, id: ObjectId, i: usize) -> Option<JsValue> {
        let ObjectKind::Array { store } = &self.get_object(id).kind else {
            return None;
        };
        store.dense(i)
    }

    #[inline]
    pub(super) fn array_property(&self, id: ObjectId, key: PropertyKey) -> Option<Property> {
        let ObjectKind::Array { store } = &self.get_object(id).kind else {
            return None;
        };
        if self.is_array_length(id, key) {
            return Some(Property {
                writable: store.length_writable,
                ..Property::builtin(index_to_number(store.length as usize))
            });
        }
        store.property(self.array_index_key(id, key)?)
    }

    pub(super) fn create_array_index(
        &mut self,
        id: ObjectId,
        i: usize,
        val: JsValue,
    ) -> Result<bool, VmError> {
        let obj = self.get_object(id);
        let ObjectKind::Array { store } = &obj.kind else {
            unreachable!()
        };
        if store
            .property(i)
            .map_or(!obj.extensible, |p| !p.configurable)
            || (i >= store.length as usize && !store.length_writable)
        {
            return Ok(false);
        }
        self.write_array_index(id, i, val)?;
        Ok(true)
    }

    pub(super) fn set_receiver_index(
        &mut self,
        id: ObjectId,
        i: usize,
        val: JsValue,
    ) -> Result<(), VmError> {
        let obj = self.get_object(id);
        let ObjectKind::Array { store } = &obj.kind else {
            unreachable!()
        };
        match store.property(i) {
            Some(p) if p.writable && matches!(p.slot, PropertyValue::Data(_)) => self
                .put_array_property(
                    id,
                    i,
                    Property {
                        slot: PropertyValue::Data(val),
                        ..p
                    },
                ),
            None if obj.extensible => self.write_array_index(id, i, val),
            _ => Err(VmError::type_error("Cannot set array index")),
        }
    }

    pub(super) fn delete_array_index(&mut self, id: ObjectId, i: usize) -> bool {
        let ObjectKind::Array { store } = &mut self.get_object_mut(id).kind else {
            unreachable!()
        };
        store.delete(u32::try_from(i).unwrap())
    }

    pub(super) fn try_delete_array_slot(&mut self, id: ObjectId, index: u64) -> Option<bool> {
        if index >= u64::from(u32::MAX) {
            return None;
        }
        let ObjectKind::Array { store } = &mut self.get_object_mut(id).kind else {
            return None;
        };
        Some(store.delete(u32::try_from(index).ok()?))
    }

    pub(super) fn delete_present_dense(&mut self, id: ObjectId, i: usize) -> Option<bool> {
        self.try_delete_array_slot(id, i as u64)
    }

    pub(super) fn array_length_descriptor(&self, id: ObjectId) -> Option<(JsValue, bool)> {
        let ObjectKind::Array { store } = &self.get_object(id).kind else {
            return None;
        };
        Some((
            index_to_number(store.length as usize),
            store.length_writable,
        ))
    }
}

#[cfg(test)]
thread_local! {
    static RUN_SCANS:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};
}

/// A contiguous run from the next index in traversal order. A hole may
/// invoke inherited code, so never carry a run across a property lookup.
/// The returned slice is always in storage order, even for lastIndexOf.
pub(super) fn dense_run(
    kind: &ObjectKind,
    range: std::ops::Range<u64>,
    reverse: bool,
) -> &[JsValue] {
    let ObjectKind::Array { store } = kind else {
        return &[];
    };
    #[cfg(test)]
    RUN_SCANS.set(RUN_SCANS.get() + 1);
    let elements = &store.elements;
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
        let ObjectKind::Array { store } = &mut obj.kind else {
            return false;
        };
        if u64::from(store.length) != len || range.end > len {
            return false;
        }
        let elements = &mut store.elements;
        let Some(slots) = elements.get_mut(
            usize::try_from(range.start).unwrap_or(usize::MAX)
                ..usize::try_from(range.end).unwrap_or(usize::MAX),
        ) else {
            return false;
        };
        if store.occupied != store.length && slots.iter().any(|v| v.is_empty()) {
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
    fn slice_resumes_bulk_copy_after_a_leading_hole() {
        let mut vm = Vm::new();
        vm.eval("globalThis.a=Array(256).fill(1);delete a[0];")
            .unwrap();
        RUN_SCANS.set(0);
        assert_eq!(
            vm.eval("let b=a.slice();b.length===256 && !(0 in b) && b[255]===1")
                .unwrap(),
            JsValue::Boolean(true)
        );
        assert_eq!(RUN_SCANS.get(), 2);
    }

    #[test]
    fn failed_reservation_restores_charge() {
        let mut vm = Vm::new();
        let id = vm.inner.create_array_object(Vec::new());
        let before = vm.inner.gc_bytes_since_last;
        super::super::array_store::fail_next_reservation();
        let error = vm
            .inner
            .write_array_index(id, 0, JsValue::Undefined)
            .unwrap_err();
        assert!(matches!(
            error.kind,
            crate::vm::value::VmErrorKind::RangeError
        ));
        assert_eq!(vm.inner.gc_bytes_since_last, before);
    }
}
