use super::{EcsDom, ManualNodes, ManualSlot, SlotAssignmentMode, StructuralStop};
use crate::{Entity, ShadowRoot};
use elidex_plugin::DomString;
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

#[cfg(any(test, feature = "fixtures"))]
thread_local! {
    #[cfg(test)]
    static LAST_BUILD_ROOT: std::cell::Cell<Option<Entity>> = const {std::cell::Cell::new(None)};
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static BUCKET_COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static MEMBER_COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// DOM §4.2.2.3. Keep tree order even for slots shadowed by a preceding name.
#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct SlotDiscovery {
    pub(super) order: Vec<Entity>,
    pub(super) first: HashMap<DomString, Entity>,
    pub(super) stop: Option<StructuralStop>,
}

impl SlotDiscovery {
    pub(super) fn first_for(&self, dom: &EcsDom, child: Entity) -> Option<Entity> {
        dom.with_attribute(child, "slot", |name| {
            self.first
                .get(name.unwrap_or(&DomString::default()))
                .copied()
        })
    }

    pub(super) fn seed(&self, projection: &mut SlotProjection) {
        projection.discovery_stop = self.stop;
        projection
            .buckets
            .extend(self.order.iter().map(|&slot| (slot, (vec![], Ok(())))));
    }
}

type Bucket = (Vec<Entity>, Result<(), StructuralStop>);

/// Direct membership derived for one shadow tree in one DOM state.
/// A caller sharing it across readers must end the pass at the next real DOM mutation.
#[derive(Default)]
pub(super) struct SlotProjection {
    pub(super) buckets: IndexMap<Entity, Bucket>,
    inverse: HashMap<Entity, Entity>,
    pub(super) discovery_stop: Option<StructuralStop>,
    pub(super) complete: bool,
}

impl SlotProjection {
    /// Verified members of a discovered slot, including a partial prefix.
    pub fn members(
        &self,
        dom: &EcsDom,
        slot: Entity,
    ) -> Option<(&[Entity], Result<(), StructuralStop>)> {
        self.buckets
            .get(&slot)
            .map(|(nodes, status)| (nodes.as_slice(), *status))
            .or_else(|| {
                let stop = self.discovery_stop?;
                dom.is_slot_element(slot)
                    .then_some(([].as_slice(), Err(stop)))
            })
    }

    pub(super) fn copy_members(&self, dom: &EcsDom, slot: Entity) -> Option<Bucket> {
        self.members(dom, slot).map(|(members, status)| {
            #[cfg(any(test, feature = "fixtures"))]
            {
                BUCKET_COPIES.with(|n| n.set(n.get() + 1));
                MEMBER_COPIES.with(|n| n.set(n.get() + members.len()));
            }
            (members.to_vec(), status)
        })
    }

    /// The direct slot whose traversal actually admitted this child.
    #[must_use]
    pub fn slot_for(&self, child: Entity) -> Option<Entity> {
        self.inverse.get(&child).copied()
    }
}

impl EcsDom {
    /// Counts root constructions, bucket copies and copied member IDs, excluding stored-list writes.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn slot_projection_work_fixture(&self) -> [usize; 3] {
        [
            BUILDS.with(std::cell::Cell::get),
            BUCKET_COPIES.with(std::cell::Cell::get),
            MEMBER_COPIES.with(std::cell::Cell::get),
        ]
    }

    #[cfg(test)]
    pub(in crate::dom) fn last_projection_build_root() -> Option<Entity> {
        LAST_BUILD_ROOT.with(std::cell::Cell::get)
    }

    pub(super) fn projection_for_root(
        &self,
        root: Entity,
    ) -> Result<SlotProjection, StructuralStop> {
        let host = self
            .shadow_host(root)
            .ok_or(StructuralStop::InvalidRedirect(root))?;
        self.projection_for_attachment(host, root)
    }

    fn projection_for_attachment(
        &self,
        host: Entity,
        root: Entity,
    ) -> Result<SlotProjection, StructuralStop> {
        let mut projection = SlotProjection::default();
        #[cfg(any(test, feature = "fixtures"))]
        BUILDS.with(|n| n.set(n.get() + 1));
        #[cfg(test)]
        LAST_BUILD_ROOT.with(|last| last.set(Some(root)));
        let mut light = Vec::new();
        let light_status = self.walk_attached_host(host, root, |node| {
            if self.is_slottable(node) {
                light.push(node);
            }
        })?;
        let manual = self
            .world
            .get::<&ShadowRoot>(root)
            .map_err(|_| StructuralStop::InvalidRedirect(root))?
            .slot_assignment
            == SlotAssignmentMode::Manual;

        if manual {
            self.discover_slots(host, root, false).seed(&mut projection);
            self.project_manual_members(host, light, light_status, &mut projection);
        } else {
            let table = self.world.get::<&SlotDiscovery>(root);
            let local;
            let discovery = if let Ok(ref table) = table {
                &**table
            } else {
                local = self.discover_slots(host, root, true);
                &local
            };
            discovery.seed(&mut projection);
            for &slot in discovery.first.values() {
                projection
                    .buckets
                    .get_mut(&slot)
                    .expect("first named slot")
                    .1 = light_status;
            }
            for child in light {
                #[cfg(any(test, feature = "fixtures"))]
                super::NAME_LOOKUPS.with(|n| n.set(n.get() + 1));
                if let Some(slot) = discovery.first_for(self, child) {
                    projection
                        .buckets
                        .get_mut(&slot)
                        .expect("name from discovered slot")
                        .0
                        .push(child);
                    projection.inverse.insert(child, slot);
                }
            }
        }
        projection.complete = light_status.is_ok()
            && projection.discovery_stop.is_none()
            && projection
                .buckets
                .values()
                .all(|(_, status)| status.is_ok());
        Ok(projection)
    }

    fn project_manual_members(
        &self,
        host: Entity,
        light: Vec<Entity>,
        light_status: Result<(), StructuralStop>,
        projection: &mut SlotProjection,
    ) {
        let reachable: HashSet<_> = light.into_iter().collect();
        let mut other_parents = HashMap::new();
        for (&slot, (admitted, status)) in &mut projection.buckets {
            let Ok(nodes) = self.world.get::<&ManualNodes>(slot) else {
                continue;
            };
            for &child in &nodes.0 {
                // A repeated edge can point back into the verified prefix.
                let verified = reachable.contains(&child);
                if !verified && light_status.is_err_and(|stop| stop.entity() == child) {
                    *status = light_status;
                    break;
                }
                match self.get_parent(child) {
                    None if self
                        .world
                        .get::<&crate::components::TreeRelation>(child)
                        .is_ok() =>
                    {
                        continue
                    }
                    Some(parent) if parent != host => {
                        let (included, stop) = if let Some(prefix) = self.checked_prefix(parent) {
                            prefix.membership(child)
                        } else {
                            other_parents
                                .entry(parent)
                                .or_insert_with(|| self.build_checked_prefix(parent))
                                .membership(child)
                        };
                        if included {
                            continue;
                        }
                        *status = Err(stop
                            .err()
                            .unwrap_or(StructuralStop::InconsistentLink(child)));
                        break;
                    }
                    None => {
                        *status = Err(StructuralStop::MissingRelation(child));
                        break;
                    }
                    _ => {}
                }
                if child == slot
                    || !verified
                    || self.world.get::<&ManualSlot>(child).map(|s| s.0) != Ok(slot)
                {
                    *status = Err(light_status
                        .err()
                        .unwrap_or(StructuralStop::InconsistentLink(child)));
                    break;
                }
                admitted.push(child);
                projection.inverse.insert(child, slot);
            }
        }
    }

    pub(super) fn discover_slots(&self, host: Entity, root: Entity, named: bool) -> SlotDiscovery {
        // Stack entries for outgoing errors run after the already-verified sibling prefix.
        let mut stack = vec![Ok(root)];
        let mut visited = HashSet::new();
        let mut discovery = SlotDiscovery::default();
        while let Some(entry) = stack.pop() {
            let node = match entry {
                Ok(node) => node,
                Err(stop) => {
                    discovery.stop = Some(stop);
                    break;
                }
            };
            if !visited.insert(node) {
                discovery.stop = Some(StructuralStop::Repeated(node));
                break;
            }
            if self.is_slot_element(node) {
                discovery.order.push(node);
                if named {
                    #[cfg(any(test, feature = "fixtures"))]
                    super::NAME_LOOKUPS.with(|n| n.set(n.get() + 1));
                    discovery
                        .first
                        .entry(self.get_attribute(node, "name").unwrap_or_default())
                        .or_insert(node);
                }
            }
            let mut children = Vec::new();
            let result = self.walk_structural_children(host, node, |child| {
                if !self.is_shadow_root(child) {
                    children.push(child);
                }
            });
            if let Err(stop) = result {
                stack.push(Err(stop));
            }
            stack.extend(children.into_iter().rev().map(Ok));
        }
        discovery
    }
}
