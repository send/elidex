//! Persistent AVL index for immutable versions of source evidence.
use std::{cmp::Ordering, sync::Arc};

type Link<K, V> = Option<Arc<Node<K, V>>>;
type Entry<K, V> = Arc<(Arc<K>, V)>;

#[derive(Debug)]
struct Node<K, V> {
    entry: Entry<K, V>,
    left: Link<K, V>,
    right: Link<K, V>,
    height: usize,
}

fn height<K, V>(root: &Link<K, V>) -> usize {
    root.as_ref().map_or(0, |n| n.height)
}

impl<K, V> Node<K, V> {
    fn new(entry: Entry<K, V>, left: Link<K, V>, right: Link<K, V>) -> Arc<Self> {
        #[cfg(test)]
        tests::ALLOCATIONS.set(tests::ALLOCATIONS.get() + 1);
        Arc::new(Self {
            height: 1 + height(&left).max(height(&right)),
            entry,
            left,
            right,
        })
    }

    fn rotate_left(&self) -> Arc<Self> {
        #[cfg(test)]
        tests::ROTATIONS.set(tests::ROTATIONS.get() + 1);
        visit();
        let pivot = self
            .right
            .as_ref()
            .expect("left rotation needs right child");
        let left = Self::new(self.entry.clone(), self.left.clone(), pivot.left.clone());
        Self::new(pivot.entry.clone(), Some(left), pivot.right.clone())
    }

    fn rotate_right(&self) -> Arc<Self> {
        #[cfg(test)]
        tests::ROTATIONS.set(tests::ROTATIONS.get() + 1);
        visit();
        let pivot = self.left.as_ref().expect("right rotation needs left child");
        let right = Self::new(self.entry.clone(), pivot.right.clone(), self.right.clone());
        Self::new(pivot.entry.clone(), pivot.left.clone(), Some(right))
    }

    fn balanced(entry: Entry<K, V>, mut left: Link<K, V>, mut right: Link<K, V>) -> Arc<Self> {
        visit();
        if height(&left) > height(&right) + 1 {
            let child = left.as_ref().expect("left-heavy node");
            if height(&child.right) > height(&child.left) {
                left = Some(child.rotate_left());
            }
            return Self::new(entry, left, right).rotate_right();
        }
        if height(&right) > height(&left) + 1 {
            let child = right.as_ref().expect("right-heavy node");
            if height(&child.left) > height(&child.right) {
                right = Some(child.rotate_right());
            }
            return Self::new(entry, left, right).rotate_left();
        }
        Self::new(entry, left, right)
    }

    fn take_min(&self) -> (Entry<K, V>, Link<K, V>) {
        visit();
        let Some(left) = &self.left else {
            return (self.entry.clone(), self.right.clone());
        };
        let (entry, remaining) = left.take_min();
        (
            entry,
            Some(Self::balanced(
                self.entry.clone(),
                remaining,
                self.right.clone(),
            )),
        )
    }
}

#[derive(Debug)]
pub(crate) struct OrderedMap<K, V> {
    root: Link<K, V>,
    len: usize,
}

impl<K, V> Default for OrderedMap<K, V> {
    fn default() -> Self {
        Self { root: None, len: 0 }
    }
}

impl<K, V> Clone for OrderedMap<K, V> {
    fn clone(&self) -> Self {
        Self {
            root: self.root.clone(),
            len: self.len,
        }
    }
}

impl<K: Ord, V> OrderedMap<K, V> {
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn get(&self, key: &K) -> Option<&V> {
        let mut current = self.root.as_deref();
        while let Some(node) = current {
            visit();
            match key.cmp(&node.entry.0) {
                Ordering::Equal => return Some(&node.entry.1),
                Ordering::Less => current = node.left.as_deref(),
                Ordering::Greater => current = node.right.as_deref(),
            }
        }
        None
    }

    pub(crate) fn predecessor(&self, key: &K) -> Option<(&K, &V)> {
        let mut current = self.root.as_deref();
        let mut previous = None;
        while let Some(node) = current {
            visit();
            if node.entry.0.as_ref() < key {
                previous = Some((node.entry.0.as_ref(), &node.entry.1));
                current = node.right.as_deref();
            } else {
                current = node.left.as_deref();
            }
        }
        previous
    }

    /// An equal key keeps its original representative and receives the new value.
    pub(crate) fn insert(&mut self, key: K, value: V) {
        let (root, added) = insert(&self.root, key, value);
        self.root = Some(root);
        self.len += usize::from(added);
    }

    pub(crate) fn remove(&mut self, key: &K) {
        if let Some(root) = remove(&self.root, key) {
            self.root = root;
            self.len -= 1;
        }
    }

    pub(crate) fn range_from(&self, key: &K) -> Cursor<'_, K, V> {
        let mut cursor = Cursor { path: Vec::new() };
        let mut current = self.root.as_deref();
        while let Some(node) = current {
            visit();
            if node.entry.0.as_ref() >= key {
                cursor.path.push(node);
                current = node.left.as_deref();
            } else {
                current = node.right.as_deref();
            }
        }
        cursor
    }
}

fn insert<K: Ord, V>(root: &Link<K, V>, key: K, value: V) -> (Arc<Node<K, V>>, bool) {
    let Some(node) = root else {
        return (
            Node::new(Arc::new((Arc::new(key), value)), None, None),
            true,
        );
    };
    let (left, right, added) = match key.cmp(&node.entry.0) {
        Ordering::Equal => {
            return (
                Node::new(
                    Arc::new((node.entry.0.clone(), value)),
                    node.left.clone(),
                    node.right.clone(),
                ),
                false,
            )
        }
        Ordering::Less => {
            let (child, added) = insert(&node.left, key, value);
            (Some(child), node.right.clone(), added)
        }
        Ordering::Greater => {
            let (child, added) = insert(&node.right, key, value);
            (node.left.clone(), Some(child), added)
        }
    };
    (Node::balanced(node.entry.clone(), left, right), added)
}

// Outer None signals a missing key, preserving the original root without allocation.
fn remove<K: Ord, V>(root: &Link<K, V>, key: &K) -> Option<Link<K, V>> {
    let node = root.as_ref()?;
    visit();
    let (entry, left, right) = match key.cmp(&node.entry.0) {
        Ordering::Less => (
            node.entry.clone(),
            remove(&node.left, key)?,
            node.right.clone(),
        ),
        Ordering::Greater => (
            node.entry.clone(),
            node.left.clone(),
            remove(&node.right, key)?,
        ),
        Ordering::Equal => {
            let Some(right) = &node.right else {
                return Some(node.left.clone());
            };
            if node.left.is_none() {
                return Some(node.right.clone());
            }
            let (entry, remaining) = right.take_min();
            (entry, node.left.clone(), remaining)
        }
    };
    Some(Some(Node::balanced(entry, left, right)))
}

pub(crate) struct Cursor<'a, K, V> {
    path: Vec<&'a Node<K, V>>,
}

#[inline]
fn visit() {
    #[cfg(test)]
    tests::VISITS.set(tests::VISITS.get() + 1);
}

impl<'a, K, V> Iterator for Cursor<'a, K, V> {
    type Item = (&'a K, &'a V);
    fn next(&mut self) -> Option<Self::Item> {
        let node = self.path.pop()?;
        visit();
        let mut current = node.right.as_deref();
        while let Some(child) = current {
            visit();
            self.path.push(child);
            current = child.left.as_deref();
        }
        Some((node.entry.0.as_ref(), &node.entry.1))
    }
}

#[cfg(test)]
#[path = "ordered_map/tests.rs"]
mod tests;
