use super::*;
use std::{cell::Cell, collections::BTreeMap, ops::Bound};

thread_local! {
    pub(super) static ALLOCATIONS: Cell<usize> = const {Cell::new(0)};
    pub(super) static ROTATIONS: Cell<usize> = const {Cell::new(0)};
    pub(super) static VISITS: Cell<usize> = const {Cell::new(0)};
    static COMPARISONS: Cell<usize> = const {Cell::new(0)};
}

fn validate<K: Ord, V>(root: &Link<K, V>, min: Option<&K>, max: Option<&K>) -> (usize, usize) {
    let Some(node) = root else { return (0, 0) };
    let k = node.entry.0.as_ref();
    assert!(min.is_none_or(|x| x < k) && max.is_none_or(|x| k < x));
    let (lc, lh) = validate(&node.left, min, Some(k));
    let (rc, rh) = validate(&node.right, Some(k), max);
    assert!(lh.abs_diff(rh) <= 1);
    assert_eq!(node.height, 1 + lh.max(rh));
    (lc + rc + 1, node.height)
}

fn compare(map: &OrderedMap<i32, i32>, oracle: &BTreeMap<i32, i32>) {
    assert_eq!(validate(&map.root, None, None).0, oracle.len());
    assert_eq!(map.len(), oracle.len());
    for bound in -2..34 {
        assert_eq!(map.get(&bound), oracle.get(&bound));
        assert_eq!(map.predecessor(&bound), oracle.range(..bound).next_back());
        assert!(map.range_from(&bound).eq(oracle.range(bound..)));
    }
}

#[test]
fn historical_versions_match_model() {
    let mut versions = vec![(OrderedMap::default(), BTreeMap::new())];
    let mut seed = 8_675_309_u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed >> 8
    };
    for i in 0..800 {
        let index = next() as usize % versions.len();
        let (map, oracle) = &versions[index];
        let (mut branch, mut model) = (map.clone(), oracle.clone());
        for _ in 0..12 {
            let key = (next() % 32).cast_signed();
            if next() % 3 == 0 {
                branch.remove(&key);
                model.remove(&key);
            } else {
                branch.insert(key, i);
                model.insert(key, i);
            }
            compare(&branch, &model);
        }
        compare(map, oracle);
        versions.push((branch, model));
    }
    for (map, oracle) in versions {
        compare(&map, &oracle);
    }
}

#[test]
fn rotations_share_bindings_and_untouched_subtrees() {
    for order in [[3, 2, 1], [3, 1, 2], [1, 3, 2], [1, 2, 3]] {
        let mut m = OrderedMap::default();
        m.insert(order[0], String::from("old"));
        m.insert(order[1], String::from("old"));
        let old = m.clone();
        m.insert(order[2], String::from("new"));
        assert_eq!(*m.root.as_ref().unwrap().entry.0, 2);
        for key in &order[..2] {
            assert_shared_binding(&old, &m, key);
        }
    }
    let mut m = OrderedMap::default();
    for key in [4, 2, 8, 1, 3, 6, 10, 7] {
        m.insert(key, Box::new(key));
    }
    let old = m.clone();
    ALLOCATIONS.set(0);
    m.remove(&5);
    assert!(Arc::ptr_eq(
        old.root.as_ref().unwrap(),
        m.root.as_ref().unwrap()
    ));
    assert_eq!(ALLOCATIONS.get(), 0);
    m.remove(&4);
    assert_eq!(*m.root.as_ref().unwrap().entry.0, 6);
    assert_eq!(m.get(&7).map(|v| **v), Some(7));
    assert_shared_binding(&old, &m, &6);
    assert!(Arc::ptr_eq(
        old.root.unwrap().left.as_ref().unwrap(),
        m.root.unwrap().left.as_ref().unwrap()
    ));
}

#[test]
fn tuple_bounds_and_payload_lifetime() {
    let mut m = OrderedMap::default();
    let value = Arc::new(7);
    let weak = Arc::downgrade(&value);
    m.insert((0, 2), value);
    m.insert((1, 0), Arc::new(8));
    let old = m.clone();
    m.remove(&(0, 2));
    assert!(weak.upgrade().is_some());
    for key in [(0, 0), (0, 2), (0, 3), (1, 0), (1, 1)] {
        let oracle = BTreeMap::from([((0, 2), 7), ((1, 0), 8)]);
        assert_eq!(
            old.predecessor(&key).map(|(k, _)| k),
            oracle
                .range((Bound::Unbounded, Bound::Excluded(key)))
                .next_back()
                .map(|(k, _)| k)
        );
    }
    drop(old);
    assert!(weak.upgrade().is_none());
}

#[derive(Debug, Eq, PartialEq)]
struct Key(usize);
impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        COMPARISONS.set(COMPARISONS.get() + 1);
        self.0.cmp(&other.0)
    }
}
impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[test]
fn adversarial_updates_and_early_cursor_have_height_bounds() {
    for n in [512, 1024] {
        for reverse in [false, true] {
            let mut m = OrderedMap::default();
            let mut roots = Vec::new();
            for i in 0..n {
                let key = if reverse { n - i - 1 } else { i };
                roots.push(m.clone());
                let h = height(&m.root);
                COMPARISONS.set(0);
                ALLOCATIONS.set(0);
                m.insert(Key(key), key);
                assert!(COMPARISONS.get() <= h + 1 && ALLOCATIONS.get() <= 6 * (h + 1));
                let (size, h) = validate(&m.root, None, None);
                assert_eq!(size, i + 1);
                assert!(h <= 2 * (size + 1).next_power_of_two().ilog2() as usize);
            }
            let h = height(&m.root);
            for (start, limit) in [(0, 0), (0, 1), (0, 3), (n - 3, 3), (0, n)] {
                VISITS.set(0);
                let mut cursor = m.range_from(&Key(start));
                let mut capacity = cursor.path.capacity();
                for i in 0..limit {
                    assert_eq!(*cursor.next().unwrap().1, start + i);
                    capacity = capacity.max(cursor.path.capacity());
                }
                drop(cursor);
                assert!(VISITS.get() <= 3 * (h + limit + 1));
                assert!(capacity <= 4 * (h + 1));
            }
            for i in 0..n {
                let h = height(&m.root);
                COMPARISONS.set(0);
                ALLOCATIONS.set(0);
                m.remove(&Key(i));
                assert!(COMPARISONS.get() <= h + 1 && ALLOCATIONS.get() <= 6 * (h + 1));
                assert_eq!(validate(&m.root, None, None).0, n - i - 1);
            }
            assert_eq!(roots.last().unwrap().len(), n - 1);
        }
    }
}

#[test]
fn deletion_rebalances_both_directions_with_outer_inner_and_equal_children() {
    for (keys, removed, promoted) in [
        (&[4, 2, 5, 1][..], 5, 2),
        (&[4, 2, 5, 3], 5, 3),
        (&[2, 1, 4, 5], 1, 4),
        (&[2, 1, 4, 3], 1, 3),
        (&[4, 2, 5, 1, 3], 5, 2),
        (&[2, 1, 4, 3, 5], 1, 4),
    ] {
        let mut map = OrderedMap::default();
        let mut oracle = BTreeMap::new();
        for &key in keys {
            map.insert(key, key);
            oracle.insert(key, key);
        }
        let old = map.clone();
        map.remove(&removed);
        oracle.remove(&removed);
        assert_eq!(*map.root.as_ref().unwrap().entry.0, promoted);
        assert_eq!(old.get(&removed), Some(&removed));
        compare(&map, &oracle);
    }
}

fn assert_shared_binding<K: Ord, V>(old: &OrderedMap<K, V>, new: &OrderedMap<K, V>, key: &K) {
    let (a, av) = old.range_from(key).next().unwrap();
    let (b, bv) = new.range_from(key).next().unwrap();
    assert!(std::ptr::eq(a, b) && std::ptr::eq(av, bv));
}

#[test]
fn equal_key_replacement_keeps_the_original_representative() {
    // Equal strings backed by distinct, live buffers expose which key survives.
    let mut map = OrderedMap::default();
    let mut oracle = BTreeMap::new();
    let lookup = String::from("seven");
    map.insert(lookup.clone(), 1);
    oracle.insert(lookup.clone(), 1);
    let old = map.clone();
    let original = old.range_from(&lookup).next().unwrap().0;
    let oracle_id = oracle.first_key_value().unwrap().0.as_ptr();
    let replacement = lookup.clone();
    assert_ne!(replacement.as_ptr(), original.as_ptr());
    map.insert(replacement, 2);
    oracle.insert(lookup.clone(), 2);
    let actual = map.range_from(&lookup).next().unwrap();
    let expected = oracle.first_key_value().unwrap();
    assert_eq!(actual, expected);
    assert_eq!(expected.0.as_ptr(), oracle_id);
    assert!(std::ptr::eq(actual.0, original));
    assert_eq!(old.get(&lookup), Some(&1));
    assert_eq!(map.len(), 1);
}

#[test]
fn reads_and_deep_successor_removal_have_height_bounds() {
    for n in [512, 1024] {
        let mut m = OrderedMap::default();
        for i in 1..=n {
            m.insert(Key(2 * i), i);
        }
        let h = height(&m.root);
        for probe in [0, 2, n, n + 1, 2 * n, 2 * n + 1] {
            for pred in [false, true] {
                VISITS.set(0);
                COMPARISONS.set(0);
                ALLOCATIONS.set(0);
                let actual = if pred {
                    m.predecessor(&Key(probe)).map(|(_, v)| *v)
                } else {
                    m.get(&Key(probe)).copied()
                };
                assert!((1..=h).contains(&VISITS.get()));
                assert!((1..=h).contains(&COMPARISONS.get()));
                assert_eq!(ALLOCATIONS.get(), 0);
                let expected = if pred {
                    probe.saturating_sub(1) / 2
                } else if probe % 2 == 0 {
                    probe / 2
                } else {
                    0
                };
                assert_eq!(actual, (expected > 0).then_some(expected));
            }
        }
        let old = m.clone();
        let root = old.root.as_deref().unwrap();
        assert!(root.left.is_some());
        let path =
            std::iter::successors(root.right.as_deref(), |node| node.left.as_deref()).count();
        assert!(path >= h / 2);
        let key = &root.entry.0;
        VISITS.set(0);
        COMPARISONS.set(0);
        ALLOCATIONS.set(0);
        m.remove(key);
        assert!((path + 1..=8 * (h + 1)).contains(&VISITS.get()));
        assert!((1..=h).contains(&COMPARISONS.get()));
        assert!((path..=6 * (h + 1)).contains(&ALLOCATIONS.get()));
        assert!(m.get(key).is_none() && old.get(key).is_some());
        assert_eq!(validate(&m.root, None, None).0, n - 1);
    }
}

#[test]
fn deleting_root_with_deep_successor_rotates_a_large_subtree() {
    for n in [512_usize, 1024] {
        // The right subtree is perfect except for one extra leftmost leaf.
        // Taking that successor lowers its height, unbalancing the root.
        let right_len = n / 4;
        let root_key = n - right_len - 1;
        let mut map = OrderedMap::default();
        map.insert(Key(root_key), root_key);
        let mut pending =
            std::collections::VecDeque::from([(root_key + 1, right_len), (0, root_key)]);
        while let Some((start, len)) = pending.pop_front() {
            if len == 0 {
                continue;
            }
            let level_width = 1_usize << len.ilog2();
            let half = level_width / 2;
            let last_level = len - (level_width - 1);
            let left_len = half.saturating_sub(1) + last_level.min(half);
            let key = start + left_len;
            map.insert(Key(key), key);
            pending.push_back((key + 1, len - left_len - 1));
            pending.push_back((start, left_len));
        }
        let old = map.clone();
        let root = old.root.as_ref().unwrap();
        assert_eq!(root.entry.1, root_key);
        let pivot = root.left.as_ref().unwrap();
        let (pivot_size, _) = validate(&root.left, None, None);
        let budget = 8 * (root.height + 1);
        assert!(pivot_size > budget);
        let path =
            std::iter::successors(root.right.as_deref(), |node| node.left.as_deref()).count();
        assert!(path >= root.height / 2);

        VISITS.set(0);
        ROTATIONS.set(0);
        COMPARISONS.set(0);
        ALLOCATIONS.set(0);
        map.remove(&Key(root_key));
        eprintln!("bindings={n} pivot_size={pivot_size} successor_path={path} rotations={} visits={} budget={budget}", ROTATIONS.get(), VISITS.get());
        assert!(ROTATIONS.get() > 0);
        assert!((path + 1..=budget).contains(&VISITS.get()));
        assert!((1..=root.height).contains(&COMPARISONS.get()));
        assert!((path..=6 * (root.height + 1)).contains(&ALLOCATIONS.get()));
        assert_eq!(map.root.as_ref().unwrap().entry.1, pivot.entry.1);
        assert_eq!(validate(&map.root, None, None).0, n - 1);
        assert!(old.get(&Key(root_key)).is_some() && map.get(&Key(root_key)).is_none());
    }
}
