//! ECMA-262 §10.4.2.1. Only default own data can live in the vector.
//! A gap never forces allocation up to the logical length.
use super::value::{JsValue, Property, PropertyValue, VmError};
use allocator_api2::boxed::Box;
use hashbrown::HashMap;
use std::hash::RandomState;

use allocator_api2::alloc::{AllocError, Allocator, Global, Layout};
use std::cell::Cell;
use std::ptr::NonNull;

const ARRAY_BYTES: usize = super::ops::DENSE_ARRAY_LEN_LIMIT * size_of::<JsValue>();
fn byte_limit() -> usize {
    #[cfg(test)]
    {
        LIMIT.get()
    }
    #[cfg(not(test))]
    {
        ARRAY_BYTES
    }
}

// Check the actual layout requested by hashbrown, including spare buckets
// and control bytes, without copying its private growth policy. The budget
// applies to installed storage, not both sides of a transient reallocation.
pub(super) struct TableBudget(Cell<usize>);

// SAFETY: all successful allocations and all frees are delegated unchanged
// to Global. Changing the ceiling cannot invalidate a live allocation.
#[allow(unsafe_code)]
unsafe impl Allocator for TableBudget {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        if layout.size() > self.0.get() {
            return Err(AllocError);
        }
        Global.allocate(layout)
    }
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        // SAFETY: the caller supplies the original Global block and layout.
        unsafe {
            Global.deallocate(ptr, layout);
        }
    }
}

type Table = HashMap<u32, Property, RandomState, TableBudget>;

pub struct ArrayStore {
    pub(super) elements: Vec<JsValue>,
    pub(super) length: u32,
    pub(super) occupied: u32,
    pub(super) length_writable: bool,
    pub(super) sparse: Option<Box<Table>>,
}

fn allocation_failed() -> VmError {
    VmError::range_error("Array allocation failed")
}

#[cfg(test)]
thread_local! {
    static LIMIT:Cell<usize>=const {Cell::new(ARRAY_BYTES)};
    static PROBES:Cell<usize>=const {Cell::new(0)};
    static FAIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(super) fn fail_next_reservation() {
    FAIL.set(true);
}

pub(super) fn before_reserve() -> Result<(), VmError> {
    #[cfg(test)]
    if FAIL.replace(false) {
        return Err(allocation_failed());
    }
    Ok(())
}

impl ArrayStore {
    pub(super) fn new(elements: Vec<JsValue>) -> Self {
        let length = u32::try_from(elements.len()).expect("validated array builder");
        let occupied = u32::try_from(elements.iter().filter(|v| !v.is_empty()).count()).unwrap();
        Self {
            elements,
            length,
            occupied,
            length_writable: true,
            sparse: None,
        }
    }

    pub(super) fn dense(&self, i: usize) -> Option<JsValue> {
        self.elements.get(i).copied().filter(|v| !v.is_empty())
    }

    pub(super) fn property(&self, i: usize) -> Option<Property> {
        self.dense(i)
            .map(Property::data)
            .or_else(|| self.sparse.as_ref()?.get(&u32::try_from(i).ok()?).copied())
    }

    pub(super) fn sparse_keys(&self, start: u32) -> Result<Vec<u32>, VmError> {
        let mut keys = Vec::new();
        if let Some(table) = &self.sparse {
            if !table.is_empty() {
                before_reserve()?;
                keys.try_reserve_exact(table.len())
                    .map_err(|_| allocation_failed())?;
                keys.extend(table.keys().copied().filter(|&i| i >= start));
                keys.sort_unstable();
            }
        }
        Ok(keys)
    }

    fn clear_dense(&mut self, index: u32) {
        if let Some(slot) = self.elements.get_mut(index as usize) {
            if !slot.is_empty() {
                *slot = JsValue::Empty;
                self.occupied -= 1;
            }
        }
    }

    // No VM allocation or callbacks during reservation. Publish the box and
    // charge only after the last possible failure.
    fn reserve_sparse(&mut self, count: usize, bytes: &mut usize) -> Result<(), VmError> {
        if count == 0 {
            return Ok(());
        }
        let remaining = byte_limit()
            .checked_sub(self.elements.capacity() * size_of::<JsValue>())
            .and_then(|n| n.checked_sub(size_of::<Table>()))
            .ok_or_else(allocation_failed)?;
        if let Some(table) = &mut self.sparse {
            if table.capacity() - table.len() >= count {
                return Ok(());
            }
            before_reserve()?;
            let old = table.allocation_size();
            let previous = table.allocator().0.replace(remaining);
            let reserved = table.try_reserve(count);
            table.allocator().0.set(previous);
            reserved.map_err(|_| allocation_failed())?;
            *bytes = bytes.saturating_add(table.allocation_size().saturating_sub(old));
        } else {
            before_reserve()?;
            let mut table = Box::try_new(Table::with_hasher_in(
                RandomState::new(),
                TableBudget(Cell::new(remaining)),
            ))
            .map_err(|_| allocation_failed())?;
            table.try_reserve(count).map_err(|_| allocation_failed())?;
            *bytes = bytes.saturating_add(size_of::<Table>() + table.allocation_size());
            self.sparse = Some(table);
        }
        Ok(())
    }

    pub(super) fn reserve_dense(&mut self, count: usize, bytes: &mut usize) -> Result<(), VmError> {
        let old = self.elements.capacity();
        if old - self.elements.len() < count {
            before_reserve()?;
            let sparse = self
                .sparse
                .as_ref()
                .map_or(0, |t| size_of::<Table>() + t.allocation_size());
            let slots = byte_limit().saturating_sub(sparse) / size_of::<JsValue>();
            let needed = self
                .elements
                .len()
                .checked_add(count)
                .filter(|&n| n <= slots)
                .ok_or_else(allocation_failed)?;
            // Clip geometric growth at the shared physical limit.
            let target = needed.max(old.saturating_mul(2).max(4)).min(slots);
            self.elements
                .try_reserve_exact(target - self.elements.len())
                .map_err(|_| allocation_failed())?;
            *bytes = bytes.saturating_add((self.elements.capacity() - old) * size_of::<JsValue>());
        }
        Ok(())
    }

    /// The caller has validated the descriptor and extensibility.
    pub(super) fn put(
        &mut self,
        index: u32,
        property: Property,
        bytes: &mut usize,
    ) -> Result<(), VmError> {
        let end = index
            .checked_add(1)
            .ok_or_else(|| VmError::range_error("Invalid array index"))?;
        if end > self.length && !self.length_writable {
            return Err(VmError::type_error("Cannot extend array"));
        }
        let i = index as usize;
        if let Property {
            slot: PropertyValue::Data(value),
            writable: true,
            enumerable: true,
            configurable: true,
        } = property
        {
            debug_assert!(!value.is_empty());
            if i <= self.elements.len() && i < super::ops::DENSE_ARRAY_LEN_LIMIT - 1 {
                if i == self.elements.len() {
                    self.reserve_dense(1, bytes)?;
                    self.elements.push(JsValue::Empty);
                }
                if self.elements[i].is_empty() {
                    if let Some(table) = &mut self.sparse {
                        table.remove(&index);
                    }
                    self.occupied += 1;
                }
                self.elements[i] = value;
                self.length = self.length.max(end);
                return Ok(());
            }
        }
        if let Some(slot) = self.sparse.as_mut().and_then(|t| t.get_mut(&index)) {
            *slot = property;
        } else {
            self.reserve_sparse(1, bytes)?;
            self.clear_dense(index);
            self.sparse.as_mut().unwrap().insert(index, property);
        }
        self.length = self.length.max(end);
        Ok(())
    }

    pub(super) fn delete(&mut self, index: u32) -> bool {
        if let Some(table) = &mut self.sparse {
            if table.get(&index).is_some_and(|p| !p.configurable) {
                return false;
            }
            table.remove(&index);
        }
        self.clear_dense(index);
        true
    }

    fn delete_tail(&mut self, indices: impl Iterator<Item = u32>, length: u32) -> u32 {
        let table = self.sparse.as_mut().unwrap();
        for index in indices {
            #[cfg(test)]
            PROBES.set(PROBES.get() + 1);
            if let hashbrown::hash_map::Entry::Occupied(entry) = table.entry(index) {
                if !entry.get().configurable {
                    return index + 1;
                }
                entry.remove();
            }
        }
        length
    }

    // §10.4.2.4. Only sparse entries can block deletion. Dense removals
    // above the blocker are unobservable until the operation returns.
    pub(super) fn resize(&mut self, length: u32, lock: bool) -> Result<(), VmError> {
        let mut actual = length;
        if length < self.length {
            if let Some(table) = &self.sparse {
                let short = ((self.length - length) as usize) < table.len();
                if short {
                    actual = self.delete_tail((length..self.length).rev(), length);
                } else if !table.is_empty() {
                    let keys = self.sparse_keys(length)?;
                    actual = self.delete_tail(keys.into_iter().rev(), length);
                }
            }
            if let Some(tail) = self.elements.get(actual as usize..) {
                self.occupied -=
                    u32::try_from(tail.iter().filter(|v| !v.is_empty()).count()).unwrap();
                self.elements.truncate(actual as usize);
            }
        }
        self.length = actual;
        self.length_writable &= !lock;
        if actual != length {
            return Err(VmError::type_error("Cannot delete array element"));
        }
        Ok(())
    }

    pub(super) fn restrict(&mut self, frozen: bool, bytes: &mut usize) -> Result<(), VmError> {
        self.reserve_sparse(self.occupied as usize, bytes)?;
        if let Some(table) = &mut self.sparse {
            for (index, value) in self.elements.drain(..).enumerate() {
                if !value.is_empty() {
                    table.insert(u32::try_from(index).unwrap(), Property::data(value));
                }
            }
            self.occupied = 0;
            for property in table.values_mut() {
                property.configurable = false;
                if frozen && matches!(property.slot, PropertyValue::Data(_)) {
                    property.writable = false;
                }
            }
        }
        self.length_writable &= !frozen;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_entries_move_together_only_on_growth() {
        let mut s = ArrayStore::new(vec![]);
        let mut bytes = 0;
        let data = Property::data(JsValue::Null);
        s.put(1, data, &mut bytes).unwrap();
        assert_eq!(s.dense(1), Some(JsValue::Null));
        assert!(s.dense(0).is_none());
        assert!(s.sparse.is_none());
        check(&s);
        for random in [false, true] {
            let mut s = ArrayStore::new(vec![]);
            s.resize(1024, false).unwrap();
            for i in (0..1024).rev() {
                let index = if random { (i * 347 + 71) % 1024 } else { i };
                s.put(index, data, &mut bytes).unwrap();
            }
            assert_eq!(s.occupied, 1024);
            assert!(s.sparse.is_none());
            check(&s);
        }
    }

    #[test]
    fn growth_preserves_descriptors_and_commits_after_reservation() {
        let mut s = ArrayStore::new(vec![]);
        let mut bytes = 0;
        let data = Property::data(JsValue::Null);
        s.put(2, Property::accessor(None, None, true), &mut bytes)
            .unwrap();
        s.put(3, Property::builtin(JsValue::Undefined), &mut bytes)
            .unwrap();
        s.put(5, data, &mut bytes).unwrap();
        assert!(s.elements.is_empty());
        let old = bytes;
        fail_next_reservation();
        assert!(s.put(6, data, &mut bytes).is_err());
        assert_eq!(bytes, old);
        assert_eq!(s.length, 6);
        assert!(s.elements.is_empty());
        assert_eq!(s.sparse.as_ref().unwrap().len(), 3);
        check(&s);
        s.put(6, data, &mut bytes).unwrap();
        assert_eq!(s.dense(5), Some(JsValue::Null));
        assert_eq!(s.dense(6), Some(JsValue::Null));
        assert_eq!(s.sparse.as_ref().unwrap().len(), 2);
        assert!(matches!(
            s.property(2).unwrap().slot,
            PropertyValue::Accessor { .. }
        ));
        assert!(!s.delete(3));
        assert!(!s.property(3).unwrap().writable);
        check(&s);
        for i in 1..100 {
            s.put(u32::MAX - i, data, &mut bytes).unwrap();
        }
        assert_eq!(s.elements.len(), 7);
        check(&s);
    }

    #[test]
    fn shared_byte_ceiling_rejects_growth_before_mutation() {
        let mut s = ArrayStore::new(vec![JsValue::Undefined]);
        let data = Property::data(JsValue::Null);
        let mut bytes = 0;
        let dense = s.elements.capacity() * size_of::<JsValue>();
        LIMIT.set(dense + size_of::<Table>());
        assert!(s.put(42, data, &mut bytes).is_err());
        assert!(s.sparse.is_none());
        assert_eq!(s.length, 1);
        assert_eq!(bytes, 0);
        LIMIT.set(4096);
        s.put(42, data, &mut bytes).unwrap();
        let cap = s.sparse.as_ref().unwrap().capacity();
        for i in 1..cap {
            s.put(42 + u32::try_from(i).unwrap(), data, &mut bytes)
                .unwrap();
        }
        let old = bytes;
        LIMIT.set(dense + bytes);
        s.resize(u32::MAX, false).unwrap();
        for i in [1, 1234] {
            let err = s.put(i, data, &mut bytes).unwrap_err();
            assert!(matches!(
                err.kind,
                super::super::value::VmErrorKind::RangeError
            ));
            assert_eq!(bytes, old);
            assert_eq!(s.length, u32::MAX);
            assert!(s.property(i as usize).is_none());
            assert_eq!(s.sparse.as_ref().unwrap().len(), cap);
            assert_eq!(s.dense(0), Some(JsValue::Undefined));
        }
        assert!(s.restrict(true, &mut bytes).is_err());
        assert!(s.length_writable);
        assert_eq!(bytes, old);
        LIMIT.set(ARRAY_BYTES);
        check(&s);
    }

    #[test]
    fn short_shrink_from_array_methods_probes_once() {
        for op in ["a.pop()", "a.shift()", "a.length=a.length-1"] {
            let mut vm = crate::vm::Vm::new();
            // Keep entries sparse when shift fills the leading hole.
            vm.eval(
                "globalThis.a=Array(256);
                for(let i=1;i<256;i++) Object.defineProperty(a,i,{
                    value:i,writable:true,configurable:true
                });",
            )
            .unwrap();
            PROBES.set(0);
            vm.eval(op).unwrap();
            assert_eq!(PROBES.get(), 1, "{op}");
            assert_eq!(vm.eval("a.length").unwrap(), JsValue::Number(255.0));
        }
    }

    #[test]
    fn short_shrink_probes_only_the_tail() {
        let mut s = ArrayStore::new(Vec::new());
        let mut bytes = 0;
        for i in 1..1000 {
            s.put(i, Property::method(JsValue::Undefined), &mut bytes)
                .unwrap();
        }
        s.put(997, Property::builtin(JsValue::Null), &mut bytes)
            .unwrap();
        PROBES.set(0);
        fail_next_reservation();
        assert!(s.delete(999));
        s.resize(999, false).unwrap();
        assert_eq!(PROBES.get(), 1);
        assert!(s.resize(995, true).is_err());
        assert_eq!(PROBES.get(), 3);
        assert!(FAIL.replace(false));
        assert_eq!(s.length, 998);
        assert!(!s.length_writable);
        assert!(s.property(998).is_none());
        check(&s);
    }

    fn check(store: &ArrayStore) {
        let mut occupied = 0;
        for (i, value) in store.elements.iter().enumerate() {
            if !value.is_empty() {
                occupied += 1;
                assert!(i < store.length as usize);
                assert!(store
                    .sparse
                    .as_ref()
                    .is_none_or(|t| !t.contains_key(&u32::try_from(i).unwrap())));
            }
        }
        assert_eq!(occupied, store.occupied);
        let keys = store.sparse_keys(0).unwrap();
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
        assert!(keys.iter().all(|&k| k < store.length));
    }

    #[test]
    fn promotion_demotion_and_shrink_fail_before_commit() {
        let mut s = ArrayStore::new(Vec::new());
        let mut bytes = 0;
        let special = Property::method(JsValue::Number(1.0));
        let data = Property::data(JsValue::Undefined);
        s.put(0, special, &mut bytes).unwrap();
        let old = bytes;
        fail_next_reservation();
        assert!(s.put(0, data, &mut bytes).is_err());
        assert_eq!(bytes, old);
        assert!(!s.property(0).unwrap().enumerable);
        check(&s);
        s.put(0, data, &mut bytes).unwrap();
        assert_eq!(s.dense(0), Some(JsValue::Undefined));
        check(&s);
        s.put(0, special, &mut bytes).unwrap();
        s.put(u32::MAX - 1, data, &mut bytes).unwrap();
        check(&s);
        let old = bytes;
        fail_next_reservation();
        assert!(s.resize(0, true).is_err());
        assert!(s.length_writable);
        assert_eq!(s.length, u32::MAX);
        assert_eq!(bytes, old);
        check(&s);
        s.resize(0, false).unwrap();
        check(&s);
        s.put(0, data, &mut bytes).unwrap();
        assert_eq!(bytes, old);
        check(&s);
    }

    #[test]
    fn failed_freeze_and_promotion_leave_default_slots() {
        let mut s = ArrayStore::new(vec![JsValue::Undefined]);
        let mut bytes = 123;
        fail_next_reservation();
        assert!(s.restrict(true, &mut bytes).is_err());
        fail_next_reservation();
        assert!(s
            .put(0, Property::builtin(JsValue::Null), &mut bytes)
            .is_err());
        assert_eq!(bytes, 123);
        assert!(s.sparse.is_none());
        assert_eq!(s.dense(0), Some(JsValue::Undefined));
        assert!(s.length_writable);
        check(&s);
        s.restrict(true, &mut bytes).unwrap();
        assert!(!s.property(0).unwrap().writable);
        assert!(!s.delete(0));
        check(&s);
    }
}
