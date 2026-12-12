//! Borrowed queries for the ordered attribute map.

use std::hash::{Hash, Hasher};

use elidex_plugin::DomString;
use indexmap::Equivalent;

/// A borrowed attribute name. Scalar callers need no allocation and exact
/// callers never have to project an isolated surrogate to a replacement.
#[derive(Clone, Copy, Debug)]
pub enum AttributeKey<'a> {
    /// A name supplied by a scalar consumer such as a selector.
    Scalar(&'a str),
    /// A name supplied as exact UTF-16 code units.
    Exact(&'a DomString),
}

impl<'a> From<&'a str> for AttributeKey<'a> {
    fn from(name: &'a str) -> Self {
        Self::Scalar(name)
    }
}

impl<'a> From<&'a String> for AttributeKey<'a> {
    fn from(name: &'a String) -> Self {
        Self::Scalar(name)
    }
}

impl<'a> From<&'a DomString> for AttributeKey<'a> {
    fn from(name: &'a DomString) -> Self {
        Self::Exact(name)
    }
}

impl<'a> AttributeKey<'a> {
    /// Resolve a name for the mutation event and the exact-key identity cache.
    #[must_use]
    pub fn into_dom(self) -> std::borrow::Cow<'a, DomString> {
        match self {
            Self::Scalar(text) => std::borrow::Cow::Owned(text.into()),
            Self::Exact(name) => std::borrow::Cow::Borrowed(name),
        }
    }
}

impl Hash for AttributeKey<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Scalar(name) => name.hash(state),
            Self::Exact(name) => name.hash(state),
        }
    }
}

impl Equivalent<DomString> for AttributeKey<'_> {
    fn equivalent(&self, key: &DomString) -> bool {
        match *self {
            Self::Scalar(name) => key.as_scalar() == Some(name),
            Self::Exact(name) => name == key,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::IndexMap;
    use std::collections::HashMap;
    use std::hash::{BuildHasher, BuildHasherDefault, RandomState};

    #[test]
    fn scalar_queries_hash_like_canonical_keys() {
        let state = RandomState::new();
        for text in ["", "id", "é", "😀", "\u{fffd}"] {
            let key = DomString::from_units(text.encode_utf16().collect());
            assert_eq!(key, DomString::from(text));
            assert_eq!(state.hash_one(text), state.hash_one(&key));
            assert_eq!(
                state.hash_one(AttributeKey::from(text)),
                state.hash_one(&key)
            );
        }
    }

    #[derive(Default)]
    struct ConstantHasher;

    impl Hasher for ConstantHasher {
        fn finish(&self) -> u64 {
            0
        }
        fn write(&mut self, _: &[u8]) {}
    }

    fn exercise_maps<S: BuildHasher + Clone>(state: S) {
        let mut ordered = IndexMap::with_hasher(state.clone());
        let mut cache = HashMap::with_hasher(state);
        let high = DomString::from_units(vec![0xd800]);
        let low = DomString::from_units(vec![0xdc00]);
        let mut pair = high.clone();
        pair.push(&low);
        let names = [high, low, DomString::from("\u{fffd}"), pair];
        for (i, name) in names.iter().enumerate() {
            assert_eq!(ordered.insert(name.clone(), i), None);
            assert_eq!(cache.insert(name.clone(), i), None);
        }
        ordered.reserve(128);
        cache.reserve(128);
        let joined = DomString::from("\u{10000}");
        assert_eq!(ordered.insert(joined.clone(), 4), Some(3));
        assert_eq!(cache.insert(joined, 4), Some(3));
        assert_eq!(ordered.get(&AttributeKey::from("\u{fffd}")), Some(&2));
        assert_eq!(ordered.get(&AttributeKey::from("\u{10000}")), Some(&4));
        for (name, expected) in names.iter().zip([0, 1, 2, 4]) {
            let query = AttributeKey::from(name);
            assert_eq!(ordered.get(&query), Some(&expected));
            assert_eq!(cache.get(name), Some(&expected));
            assert_eq!(ordered.shift_remove(&query), Some(expected));
            assert_eq!(cache.remove(name), Some(expected));
        }
    }

    #[test]
    fn exact_keys_survive_resize_and_hash_collisions() {
        exercise_maps(RandomState::new());
        exercise_maps(BuildHasherDefault::<ConstantHasher>::default());
    }
}
