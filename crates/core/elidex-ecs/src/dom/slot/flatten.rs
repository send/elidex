//! DOM §4.2.2.3, find flattened slottables.
use super::{EcsDom, SlotProjection, StructuralStop};
use crate::Entity;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// A verified edge through a slot in the recursive projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotOrigin {
    pub slot: Entity,
    pub root: Entity,
    pub fallback: bool,
}

/// Ordered children for one expansion frame, with its first structural interruption.
pub struct SlotExpansion {
    pub origin: SlotOrigin,
    pub children: Vec<Entity>,
    pub status: Result<(), StructuralStop>,
}
type Views = HashMap<Entity, Result<Arc<SlotProjection>, StructuralStop>>;

impl EcsDom {
    fn flatten_input(
        &self,
        slot: Entity,
        root: Entity,
        view: &Result<Arc<SlotProjection>, StructuralStop>,
    ) -> Result<SlotExpansion, StructuralStop> {
        let direct = view
            .as_ref()
            .map_err(|e| *e)?
            .copy_members(self, slot)
            .ok_or(StructuralStop::InconsistentLink(slot))?;
        // DOM §4.2.2.3 steps 3–4 select slottable children only on a complete, empty assignment.
        let fallback = direct.0.is_empty() && direct.1.is_ok();
        let (children, status) = if fallback {
            let (mut children, status) = self.checked_structural_children(slot);
            children.retain(|&child| self.is_slottable(child));
            (children, status)
        } else {
            direct
        };
        Ok(SlotExpansion {
            origin: SlotOrigin {
                slot,
                root,
                fallback,
            },
            children,
            status,
        })
    }

    /// First expansion step for a slot visited by an exclusive structural reader.
    pub fn slot_expansion(
        &mut self,
        slot: Entity,
    ) -> Result<Option<SlotExpansion>, StructuralStop> {
        self.exclusive_expansion(slot, Self::writer_projection)
    }

    fn exclusive_expansion(
        &mut self,
        slot: Entity,
        projection: impl FnOnce(&mut Self, Entity) -> Result<Arc<SlotProjection>, StructuralStop>,
    ) -> Result<Option<SlotExpansion>, StructuralStop> {
        if !self.is_slot_element(slot) {
            return Ok(None);
        }
        self.prepare_slot_route(slot);
        let Some(root) = self.slot_tree_root(slot)? else {
            return Ok(None);
        };
        let view = projection(self, root);
        self.flatten_input(slot, root, &view).map(Some)
    }

    /// HTML §4.12.4. Publish each entered attachment on demand when reading live membership.
    pub fn assigned_nodes_exclusive(&mut self, slot: Entity, flatten: bool) -> Vec<Entity> {
        if !flatten {
            if let Some(nodes) = self.with_prepared_members(slot, <[Entity]>::to_vec) {
                return nodes;
            }
            self.prepare_direct_read(slot);
            return self.assigned_nodes(slot, false);
        }
        let mut views = Views::new();
        let mut leaves = Vec::new();
        let _ = flatten_slot(
            slot,
            |candidate| {
                self.exclusive_expansion(candidate, |dom, root| {
                    views
                        .entry(root)
                        .or_insert_with(|| dom.writer_projection(root))
                        .clone()
                })
            },
            |node, _| leaves.push(node),
        );
        leaves
    }

    /// DOM §4.2.2.3. Origins run from the requested slot to each leaf's direct flat parent.
    pub fn visit_flattened_slot(
        &self,
        slot: Entity,
        visit: impl FnMut(Entity, &[SlotOrigin]),
    ) -> Result<(), StructuralStop> {
        let mut views = Views::new();
        let mut roots = HashMap::new();
        flatten_slot(
            slot,
            |candidate| {
                if !self.is_slot_element(candidate) {
                    return Ok(None);
                }
                // Retain verified suffixes for this immutable query. A stop ends the query.
                let (root, path) =
                    self.trace_slot_route_with(candidate, |node| roots.get(&node).copied());
                let root = root?;
                roots.extend(path.into_keys().map(|node| (node, root)));
                // DOM §4.2.2.3 step 2 returns empty for a starting slot outside a shadow tree.
                if !self.is_shadow_root(root) {
                    return Ok(None);
                }
                let view = views
                    .entry(root)
                    .or_insert_with(|| self.shared_root_projection(root));
                self.flatten_input(candidate, root, view).map(Some)
            },
            visit,
        )
    }
}

struct Frame {
    children: std::vec::IntoIter<Entity>,
    status: Result<(), StructuralStop>,
}

// Both shared and exclusive reads hold direct attachment evidence for the query.
// Engine first-stop policy: each frame delays its outgoing stop until all children in its verified prefix finish.
fn flatten_slot(
    slot: Entity,
    mut input: impl FnMut(Entity) -> Result<Option<SlotExpansion>, StructuralStop>,
    mut visit: impl FnMut(Entity, &[SlotOrigin]),
) -> Result<(), StructuralStop> {
    let mut path = HashSet::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut origins = Vec::new();
    // The ID adapters borrow the active path. Check the actual callback argument
    // in tests so copying the path for every leaf is observable even for Copy IDs.
    #[cfg(test)]
    let active_buffer = std::cell::Cell::new(std::ptr::null());
    #[cfg(test)]
    let mut visit = |node, path: &[SlotOrigin]| {
        assert_eq!(path.as_ptr(), active_buffer.get());
        visit(node, path);
    };
    let mut next = Some(slot);
    loop {
        if let Some(node) = next.take() {
            if path.contains(&node) {
                return Err(StructuralStop::Repeated(node));
            }
            // DOM §4.2.2.3 steps 5.1–5.2 expand shadow-rooted slots and emit other members.
            match input(node)? {
                Some(SlotExpansion {
                    origin,
                    children,
                    status,
                }) => {
                    path.insert(node);
                    origins.push(origin);
                    #[cfg(test)]
                    active_buffer.set(origins.as_ptr());
                    frames.push(Frame {
                        children: children.into_iter(),
                        status,
                    });
                }
                None if !frames.is_empty() => visit(node, &origins),
                None => return Ok(()),
            }
        }
        let Some(frame) = frames.last_mut() else {
            return Ok(());
        };
        next = frame.children.next();
        if next.is_none() {
            frame.status?;
            let origin = origins.pop().expect("one origin per active frame");
            path.remove(&origin.slot);
            frames.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inner_stop_precedes_remaining_siblings_and_enclosing_stop() {
        let mut world = hecs::World::new();
        let [outer, p, inner, r, sentinel] = std::array::from_fn(|_| world.spawn(()));
        let first_stop = StructuralStop::MissingRelation(r);
        let mut leaves = Vec::new();
        let result = flatten_slot(
            outer,
            |node| {
                let origin = SlotOrigin {
                    root: outer,
                    slot: node,
                    fallback: node == inner,
                };
                if node == outer {
                    Ok(Some(SlotExpansion {
                        origin,
                        children: vec![p, inner, sentinel],
                        status: Err(StructuralStop::InconsistentLink(outer)),
                    }))
                } else if node == inner {
                    Ok(Some(SlotExpansion {
                        origin,
                        children: vec![r],
                        status: Err(first_stop),
                    }))
                } else {
                    assert_ne!(node, sentinel);
                    Ok(None)
                }
            },
            |leaf, origins| leaves.push((leaf, origins.last().unwrap().slot)),
        );
        assert_eq!(leaves, [(p, outer), (r, inner)]);
        assert_eq!(result, Err(first_stop));
    }
    #[test]
    fn stack_expansion_tracks_only_slots_still_on_the_path() {
        std::thread::Builder::new()
            .stack_size(128 * 1024)
            .spawn(|| {
                let mut world = hecs::World::new();
                let slots: Vec<_> = (0..8192).map(|_| world.spawn(())).collect();
                let leaf = world.spawn(());
                let root = world.spawn(());
                let next: HashMap<_, _> = slots
                    .iter()
                    .copied()
                    .zip(slots.iter().copied().skip(1).chain(Some(leaf)))
                    .collect();
                for repeat in [false, true] {
                    let mut seen = 0;
                    let result = flatten_slot(
                        slots[0],
                        |slot| {
                            let Some(&child) = next.get(&slot) else {
                                return Ok(None);
                            };
                            let mut children = vec![child];
                            if slot == slots[0] {
                                children.push(child);
                            }
                            if repeat && child == leaf {
                                children.push(slots[0]);
                            }
                            Ok(Some(SlotExpansion {
                                origin: SlotOrigin {
                                    slot,
                                    root,
                                    fallback: true,
                                },
                                children,
                                status: Ok(()),
                            }))
                        },
                        |node, path| {
                            assert_eq!(node, leaf);
                            assert_eq!(path.len(), slots.len());
                            seen += 1;
                        },
                    );
                    if repeat {
                        assert_eq!(result, Err(StructuralStop::Repeated(slots[0])));
                        assert_eq!(seen, 1);
                    } else {
                        assert_eq!(result, Ok(()));
                        assert_eq!(seen, 2);
                    }
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
