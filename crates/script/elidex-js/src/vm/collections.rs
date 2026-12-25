//! ECMA-262 §§24.1, 24.2. A lookup index and a live sequence for insertion order.
use super::value::{BigIntId, JsValue, ObjectId, ObjectKind, StringId, SymbolId, VmError};
use super::VmInner;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Brand {
    Map,
    Set,
}

#[derive(PartialEq, Eq, Hash)]
pub(super) enum Key {
    Undefined,
    Null,
    Boolean(bool),
    Number(u64),
    String(StringId),
    Symbol(SymbolId),
    BigInt(BigIntId),
    Object(ObjectId),
}

/// ECMA-262 §24.5.1 CanonicalizeKeyedCollectionKey.
pub(super) fn canonical_key(value: JsValue) -> JsValue {
    match value {
        JsValue::Number(n) if n.to_bits() == (-0.0_f64).to_bits() => JsValue::Number(0.0),
        other => other,
    }
}

// SameValue groups all NaNs.
pub(super) fn canonical(value: JsValue) -> (Key, JsValue) {
    let value = canonical_key(value);
    let key = match value {
        JsValue::Empty => unreachable!("internal hole used as collection key"),
        JsValue::Undefined => Key::Undefined,
        JsValue::Null => Key::Null,
        JsValue::Boolean(b) => Key::Boolean(b),
        JsValue::Number(n) => Key::Number(if n.is_nan() {
            f64::NAN.to_bits()
        } else {
            n.to_bits()
        }),
        JsValue::String(id) => Key::String(id),
        JsValue::Symbol(id) => Key::Symbol(id),
        JsValue::BigInt(id) => Key::BigInt(id),
        JsValue::Object(id) => Key::Object(id),
    };
    (key, value)
}

// VM-defined live-entry limit. Use the dense array byte budget and the
// same two records charged to GC pressure, excluding allocator overhead.
const ENTRY_BYTES: usize =
    std::mem::size_of::<(Key, u64)>() + std::mem::size_of::<(u64, JsValue, Option<JsValue>)>();
const MAX_ENTRIES: usize =
    super::ops::DENSE_ARRAY_LEN_LIMIT * std::mem::size_of::<JsValue>() / ENTRY_BYTES;

/// The indexed records of one Map or Set. Only live entries retain handles.
pub struct Collection {
    pub(super) brand: Brand,
    index: HashMap<Key, u64>,
    order: BTreeMap<u64, (JsValue, Option<JsValue>)>,
    next: u64,
    #[cfg(test)]
    limit: usize,
}

impl Collection {
    pub(super) fn new(brand: Brand) -> Self {
        Self {
            brand,
            index: HashMap::new(),
            order: BTreeMap::new(),
            next: 0,
            #[cfg(test)]
            limit: MAX_ENTRIES,
        }
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (JsValue, Option<JsValue>)> + '_ {
        self.order.values().copied()
    }

    // Resuming from a sequence number survives clear, deletion and reinsertion.
    // insert reserves u64::MAX as the one-past-the-end position.
    pub(super) fn advance(&self, position: &mut u64) -> Option<(JsValue, JsValue)> {
        let (&seq, &(key, value)) = self.order.range(*position..).next()?;
        *position = seq + 1;
        Some((key, value.unwrap_or(key)))
    }

    pub(super) fn len(&self) -> usize {
        self.index.len()
    }

    /// Room in the index for `more` entries that the caller holds.
    #[cfg(all(test, feature = "engine"))]
    pub(super) fn reserve(&mut self, more: usize) {
        self.index
            .reserve(more.min(MAX_ENTRIES.saturating_sub(self.len())));
    }

    pub(super) fn has(&self, key: JsValue) -> bool {
        self.index.contains_key(&canonical(key).0)
    }

    pub(super) fn get(&self, key: JsValue) -> Option<JsValue> {
        self.order.get(self.index.get(&canonical(key).0)?)?.1
    }

    fn insert(&mut self, key: JsValue, value: Option<JsValue>) -> Result<bool, VmError> {
        debug_assert_eq!(self.brand == Brand::Map, value.is_some());
        let (lookup, key) = canonical(key);
        if let Some(pos) = self.index.get(&lookup) {
            self.order.get_mut(pos).expect("live index").1 = value;
            return Ok(false);
        }
        #[cfg(test)]
        let limit = self.limit;
        #[cfg(not(test))]
        let limit = MAX_ENTRIES;
        if self.len() >= limit {
            return Err(VmError::range_error("Collection size limit exceeded"));
        }
        let pos = self.next;
        self.next = pos.checked_add(1).ok_or_else(VmError::resource_limit)?;
        self.index.insert(lookup, pos);
        self.order.insert(pos, (key, value));
        Ok(true)
    }

    pub(super) fn delete(&mut self, key: JsValue) -> bool {
        let Some(pos) = self.index.remove(&canonical(key).0) else {
            return false;
        };
        self.order.remove(&pos);
        if self.index.capacity() > 256 && self.index.len() < self.index.capacity() / 4 {
            self.index.shrink_to_fit();
        }
        true
    }

    pub(super) fn clear(&mut self) {
        self.index = HashMap::new();
        self.order.clear();
    }
}

impl VmInner {
    pub(super) fn keyed_receiver(
        &mut self,
        this: JsValue,
        brand: Brand,
    ) -> Result<&mut Collection, VmError> {
        if let JsValue::Object(id) = this {
            if let ObjectKind::Collection(store) = &mut self.get_object_mut(id).kind {
                if store.brand == brand {
                    return Ok(store);
                }
            }
        }
        Err(VmError::type_error("Incompatible collection receiver"))
    }

    /// Count a new index and ordered record once, including during structured
    /// clone. As for object allocation, this estimates pressure, not capacity.
    pub(super) fn insert_keyed_entry(
        &mut self,
        this: JsValue,
        key: JsValue,
        value: Option<JsValue>,
    ) -> Result<(), VmError> {
        let brand = if value.is_some() {
            Brand::Map
        } else {
            Brand::Set
        };
        if self.keyed_receiver(this, brand)?.insert(key, value)? {
            self.gc_bytes_since_last = self.gc_bytes_since_last.saturating_add(ENTRY_BYTES);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collections_live_limit_during_for_each() {
        let mut vm = crate::vm::Vm::new();
        let set = vm.eval("new Set([0])").unwrap();
        vm.inner.keyed_receiver(set, Brand::Set).unwrap().limit = 4;
        vm.set_global("s", set);
        let result = vm
            .eval(
                "var caught = false;
             try { s.forEach(function(x) { if (x > 8) throw 0; s.add(x + 1); }); }
             catch (e) { caught = e instanceof RangeError; }
             caught && s.size === 4 && !s.has(4) && s.add(3) === s &&
               s.delete(0) && s.add(4).has(4);",
            )
            .unwrap();
        assert_eq!(result, JsValue::Boolean(true));
    }

    #[test]
    fn ordered_keys_survive_replacement_and_churn() {
        let mut store = Collection::new(Brand::Map);
        for key in [-0.0, f64::NAN, 1.0, f64::from_bits(0x7ff8_0000_0000_0021)] {
            store
                .insert(JsValue::Number(key), Some(JsValue::Null))
                .unwrap();
        }
        assert_eq!(store.len(), 3);
        let Some((JsValue::Number(zero), _)) = store.entries().next() else {
            panic!()
        };
        assert_eq!(zero.to_bits(), 0);
        for i in 2..4096 {
            store
                .insert(JsValue::Number(f64::from(i)), Some(JsValue::Undefined))
                .unwrap();
        }
        for i in 2..4096 {
            assert!(store.delete(JsValue::Number(f64::from(i))));
        }
        assert_eq!(store.order.len(), 3);
        assert!(store.index.capacity() <= 256);
        store.clear();
        assert_eq!(store.index.capacity(), 0);
        store.next = u64::MAX;
        assert!(store
            .insert(JsValue::Null, Some(JsValue::Undefined))
            .unwrap_err()
            .is_resource_limit());
        assert_eq!(store.len(), 0);
    }
}
