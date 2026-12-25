//! ECMA-262 §10.4.2.1. Only default own data can live in the vector.
//! A gap never forces allocation up to the logical length.
use super::value::{JsValue, Property, PropertyValue, VmError};
use allocator_api2::boxed::Box;
use hashbrown::HashMap;
use std::hash::RandomState;

#[cfg(test)]
use std::cell::Cell;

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

type Table = HashMap<u32, Property, RandomState>;

// hashbrown 0.17 raw::capacity_to_buckets and reserve_rehash_inner.
// A deleted bucket can lower capacity() without releasing storage. Above
// half load a reservation can double even that larger physical table.
fn table_bound(entries: usize, old: usize) -> Result<usize, VmError> {
    const BUCKET: usize = size_of::<(u32, Property)>() + 1;
    // At least four buckets, 7/8 load, one trailing group (at most 16
    // control bytes). Four entries already span a multiple of 16 bytes.
    let buckets = entries
        .checked_mul(8)
        .map(|n| n / 7)
        .and_then(usize::checked_next_power_of_two)
        .ok_or_else(allocation_failed)?
        .max(4);
    let previous = old / BUCKET;
    let needed = if buckets == previous {
        previous.checked_mul(2).ok_or_else(allocation_failed)?
    } else {
        buckets.max(previous)
    };
    needed
        .checked_mul(BUCKET)
        .and_then(|n| n.checked_add(16))
        .ok_or_else(allocation_failed)
}

fn plain(p: Property) -> Option<JsValue> {
    match p {
        Property {
            slot: PropertyValue::Data(v),
            writable: true,
            enumerable: true,
            configurable: true,
        } => Some(v),
        _ => None,
    }
}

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

/// Runs `body` with a store limited to `bytes`, on this thread.
#[cfg(all(test, feature = "engine"))]
pub(super) fn with_byte_limit<R>(bytes: usize, body: impl FnOnce() -> R) -> R {
    let old = LIMIT.replace(bytes);
    let result = body();
    LIMIT.set(old);
    result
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

    // Only at table growth. Include the pending write in the decision.
    // A mixed table keeps only descriptors that cannot live in the vector.
    fn migrate(
        &mut self,
        index: u32,
        property: Property,
        bound: usize,
        bytes: &mut usize,
    ) -> Result<bool, VmError> {
        let mut last = plain(property).map(|_| index);
        let mut retained = usize::from(last.is_none());
        if let Some(table) = &self.sparse {
            for (&i, &p) in table.iter() {
                if plain(p).is_some() {
                    last = last.max(Some(i));
                } else {
                    retained += 1;
                }
            }
        }
        let Some(last) = last else { return Ok(false) };
        let end = last as usize + 1;
        if end >= super::ops::DENSE_ARRAY_LEN_LIMIT || end > bound / size_of::<JsValue>() {
            return Ok(false);
        }
        let old = self.elements.capacity();
        let dense = old.max(end) * size_of::<JsValue>();
        let mut rest = if retained == 0 {
            None
        } else {
            let limit = table_bound(retained, 0)?;
            if dense
                .saturating_add(size_of::<Table>())
                .saturating_add(limit)
                > byte_limit()
            {
                return Err(allocation_failed());
            }
            let mut t = Box::try_new(Table::with_hasher(RandomState::new()))
                .map_err(|_| allocation_failed())?;
            t.try_reserve(retained).map_err(|_| allocation_failed())?;
            debug_assert!(t.allocation_size() <= limit);
            Some(t)
        };
        if dense > byte_limit() {
            return Err(allocation_failed());
        }
        if end > self.elements.len() {
            self.elements
                .try_reserve_exact(end - self.elements.len())
                .map_err(|_| allocation_failed())?;
            self.elements.resize(end, JsValue::Empty);
        }
        // No fallible steps or callbacks from here to publication.
        self.clear_dense(index);
        let prior = self.sparse.take();
        for (i, p) in prior
            .into_iter()
            .flat_map(|t| Box::into_inner(t).into_iter())
            .chain([(index, property)])
        {
            if let Some(v) = plain(p) {
                self.elements[i as usize] = v;
                self.occupied += 1;
            } else {
                rest.as_mut().unwrap().insert(i, p);
            }
        }
        *bytes = bytes
            .saturating_add((self.elements.capacity() - old) * size_of::<JsValue>())
            .saturating_add(
                rest.as_ref()
                    .map_or(0, |t| size_of::<Table>() + t.allocation_size()),
            );
        self.sparse = rest;
        Ok(true)
    }

    // Returns true when migration has already installed the pending write.
    // Seal/freeze passes no write: all its descriptors must become sparse.
    fn reserve_sparse(
        &mut self,
        count: usize,
        write: Option<(u32, Property)>,
        bytes: &mut usize,
    ) -> Result<bool, VmError> {
        let table = self.sparse.as_ref();
        if count == 0 || table.is_some_and(|t| t.capacity() - t.len() >= count) {
            return Ok(false);
        }
        before_reserve()?;
        let old = table.map_or(0, |t| t.allocation_size());
        let entries = table
            .map_or(0, |t| t.len())
            .checked_add(count)
            .ok_or_else(allocation_failed)?;
        let bound = table_bound(entries, old)?;
        if let Some((i, p)) = write {
            if self.migrate(i, p, bound, bytes)? {
                return Ok(true);
            }
        }
        let remaining = byte_limit()
            .saturating_sub(self.elements.capacity() * size_of::<JsValue>())
            .saturating_sub(size_of::<Table>());
        if bound > remaining {
            return Err(allocation_failed());
        }
        if let Some(t) = &mut self.sparse {
            t.try_reserve(count).map_err(|_| allocation_failed())?;
            debug_assert!(t.allocation_size() <= bound);
            *bytes = bytes.saturating_add(t.allocation_size().saturating_sub(old));
        } else {
            let mut t = Box::try_new(Table::with_hasher(RandomState::new()))
                .map_err(|_| allocation_failed())?;
            t.try_reserve(count).map_err(|_| allocation_failed())?;
            debug_assert!(t.allocation_size() <= bound);
            *bytes = bytes.saturating_add(size_of::<Table>() + t.allocation_size());
            self.sparse = Some(t);
        }
        Ok(false)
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
        if let Some(value) = plain(property) {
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
        } else if !self.reserve_sparse(1, Some((index, property)), bytes)? {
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
        self.reserve_sparse(self.occupied as usize, None, bytes)?;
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
            let mut order: Vec<u32> = (0..1024).rev().collect();
            if random {
                let mut seed = 314_159_265_u32;
                for i in (1..order.len()).rev() {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    order.swap(i, (seed as usize) % (i + 1));
                }
            }
            let mut moved = false;
            for index in order {
                let before = s.sparse.as_ref().map_or(0, |t| t.len());
                s.put(
                    index,
                    Property::data(JsValue::Number(f64::from(index))),
                    &mut bytes,
                )
                .unwrap();
                if before > 0 && s.sparse.is_none() {
                    moved = true;
                    check(&s);
                }
            }
            assert!(moved);
            // Writes beyond the maximum at the last migration can stay
            // sparse until the next growth. Every index must exist once.
            for i in 0..1024_u32 {
                assert_eq!(
                    s.property(i as usize).and_then(plain),
                    Some(JsValue::Number(f64::from(i)))
                );
            }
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
