//! Optional scan starts for first/last element child. No element precedes
//! the first start or follows the last. Either start can itself be text.

use std::sync::atomic::{AtomicU64, Ordering};

use super::{Entity, TreeRelation};

// Avoid allocating for short runs of formatting whitespace.
const MIN_SKIP: usize = 16;

#[derive(Default)]
pub(super) struct ElementEnds {
    first: AtomicU64,
    last: AtomicU64,
}

impl ElementEnds {
    fn end<const LAST: bool>(&self) -> &AtomicU64 {
        if LAST {
            &self.last
        } else {
            &self.first
        }
    }
}

impl TreeRelation {
    pub(crate) fn element_scan_start<const LAST: bool>(&self) -> (Option<Entity>, usize) {
        let fallback = if LAST {
            self.last_child
        } else {
            self.first_child
        };
        // Each word independently holds a complete generational Entity or
        // zero. No other data is published by these relaxed stores.
        let Some(ends) = self.element_ends.get() else {
            return (fallback, MIN_SKIP);
        };
        let start = Entity::from_bits(ends.end::<LAST>().load(Ordering::Relaxed));
        (start.or(fallback), 1)
    }

    pub(crate) fn remember_element_end<const LAST: bool>(&self, child: Entity) {
        let ends = self.element_ends.get_or_init(Box::default);
        ends.end::<LAST>()
            .store(child.to_bits().get(), Ordering::Relaxed);
    }

    /// On removal advance the affected starts toward the interior, even
    /// when removing text. Element insertion and bulk teardown reset both.
    pub(crate) fn update_element_ends(
        &mut self,
        removed: Option<(Entity, Option<Entity>, Option<Entity>)>,
    ) {
        let Some(ends) = self.element_ends.get() else {
            return;
        };
        let Some((child, prev, next)) = removed else {
            self.element_ends = once_cell::race::OnceBox::default();
            return;
        };
        for (start, neighbor) in [(&ends.first, next), (&ends.last, prev)] {
            if start.load(Ordering::Relaxed) == child.to_bits().get() {
                start.store(neighbor.map_or(0, |e| e.to_bits().get()), Ordering::Relaxed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_ends_allocate_only_after_a_long_scan_and_do_not_clone() {
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::size_of::<TreeRelation>(), 64);
        let mut dom = crate::EcsDom::new();
        let parent = dom.create_document_fragment_ownerless_fixture();
        let child = dom.create_element_ownerless_fixture("a", crate::Attributes::default());
        for _ in 1..MIN_SKIP {
            let text = dom.create_text_ownerless_fixture(" ");
            assert!(dom.append_child(parent, text));
        }
        assert!(dom.append_child(parent, child));
        assert_eq!(dom.first_element_child(parent), Some(child));
        assert!(dom
            .world()
            .get::<&TreeRelation>(parent)
            .unwrap()
            .element_ends
            .get()
            .is_none());
        let extra = dom.create_text_ownerless_fixture(" ");
        assert!(dom.insert_before(parent, extra, child));
        assert_eq!(dom.first_element_child(parent), Some(child));
        let rel = dom.world().get::<&TreeRelation>(parent).unwrap();
        assert_eq!(rel.element_scan_start::<false>(), (Some(child), 1));
        assert!(TreeRelation::clone(&rel).element_ends.get().is_none());
    }
}
