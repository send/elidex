//! DOM §§4.2.2.3–4. Named membership is a function of the first slot
//! and the host's direct children. Reads can share a snapshot, but writers
//! compare only the affected input names and never consult that snapshot.
use super::{projection::SlotDiscovery, AssignedSlotHistory, EcsDom, StructuralStop};
use crate::Entity;
use elidex_plugin::DomString;
use std::collections::HashMap;

#[derive(Default)]
struct Snapshot {
    light: u64,
    discovery: u64,
    stamp: u64,
    groups: Option<indexmap::IndexMap<DomString, Vec<Entity>>>,
}

// A route owns no children. Only the exact snapshot that assigned this
// position can interpret it, including a proven empty result.
#[derive(Clone, Copy)]
pub(super) struct ReadPosition {
    host: Entity,
    stamp: u64,
    index: Option<usize>,
}
struct NamedChildren {
    root: Entity,
    counts: HashMap<DomString, usize>,
    light: u64,
    discovery: u64,
    snapshot: Option<Snapshot>,
}

impl NamedChildren {
    fn current(&self) -> Option<&Snapshot> {
        self.snapshot
            .as_ref()
            .filter(|s| s.light == self.light && s.discovery == self.discovery)
    }
    fn bump(&mut self, light: bool) {
        let counter = if light {
            &mut self.light
        } else {
            &mut self.discovery
        };
        *counter = counter.wrapping_add(1);
        if *counter == 0 {
            self.snapshot = None;
        }
    }
    fn change(&mut self, name: DomString, add: bool) {
        if add {
            *self.counts.entry(name).or_default() += 1;
        } else if let Some(n) = self.counts.get_mut(&name) {
            *n -= 1;
            if *n == 0 {
                self.counts.remove(&name);
            }
        }
    }
}

impl EcsDom {
    pub(super) fn attached_named_host(&self, root: Entity) -> Option<Entity> {
        self.shadow_host(root).filter(|&host| {
            self.uses_named_assignment(root)
                && self.get_parent(root) == Some(host)
                && self.reciprocal_shadow_links(host, root)
        })
    }

    pub(super) fn first_named(&self, root: Entity, name: &DomString) -> Option<Entity> {
        self.world
            .get::<&SlotDiscovery>(root)
            .ok()?
            .first
            .get(name)
            .copied()
    }

    pub(super) fn walk_light(
        &self,
        host: Entity,
        root: Entity,
        mut visit: impl FnMut(Entity),
    ) -> Result<Result<(), StructuralStop>, StructuralStop> {
        self.walk_attached_host(host, root, |child| {
            if self.is_slottable(child) {
                visit(child);
            }
        })
    }

    pub(super) fn install_counts(&mut self, root: Entity) {
        let Some(host) = self.attached_named_host(root) else {
            return;
        };
        let mut state = NamedChildren {
            root,
            counts: HashMap::new(),
            light: 0,
            discovery: 0,
            snapshot: None,
        };
        if self
            .walk_light(host, root, |child| {
                state.change(self.get_attribute(child, "slot").unwrap_or_default(), true);
            })
            .is_err()
        {
            return;
        }
        self.world.insert_one(host, state).expect("attached host");
    }

    pub(super) fn retire_counts(&mut self, root: Entity) {
        if let Some(host) = self.shadow_host(root) {
            if self
                .world
                .get::<&NamedChildren>(host)
                .is_ok_and(|s| s.root == root)
            {
                let _ = self.world.remove_one::<NamedChildren>(host);
            }
        }
    }

    pub(super) fn discard_named_snapshots(&mut self) {
        for state in self.world.query_mut::<&mut NamedChildren>() {
            state.snapshot = None;
        }
    }

    pub(super) fn clear_named_counts(&mut self) {
        let hosts: Vec<_> = self
            .world
            .query::<(Entity, &NamedChildren)>()
            .iter()
            .map(|(h, _)| h)
            .collect();
        for host in hosts {
            let _ = self.world.remove_one::<NamedChildren>(host);
        }
    }

    pub(super) fn change_light_name(
        &mut self,
        host: Entity,
        root: Entity,
        old: Option<DomString>,
        new: Option<DomString>,
    ) -> Option<Entity> {
        if self.attached_named_host(root) != Some(host) {
            return None;
        }
        let state = self.world.query_one_mut::<&mut NamedChildren>(host).ok()?;
        if state.root != root {
            return None;
        }
        state.bump(true);
        if let Some(name) = old {
            state.change(name, false);
        }
        let name = new?;
        state.change(name.clone(), true);
        self.first_named(root, &name)
    }

    pub(super) fn publish_named_child(&mut self, node: Entity, slot: Entity) {
        self.world
            .insert_one(node, AssignedSlotHistory(slot))
            .expect("live child");
        self.note_slot_changes(vec![slot]);
    }

    fn populated(&self, host: Entity, root: Entity) -> HashMap<Entity, DomString> {
        let (Ok(state), Ok(table)) = (
            self.world.get::<&NamedChildren>(host),
            self.world.get::<&SlotDiscovery>(root),
        ) else {
            return HashMap::new();
        };
        table
            .first
            .iter()
            .filter(|(name, _)| state.counts.contains_key(*name))
            .map(|(name, &slot)| (slot, name.clone()))
            .collect()
    }

    pub(super) fn named_nonempty(&self, root: Entity) -> Vec<Entity> {
        let Some(host) = self.attached_named_host(root) else {
            return vec![];
        };
        let old = self.populated(host, root);
        self.world
            .get::<&SlotDiscovery>(root)
            .map(|t| {
                t.order
                    .iter()
                    .copied()
                    .filter(|s| old.contains_key(s))
                    .collect()
            })
            .unwrap_or_default()
    }

    // The old discovery still describes the tree immediately before this
    // edge or name change. New and old nonempty groups of different names
    // are disjoint. One light walk updates every incoming history.
    pub(super) fn redistribute(&mut self, root: Entity) -> (Vec<Entity>, Vec<Entity>) {
        let Some(host) = self.attached_named_host(root) else {
            return (vec![], vec![]);
        };
        let old = self.populated(host, root);
        let before = self
            .world
            .remove_one::<SlotDiscovery>(root)
            .unwrap_or_default();
        self.refresh_named_slots(root);
        if let Ok(state) = self.world.query_one_mut::<&mut NamedChildren>(host) {
            state.bump(false);
        }
        let new = self.populated(host, root);
        let Ok(table) = self.world.get::<&SlotDiscovery>(root) else {
            return (vec![], vec![]);
        };
        let changed: Vec<_> = table
            .order
            .iter()
            .copied()
            .filter(|s| old.get(s) != new.get(s))
            .collect();
        let retained: std::collections::HashSet<_> = table.order.iter().copied().collect();
        let detached = before
            .order
            .into_iter()
            .filter(|s| old.contains_key(s) && !retained.contains(s))
            .collect();
        let mut history = Vec::new();
        if changed.iter().any(|s| new.contains_key(s)) {
            let _ = self.walk_light(host, root, |node| {
                if let Some(slot) = table.first_for(self, node) {
                    if old.get(&slot) != new.get(&slot) {
                        history.push((node, slot));
                    }
                }
            });
        }
        drop(table);
        for (node, slot) in history {
            self.world
                .insert_one(node, AssignedSlotHistory(slot))
                .expect("live child");
        }
        (changed, detached)
    }

    pub(super) fn direct_key(&self, slot: Entity, root: Entity) -> Option<(Entity, DomString)> {
        let host = self.attached_named_host(root)?;
        let table = self.world.get::<&SlotDiscovery>(root).ok()?;
        let name = self.get_attribute(slot, "name").unwrap_or_default();
        let state = self.world.get::<&NamedChildren>(host).ok()?;
        (state.root == root
            && table.first.get(&name) == Some(&slot)
            && state.counts.contains_key(&name))
        .then_some((host, name))
    }

    pub(super) fn named_members(&self, slot: Entity, root: Entity) -> Vec<Entity> {
        let Some((host, name)) = self.direct_key(slot, root) else {
            return vec![];
        };
        if let Ok(state) = self.world.get::<&NamedChildren>(host) {
            if let Some(groups) = state.current().and_then(|s| s.groups.as_ref()) {
                return groups.get(&name).cloned().unwrap_or_default();
            }
        }
        let mut nodes = Vec::new();
        let _ = self.walk_light(host, root, |node| {
            if self.get_attribute(node, "slot").unwrap_or_default() == name {
                nodes.push(node);
            }
        });
        nodes
    }

    pub(super) fn with_prepared_members<T>(
        &self,
        slot: Entity,
        read: impl FnOnce(&[Entity]) -> T,
    ) -> Option<T> {
        let pos = self
            .world
            .get::<&super::route::SlotRoute>(slot)
            .ok()?
            .direct?;
        let state = self.world.get::<&NamedChildren>(pos.host).ok()?;
        let snapshot = state.current().filter(|s| s.stamp == pos.stamp)?;
        let nodes = match pos.index {
            Some(i) => snapshot.groups.as_ref()?.get_index(i)?.1.as_slice(),
            None => &[],
        };
        Some(read(nodes))
    }

    /// Prepare repeated shared non-flattened reads of this slot (HTML §4.12.4).
    pub fn prepare_assigned_nodes(&mut self, slot: Entity) {
        if self.with_prepared_members(slot, |_| ()).is_none() {
            self.prepare_direct_read(slot);
        }
    }

    pub(super) fn prepare_direct_read(&mut self, slot: Entity) {
        if self.prepared_route(slot).is_none() {
            self.prepare_slot_route(slot);
        }
        let Ok(Some(root)) = self.slot_tree_root(slot) else {
            return;
        };
        let Some(host) = self.attached_named_host(root) else {
            return;
        };
        let Ok(table) = self.world.get::<&SlotDiscovery>(root) else {
            return;
        };
        if table.stop.is_some() {
            return;
        }
        let name = self.get_attribute(slot, "name").unwrap_or_default();
        let first = table.first.get(&name) == Some(&slot);
        drop(table);
        let Ok(state) = self.world.get::<&NamedChildren>(host) else {
            return;
        };
        if state.root != root {
            return;
        }
        let populated = first && state.counts.contains_key(&name);
        let fill = populated && state.current().is_none_or(|s| s.groups.is_none());
        drop(state);
        let mut groups = indexmap::IndexMap::<DomString, Vec<Entity>>::new();
        if fill
            && !matches!(
                self.walk_light(host, root, |node| {
                    groups
                        .entry(self.get_attribute(node, "slot").unwrap_or_default())
                        .or_default()
                        .push(node);
                }),
                Ok(Ok(()))
            )
        {
            return;
        }
        let state = self
            .world
            .query_one_mut::<&mut NamedChildren>(host)
            .expect("attached host");
        if state.current().is_none() {
            // Never recycle a stamp, even across detach and reattachment.
            let Some(stamp) = self.last_slot_snapshot.checked_add(1) else {
                return;
            };
            self.last_slot_snapshot = stamp;
            state.snapshot = Some(Snapshot {
                light: state.light,
                discovery: state.discovery,
                stamp,
                groups: None,
            });
        }
        let snapshot = state.snapshot.as_mut().expect("current snapshot");
        if fill {
            snapshot.groups = Some(groups);
        }
        let index = if populated {
            let Some(i) = snapshot.groups.as_ref().and_then(|g| g.get_index_of(&name)) else {
                return;
            };
            Some(i)
        } else {
            None
        };
        let position = ReadPosition {
            host,
            stamp: snapshot.stamp,
            index,
        };
        if let Ok(route) = self
            .world
            .query_one_mut::<&mut super::route::SlotRoute>(slot)
        {
            route.direct = Some(position);
        }
    }
}

#[cfg(test)]
impl EcsDom {
    pub(in crate::dom) fn has_named_state(&self, host: Entity) -> bool {
        self.world.get::<&NamedChildren>(host).is_ok()
    }

    pub(in crate::dom) fn snapshot_stamp(&self, host: Entity) -> Option<u64> {
        self.world
            .get::<&NamedChildren>(host)
            .ok()?
            .current()
            .map(|s| s.stamp)
    }

    pub(in crate::dom) fn assert_light_counts(&self, host: Entity, expected: &[(&str, usize)]) {
        let state = self.world.get::<&NamedChildren>(host).unwrap();
        assert_eq!(
            state.counts,
            expected
                .iter()
                .map(|&(k, n)| (DomString::from(k), n))
                .collect()
        );
    }
}
