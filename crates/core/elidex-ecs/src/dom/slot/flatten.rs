//! DOM §4.2.2.3, find flattened slottables.
use super::{EcsDom, SlotProjection, StructuralStop};
use crate::Entity;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

type CheckedChildren = (Vec<Entity>, Result<(), StructuralStop>);
type Views = HashMap<Entity, Result<Arc<SlotProjection>, StructuralStop>>;

impl EcsDom {
    pub(super) fn flatten_input(
        &self,
        slot: Entity,
        view: &Result<Arc<SlotProjection>, StructuralStop>,
    ) -> Result<CheckedChildren, StructuralStop> {
        let direct = view
            .as_ref()
            .map_err(|e| *e)?
            .copy_members(self, slot)
            .ok_or(StructuralStop::InconsistentLink(slot))?;
        if direct.0.is_empty() && direct.1.is_ok() {
            let (mut children, status) = self.checked_structural_children(slot);
            children.retain(|&child| self.is_slottable(child));
            return Ok((children, status));
        }
        Ok(direct)
    }
}

struct Frame {
    slot: Entity,
    children: std::vec::IntoIter<Entity>,
    status: Result<(), StructuralStop>,
}

// Both shared and exclusive reads hold direct attachment evidence for the query.
// Each frame delays its outgoing stop until all children in its verified prefix finish.
pub(super) fn flatten_slot(
    slot: Entity,
    mut input: impl FnMut(Entity, &mut Views) -> Result<Option<CheckedChildren>, StructuralStop>,
) -> CheckedChildren {
    let mut views = Views::new();
    let mut path = HashSet::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut leaves = Vec::new();
    let mut next = Some(slot);
    loop {
        if let Some(node) = next.take() {
            if path.contains(&node) {
                return (leaves, Err(StructuralStop::Repeated(node)));
            }
            match input(node, &mut views) {
                Ok(Some((children, status))) => {
                    path.insert(node);
                    frames.push(Frame {
                        slot: node,
                        children: children.into_iter(),
                        status,
                    });
                }
                Ok(None) if !frames.is_empty() => leaves.push(node),
                Ok(None) => return (leaves, Ok(())),
                Err(stop) => return (leaves, Err(stop)),
            }
        }
        let Some(frame) = frames.last_mut() else {
            return (leaves, Ok(()));
        };
        next = frame.children.next();
        if next.is_none() {
            if let Err(stop) = frame.status {
                return (leaves, Err(stop));
            }
            path.remove(&frame.slot);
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
        let result = flatten_slot(outer, |node, _| {
            if node == outer {
                Ok(Some((
                    vec![p, inner, sentinel],
                    Err(StructuralStop::InconsistentLink(outer)),
                )))
            } else if node == inner {
                Ok(Some((vec![r], Err(first_stop))))
            } else {
                assert_ne!(node, sentinel);
                Ok(None)
            }
        });
        assert_eq!(result, (vec![p, r], Err(first_stop)));
    }
}
