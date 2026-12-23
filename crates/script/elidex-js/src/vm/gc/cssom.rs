//! CSSOM §6.4. Wrappers in a sheet or removed subtree keep one another alive.
//! Activate each component once during tracing, including wrappers reached
//! through an expando or an ephemeron. The session owns no JS references.

use std::collections::{HashMap, HashSet};

use super::super::host_data::HostData;
use super::super::value::{Object, ObjectId, ObjectKind};
use elidex_ecs::Entity;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Component {
    Sheet(Entity),
    Removed(u64),
}

#[derive(Default)]
pub(super) struct CssomEdges {
    roots: HashMap<ObjectId, Component>,
    wrappers: HashMap<Component, Vec<ObjectId>>,
    pub(super) live_removed: HashSet<u64>,
}

impl CssomEdges {
    pub(super) fn snapshot(
        host: Option<&mut HostData>,
        objects: &[Option<Object>],
        active: &HashMap<Entity, HashSet<u64>>,
    ) -> Self {
        let mut edges = Self::default();
        let Some(hd) = host else {
            return edges;
        };
        // The root pass already marks every interned active rule and sheet
        // for a cached node. Without a removed tree there are no extra
        // edges to build when every active owner has that direct root.
        if hd.is_bound()
            && hd.session().detached_rules.roots().is_empty()
            && active
                .keys()
                .all(|&owner| hd.get_cached_wrapper(owner).is_some())
        {
            return edges;
        }
        // Membership is unavailable between turns. Conservatively group
        // by owner until the next bound GC separates deleted subtrees.
        let members = if hd.is_bound() {
            Some(hd.session().detached_rules.roots())
        } else {
            None
        };
        // An uninterned object can still be reachable through JavaScript.
        // Build both directions from the objects themselves.
        for (index, slot) in objects.iter().enumerate() {
            let Some(object) = slot else { continue };
            let (bits, rule) = match object.kind {
                ObjectKind::CSSStyleSheet { entity_bits } => (entity_bits, None),
                ObjectKind::CSSRuleList {
                    sheet_entity_bits,
                    parent,
                } => (sheet_entity_bits, parent),
                ObjectKind::CSSStyleRule {
                    sheet_entity_bits,
                    rule_id,
                }
                | ObjectKind::CSSRuleStyleDeclaration {
                    sheet_entity_bits,
                    rule_id,
                } => (sheet_entity_bits, Some(rule_id)),
                _ => continue,
            };
            let Some(owner) = Entity::from_bits(bits) else {
                continue;
            };
            let component = match (members, rule) {
                (None, _) | (_, None) => Some(Component::Sheet(owner)),
                (Some(members), Some(id)) => members
                    .get(&(owner, id))
                    .copied()
                    .map(Component::Removed)
                    .or_else(|| {
                        active
                            .get(&owner)?
                            .contains(&id)
                            .then_some(Component::Sheet(owner))
                    }),
            };
            if let Some(root) = component {
                let id = ObjectId(u32::try_from(index).expect("VM object index fits ObjectId"));
                edges.roots.insert(id, root);
                // A fresh root list can reach its sheet, but the sheet
                // cannot retrieve a previous, uncached list.
                if !matches!(object.kind, ObjectKind::CSSRuleList { parent: None, .. }) {
                    edges.wrappers.entry(root).or_default().push(id);
                }
            }
        }
        edges
    }

    pub(super) fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    pub(super) fn trace(&mut self, id: ObjectId, marks: &mut [u64], work: &mut Vec<u32>) {
        if let Some(&root) = self.roots.get(&id) {
            // Remove on first activation, including ephemeron and keep-alive roots.
            if let Some(wrappers) = self.wrappers.remove(&root) {
                if let Component::Removed(id) = root {
                    self.live_removed.insert(id);
                }
                for member in wrappers {
                    super::mark_object(member, marks, work);
                }
            }
        }
    }
}
