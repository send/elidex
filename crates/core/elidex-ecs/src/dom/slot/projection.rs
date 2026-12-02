use super::{EcsDom, ManualNodes, ManualSlot, SlotAssignmentMode, StructuralStop};
use crate::{Entity, ShadowRoot};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

type Bucket = (Vec<Entity>, Result<(), StructuralStop>);

/// Direct membership derived for one shadow tree in one DOM state.
/// A caller sharing it across readers must end the pass at the next real DOM mutation.
#[derive(Default)]
pub struct SlotProjection {
    pub(super) buckets: IndexMap<Entity, Bucket>,
    inverse: HashMap<Entity, Entity>,
    discovery_stop: Option<StructuralStop>,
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

    /// The direct slot whose traversal actually admitted this child.
    #[must_use]
    pub fn slot_for(&self, child: Entity) -> Option<Entity> {
        self.inverse.get(&child).copied()
    }

    pub(super) fn take_bucket(&mut self, slot: Entity) -> Bucket {
        self.buckets.swap_remove(&slot).unwrap_or_else(|| {
            (
                vec![],
                Err(self
                    .discovery_stop
                    .unwrap_or(StructuralStop::InconsistentLink(slot))),
            )
        })
    }
}

/// Direct slot buckets already encountered by a composed walk of a stable DOM.
/// The walk may update computed style or generated text while using the buckets.
#[derive(Default)]
pub struct ComposedTraversal {
    slots: HashMap<Entity, Bucket>,
    ancestry: HashMap<Entity, Result<Entity, StructuralStop>>,
    projected_roots: HashSet<Entity>,
}

impl ComposedTraversal {
    /// Read the current owner's children, deriving each host's assignment when
    /// entering its shadow tree. A failed bucket suppresses fallback.
    pub fn children(&mut self, dom: &EcsDom, owner: Entity) -> Vec<Entity> {
        if dom.world.get::<&crate::ShadowHost>(owner).is_ok() {
            let Ok(projection) = dom.slot_projection(owner) else {
                return Vec::new();
            };
            if let Some(root) = dom.get_shadow_root(owner) {
                self.projected_roots.insert(root);
            }
            self.slots.extend(projection.buckets);
            return dom.checked_structural_children(owner).0;
        }
        self.assigned_children(dom, owner)
            .unwrap_or_else(|| dom.checked_structural_children(owner).0)
    }

    /// Read the layout compatibility vector while sharing live slot evidence.
    pub fn compatibility_children(&mut self, dom: &EcsDom, owner: Entity) -> Vec<Entity> {
        if let Some(root) = dom.get_shadow_root(owner) {
            return dom.children(root);
        }
        self.assigned_children(dom, owner)
            .unwrap_or_else(|| dom.children(owner))
    }

    fn assigned_children(&mut self, dom: &EcsDom, owner: Entity) -> Option<Vec<Entity>> {
        if dom.is_slot_element(owner) && !self.slots.contains_key(&owner) {
            let Ok(root) = dom.trace_assignment_root(owner, Some(&mut self.ancestry)) else {
                return Some(Vec::new());
            };
            if dom.is_shadow_root(root) {
                if self.projected_roots.insert(root) {
                    if let Ok(projection) = dom.projection_for_root(root) {
                        self.slots.extend(projection.buckets);
                    }
                }
                if !self.slots.contains_key(&owner) {
                    return Some(Vec::new());
                }
            }
        }
        if let Some((direct, completion)) = self.slots.get(&owner) {
            if !direct.is_empty() || completion.is_err() {
                return Some(direct.clone());
            }
        }
        None
    }
}

impl EcsDom {
    /// DOM §4.2.2.3 find slottables for every slot of a single validated host.
    pub fn slot_projection(&self, host: Entity) -> Result<SlotProjection, StructuralStop> {
        let Ok(link) = self.world.get::<&crate::ShadowHost>(host) else {
            return Ok(SlotProjection::default());
        };
        self.projection_for_attachment(host, link.shadow_root)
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
        let by_name = self.discover_slots(host, root, manual, &mut projection);
        if manual {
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
                            let (siblings, stop) =
                                other_parents.entry(parent).or_insert_with(|| {
                                    let mut children = HashSet::new();
                                    let stop = self.walk_structural_children(parent, parent, |n| {
                                        children.insert(n);
                                    });
                                    (children, stop)
                                });
                            if siblings.contains(&child) {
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
        } else {
            for &slot in by_name.values() {
                projection
                    .buckets
                    .get_mut(&slot)
                    .expect("first named slot")
                    .1 = light_status;
            }
            for child in light {
                #[cfg(any(test, feature = "fixtures"))]
                super::NAME_LOOKUPS.with(|n| n.set(n.get() + 1));
                let name = self.get_attribute(child, "slot").unwrap_or_default();
                if let Some(&slot) = by_name.get(&name) {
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
        Ok(projection)
    }
    pub(super) fn discover_slots(
        &self,
        host: Entity,
        root: Entity,
        manual: bool,
        projection: &mut SlotProjection,
    ) -> HashMap<String, Entity> {
        // Stack entries for outgoing errors run after the already-verified sibling prefix.
        let mut stack = vec![Ok(root)];
        let mut visited = HashSet::new();
        let mut by_name = HashMap::new();
        while let Some(entry) = stack.pop() {
            let node = match entry {
                Ok(node) => node,
                Err(stop) => {
                    projection.discovery_stop = Some(stop);
                    break;
                }
            };
            if !visited.insert(node) {
                projection.discovery_stop = Some(StructuralStop::Repeated(node));
                break;
            }
            if self.is_slot_element(node) {
                projection.buckets.insert(node, (vec![], Ok(())));
                if !manual {
                    #[cfg(any(test, feature = "fixtures"))]
                    super::NAME_LOOKUPS.with(|n| n.set(n.get() + 1));
                    by_name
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
        by_name
    }
}
