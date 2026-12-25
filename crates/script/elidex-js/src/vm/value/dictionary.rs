//! Insertion order and keyed access after leaving shared shapes.
use super::{Property, PropertyKey};
use hashbrown::HashMap;

/// Positions leave this storage only together with its layout number. Removal
/// leaves a hole so the next insertion of the same key appears at the end
/// (OrdinaryOwnPropertyKeys).
#[derive(Default)]
pub struct PropertyDictionary {
    /// Hashes the number of an interned name or a symbol, never the text. A page
    /// can choose which of those numbers become keys. The hasher is seeded but
    /// claims no resistance to chosen collisions, so do not use it for strings.
    positions: HashMap<PropertyKey, usize>,
    entries: Vec<Option<(PropertyKey, Property)>>,
    /// Names this dictionary with the positions its keys have now, for the
    /// inline caches. 0 until a cache asks, and again after a key gains, loses
    /// or changes its position, and after [`Self::forget_layout`]. Replacing a
    /// property leaves it.
    layout: u64,
}

impl PropertyDictionary {
    pub(crate) fn reserved(len: usize) -> Result<allocator_api2::boxed::Box<Self>, super::VmError> {
        crate::vm::array_store::before_reserve()?;
        let failed = || super::VmError::range_error("Property allocation failed");
        let mut dict =
            allocator_api2::boxed::Box::try_new(Self::default()).map_err(|_| failed())?;
        dict.entries.try_reserve_exact(len).map_err(|_| failed())?;
        dict.positions.try_reserve(len).map_err(|_| failed())?;
        Ok(dict)
    }

    fn with_capacity(len: usize) -> Self {
        Self {
            positions: HashMap::with_capacity(len),
            entries: Vec::with_capacity(len),
            layout: 0,
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &(PropertyKey, Property)> {
        self.entries.iter().flatten()
    }

    pub(super) fn get(&self, key: PropertyKey) -> Option<&Property> {
        self.find(key).map(|(_, p)| p)
    }

    /// A property and its position.
    pub(super) fn find(&self, key: PropertyKey) -> Option<(usize, &Property)> {
        let pos = *self.positions.get(&key)?;
        self.entries[pos].as_ref().map(|(_, p)| (pos, p))
    }

    /// The property at a position found while [`Self::layout`] was the same.
    #[inline]
    pub(super) fn at(&self, position: usize) -> &Property {
        let entry = self.entries[position].as_ref();
        &entry.expect("removal clears the layout number").1
    }

    /// [`Self::at`], to change the property. It keeps its position.
    #[inline]
    pub(super) fn at_mut(&mut self, position: usize) -> &mut Property {
        let entry = self.entries[position].as_mut();
        &mut entry.expect("removal clears the layout number").1
    }

    #[inline]
    pub(super) fn layout(&self) -> u64 {
        self.layout
    }

    /// The layout number, taken from `next` if there is none.
    pub(super) fn assign_layout(&mut self, next: &mut u64) -> u64 {
        if self.layout == 0 {
            self.layout = *next;
            *next += 1;
        }
        self.layout
    }

    /// Make every inline cache filled so far miss, although no key has moved.
    pub(crate) fn forget_layout(&mut self) {
        self.layout = 0;
    }

    pub(crate) fn get_mut(&mut self, key: PropertyKey) -> Option<&mut Property> {
        let pos = *self.positions.get(&key)?;
        self.entries[pos].as_mut().map(|(_, p)| p)
    }

    pub(crate) fn insert(&mut self, key: PropertyKey, prop: Property) {
        use hashbrown::hash_map::Entry;
        match self.positions.entry(key) {
            Entry::Occupied(e) => self.entries[*e.get()] = Some((key, prop)),
            Entry::Vacant(e) => {
                e.insert(self.entries.len());
                self.entries.push(Some((key, prop)));
                self.layout = 0;
            }
        }
    }

    pub(crate) fn remove(&mut self, key: PropertyKey) {
        let Some(pos) = self.positions.remove(&key) else {
            return;
        };
        self.entries[pos] = None;
        self.layout = 0;
        // Charge compaction to the deletions since the previous rebuild.
        if self.positions.len() <= self.entries.len() / 2 {
            let mut compact = Self::with_capacity(self.positions.len());
            for (k, p) in self.entries.drain(..).flatten() {
                compact.insert(k, p);
            }
            *self = compact;
        }
    }
}

impl FromIterator<(PropertyKey, Property)> for PropertyDictionary {
    fn from_iter<I: IntoIterator<Item = (PropertyKey, Property)>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let len = iter.size_hint().0;
        let mut dict = Self::with_capacity(len);
        for (key, prop) in iter {
            dict.insert(key, prop);
        }
        dict
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::value::{JsValue, StringId};

    fn key(i: u32) -> PropertyKey {
        PropertyKey::String(StringId(i))
    }

    fn data(i: u32) -> Property {
        Property::data(JsValue::Number(f64::from(i)))
    }

    fn check_order(dict: &PropertyDictionary, expected: impl Iterator<Item = u32>) {
        assert!(dict.iter().map(|(k, _)| *k).eq(expected.map(key)));
        assert_eq!(dict.positions.len(), dict.iter().count());
        for (i, entry) in dict.entries.iter().enumerate() {
            if let Some((k, _)) = entry {
                assert_eq!(dict.positions.get(k), Some(&i));
            }
        }
    }

    #[test]
    fn compact_at_half_and_keep_reinsertions_at_the_end() {
        let mut dict: PropertyDictionary = (0..8).map(|i| (key(i), data(i))).collect();
        for i in 0..3 {
            dict.remove(key(i));
        }
        assert_eq!(dict.entries.len(), 8);
        check_order(&dict, 3..8);
        dict.insert(key(3), data(30));
        dict.remove(key(4));
        assert_eq!(dict.entries.len(), 4);
        check_order(&dict, [3, 5, 6, 7].into_iter());
        assert!(matches!(
            dict.get(key(3)).unwrap().data_value(),
            JsValue::Number(30.0)
        ));
        dict.insert(key(4), data(4));
        dict.remove(key(5));
        dict.insert(key(5), data(5));
        check_order(&dict, [3, 6, 7, 4, 5].into_iter());
    }

    #[test]
    fn the_layout_number_lasts_until_a_key_moves() {
        let mut dict: PropertyDictionary = (0..8).map(|i| (key(i), data(i))).collect();
        let mut next = 1;
        assert_eq!((dict.layout(), dict.assign_layout(&mut next)), (0, 1));
        dict.insert(key(3), data(30));
        *dict.get_mut(key(4)).unwrap() = data(40);
        dict.remove(key(100));
        assert_eq!((dict.assign_layout(&mut next), next), (1, 2));

        dict.insert(key(8), data(8));
        assert_eq!((dict.layout(), dict.assign_layout(&mut next)), (0, 2));
        for (removed, number) in [(0, 3), (1, 4), (2, 5), (3, 6), (4, 7)] {
            let before = dict.entries.len();
            dict.remove(key(removed));
            assert_eq!(dict.entries.len() < before, removed == 4, "compaction");
            assert_eq!((dict.layout(), dict.assign_layout(&mut next)), (0, number));
        }
        for i in 5..9 {
            let (position, _) = dict.find(key(i)).unwrap();
            assert!(
                matches!(dict.at(position).data_value(), JsValue::Number(x) if x.to_bits() == f64::from(i).to_bits())
            );
        }
    }

    #[test]
    fn reverse_updates_fifo_churn_and_full_removal() {
        const N: u32 = 4096;
        let mut dict: PropertyDictionary = (0..N).map(|i| (key(i), data(i))).collect();
        for i in (0..N).rev() {
            let prop = dict.get_mut(key(i)).unwrap();
            assert!(
                matches!(prop.data_value(), JsValue::Number(x) if x.to_bits()==f64::from(i).to_bits())
            );
            *prop = data(i + N);
        }
        let mut moved = 0;
        for i in 0..4 * N {
            let k = key(i % N);
            let previous = dict.entries.len();
            dict.remove(k);
            if dict.entries.len() < previous {
                moved += dict.entries.len();
            }
            if i < 3 * N {
                dict.insert(k, data(i + N));
            }
            assert!(dict.positions.is_empty() || dict.entries.len() < 2 * dict.positions.len());
            if i % N == N - 1 && i < 3 * N {
                check_order(&dict, 0..N);
            }
        }
        assert!(moved <= 4 * N as usize);
        assert_eq!(dict.positions.capacity(), 0);
        assert_eq!(dict.entries.capacity(), 0);
    }
}
