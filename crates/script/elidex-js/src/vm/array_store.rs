//! ECMA-262 §10.4.2.1. Only default own data can live in the vector.
//! A gap never forces allocation up to the logical length.
use super::value::{JsValue, Property, PropertyValue, VmError};
use allocator_api2::boxed::Box;
use hashbrown::HashMap;
use std::hash::RandomState;

type Table = HashMap<u32, Property, RandomState>;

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
        if let Some(table) = &mut self.sparse {
            if table.capacity() - table.len() >= count {
                return Ok(());
            }
            before_reserve()?;
            let old = table.allocation_size();
            table.try_reserve(count).map_err(|_| allocation_failed())?;
            *bytes = bytes.saturating_add(table.allocation_size().saturating_sub(old));
        } else {
            before_reserve()?;
            let mut table = Box::try_new(Table::with_hasher(RandomState::new()))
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
            self.elements
                .try_reserve(count)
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

    // §10.4.2.4. Only sparse entries can block deletion. Dense removals
    // above the blocker are unobservable until the operation returns.
    pub(super) fn resize(&mut self, length: u32, lock: bool) -> Result<(), VmError> {
        let mut actual = length;
        if length < self.length {
            for index in self.sparse_keys(length)?.into_iter().rev() {
                if !self.delete(index) {
                    actual = index + 1;
                    break;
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
