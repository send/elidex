//! DOM §4.2.2.3. Discovery depends on the shadow tree, not on host children.
use super::{projection::SlotDiscovery, EcsDom};
use crate::{dom::tree::SiblingIndex, Entity};

#[cfg(test)]
thread_local! {
    pub(in crate::dom) static DIRECT_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) enum AssignmentLookup {
    Named(Option<Entity>),
    Projection,
}

impl EcsDom {
    pub(in crate::dom) fn initialize_named_slots(&mut self, root: Entity) {
        if self.uses_named_assignment(root) {
            if self.get_first_child(root).is_some() {
                self.refresh_named_slots(root);
            } else {
                self.world
                    .insert_one(root, SlotDiscovery::default())
                    .expect("live shadow root");
            }
        }
    }

    pub(in crate::dom) fn forget_named_slots(&mut self, root: Entity) {
        let _ = self.world.remove_one::<SlotDiscovery>(root);
    }

    pub(super) fn refresh_named_slots(&mut self, root: Entity) {
        let Some(host) = self.shadow_host(root).filter(|&host| {
            self.uses_named_assignment(root)
                && self.get_parent(root) == Some(host)
                && self.reciprocal_shadow_links(host, root)
        }) else {
            self.forget_named_slots(root);
            return;
        };
        let table = self.discover_slots(host, root, true);
        self.world
            .insert_one(root, table)
            .expect("live shadow root");
    }

    /// Manual assignment and disputed links require a checked projection.
    pub(super) fn named_assignment(&self, root: Entity, node: Entity) -> AssignmentLookup {
        if matches!(self.sibling_index, SiblingIndex::WalkOnly) {
            return AssignmentLookup::Projection;
        }
        let (Ok(table), Some(host)) = (
            self.world.get::<&SlotDiscovery>(root),
            self.get_parent(node),
        ) else {
            return AssignmentLookup::Projection;
        };
        if table.stop.is_some()
            || self.get_parent(root) != Some(host)
            || !self.reciprocal_shadow_links(host, root)
        {
            return AssignmentLookup::Projection;
        }
        if !self.is_slottable(node) {
            return AssignmentLookup::Named(None);
        }
        if let Some(answer) = self.prepared_inverse(host, root, node) {
            return answer;
        }
        #[cfg(test)]
        DIRECT_LOOKUPS.with(|n| n.set(n.get() + 1));
        AssignmentLookup::Named(table.first_for(self, node))
    }

    #[cfg(any(test, feature = "fixtures"))]
    pub(super) fn refresh_fixture_slots(&mut self) {
        // A raw edit may even remove the ShadowRoot component itself.
        let mut roots: std::collections::HashSet<_> = self
            .world
            .query::<(Entity, &SlotDiscovery)>()
            .iter()
            .map(|(e, _)| e)
            .collect();
        roots.extend(
            self.world
                .query::<(Entity, &crate::ShadowRoot)>()
                .iter()
                .map(|(e, _)| e),
        );
        for root in roots {
            self.refresh_named_slots(root);
        }
    }
}

#[cfg(test)]
impl EcsDom {
    pub(in crate::dom) fn assert_named_slots(&self, root: Entity, order: &[Entity]) {
        let host = self.checked_shadow_host(root).unwrap().unwrap();
        let fresh = self.discover_slots(host, root, true);
        assert_eq!(fresh.order, order);
        assert_eq!(*self.world.get::<&SlotDiscovery>(root).unwrap(), fresh);
    }
}
