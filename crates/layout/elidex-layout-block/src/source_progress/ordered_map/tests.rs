use super::*;
use std::{cell::Cell, collections::BTreeMap, ops::Bound};

thread_local! {
    pub(super) static ALLOCATIONS: Cell<usize> = const {Cell::new(0)};
    pub(super) static VISITS: Cell<usize> = const {Cell::new(0)};
    static COMPARISONS: Cell<usize> = const {Cell::new(0)};
}

fn validate<K: Ord, V>(root: &Link<K, V>, min: Option<&K>, max: Option<&K>) -> (usize, usize) {
    let Some(node) = root else { return (0, 0) };
    let k = &node.entry.0;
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
        assert_eq!(
            map.predecessor(&bound).map(|p| (&p.0, &p.1)),
            oracle.range(..bound).next_back()
        );
        assert!(map
            .range_from(&bound)
            .map(|p| (&p.0, &p.1))
            .eq(oracle.range(bound..)));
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
        assert_eq!(m.root.as_ref().unwrap().entry.0, 2);
        for key in &order[..2] {
            assert!(std::ptr::eq(
                old.range_from(key).next().unwrap(),
                m.range_from(key).next().unwrap()
            ));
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
    assert_eq!(m.root.as_ref().unwrap().entry.0, 6);
    assert_eq!(m.get(&7).map(|v| **v), Some(7));
    assert!(std::ptr::eq(
        old.range_from(&6).next().unwrap(),
        m.range_from(&6).next().unwrap()
    ));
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
                    assert_eq!(cursor.next().unwrap().1, start + i);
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
        assert_eq!(map.root.as_ref().unwrap().entry.0, promoted);
        assert_eq!(old.get(&removed), Some(&removed));
        compare(&map, &oracle);
    }
}
