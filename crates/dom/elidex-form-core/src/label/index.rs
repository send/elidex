//! HTML §4.10.4 reverse association, shared by controls in one tree.

use std::collections::HashMap;

use super::{find_label_target_with, is_label, is_labelable_element, EcsDom, Entity};

#[cfg(test)]
thread_local! {
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct LabelIndex {
    version: u64,
    labels: HashMap<Entity, Vec<Entity>>,
}

impl LabelIndex {
    fn build(dom: &EcsDom, root: Entity, version: u64) -> Self {
        #[cfg(test)]
        BUILDS.set(BUILDS.get() + 1);
        let mut ids = HashMap::new();
        let mut labels: Vec<(Entity, Option<Entity>)> = Vec::new();
        // Open labels still waiting for their first labelable descendant.
        // Each enters and leaves this stack once, even for nested labels.
        let mut pending: Vec<usize> = Vec::new();
        for (node, leaving) in super::tree_steps(dom, root) {
            if leaving {
                if pending.last().is_some_and(|&i| labels[i].0 == node) {
                    pending.pop();
                }
                continue;
            }
            if let Some(id) = dom.get_attribute(node, "id").filter(|id| !id.is_empty()) {
                ids.entry(id).or_insert(node);
            }
            if is_label(dom, node) {
                pending.push(labels.len());
                labels.push((node, None));
            } else if !pending.is_empty() && is_labelable_element(dom, node) {
                for i in pending.drain(..) {
                    labels[i].1 = Some(node);
                }
            }
        }

        // Resolve after traversal so a label can name a later control.
        let mut index = Self {
            version,
            labels: HashMap::new(),
        };
        for (label, first) in labels {
            if let Some(control) =
                find_label_target_with(dom, label, |id| ids.get(id).copied(), || first)
            {
                index.labels.entry(control).or_default().push(label);
            }
        }
        index
    }

    fn copy_labels(&self, control: Entity, out: &mut Vec<Entity>) {
        if let Some(labels) = self.labels.get(&control) {
            out.extend_from_slice(labels);
        }
    }
}

/// Only the labels getter writes this derived component. The component
/// belongs to the current root and dies with it.
pub fn ensure_label_index(dom: &mut EcsDom, control: Entity) {
    let root = dom.find_tree_root(control);
    let version = dom.inclusive_descendants_version(root);
    if dom
        .world()
        .get::<&LabelIndex>(root)
        .is_ok_and(|index| index.version == version)
    {
        return;
    }
    // Wrapping a detached tree can leave an index on every former
    // root. Only current roots can supply an index to a reader.
    let former_roots: Vec<_> = dom
        .world()
        .query::<(Entity, &LabelIndex)>()
        .iter()
        .filter_map(|(node, _)| {
            (dom.get_parent(node).is_some() && !dom.is_shadow_root(node)).then_some(node)
        })
        .collect();
    for node in former_roots {
        let _ = dom.world_mut().remove_one::<LabelIndex>(node);
    }
    let index = LabelIndex::build(dom, root, version);
    let _ = dom.world_mut().insert_one(root, index);
}

/// Append the associated labels in tree order. A retained list may be
/// read after a mutation or move without another getter call. In that
/// case the read rebuilds only its own snapshot and leaves the tree alone.
pub fn labels_for_control(dom: &EcsDom, control: Entity, out: &mut Vec<Entity>) {
    let root = dom.find_tree_root(control);
    let version = dom.inclusive_descendants_version(root);
    if let Ok(index) = dom.world().get::<&LabelIndex>(root) {
        if index.version == version {
            index.copy_labels(control, out);
            return;
        }
    }
    LabelIndex::build(dom, root, version).copy_labels(control, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;

    fn element(dom: &mut EcsDom, tag: &'static str) -> Entity {
        dom.create_element_ownerless_fixture(tag, Attributes::default())
    }

    fn wrap_deeply(dom: &mut EcsDom, mut node: Entity) -> Entity {
        for _ in 0..10_001 {
            let parent = element(dom, "div");
            assert!(dom.append_child(parent, node));
            node = parent;
        }
        node
    }

    #[test]
    fn labels_include_an_outer_label_beyond_ten_thousand_ancestors() {
        let mut dom = EcsDom::new();
        let input = element(&mut dom, "input");
        let outer = wrap_deeply(&mut dom, input);
        let label = element(&mut dom, "label");
        assert!(dom.append_child(label, outer));
        ensure_label_index(&mut dom, input);
        let mut out = vec![];
        labels_for_control(&dom, input, &mut out);
        assert_eq!(out, [label]);
    }

    #[test]
    fn labels_resolve_for_from_beyond_ten_thousand_ancestors() {
        let mut dom = EcsDom::new();
        let label = element(&mut dom, "label");
        let _ = dom.set_attribute(label, "for", "x");
        let outer = wrap_deeply(&mut dom, label);
        let root = element(&mut dom, "div");
        let input = element(&mut dom, "input");
        let _ = dom.set_attribute(input, "id", "x");
        assert!(dom.insert_children_before(root, &[outer, input], None));
        assert_eq!(super::super::find_label_target(&dom, label), Some(input));
    }

    #[test]
    fn labels_index_drops_former_roots_on_rebuild() {
        let mut dom = EcsDom::new();
        let input = element(&mut dom, "input");
        let mut root = element(&mut dom, "label");
        assert!(dom.append_child(root, input));
        ensure_label_index(&mut dom, input);
        for _ in 0..100 {
            let parent = element(&mut dom, "div");
            assert!(dom.append_child(parent, root));
            root = parent;
            ensure_label_index(&mut dom, input);
        }
        assert_eq!(dom.world().query::<&LabelIndex>().iter().count(), 1);
        assert!(dom.world().get::<&LabelIndex>(root).is_ok());
    }

    #[test]
    fn labels_include_the_first_match_in_a_wide_tree() {
        let mut dom = EcsDom::new();
        let root = element(&mut dom, "label");
        let first = element(&mut dom, "input");
        let last = element(&mut dom, "input");
        let explicit = element(&mut dom, "label");
        let _ = dom.set_attribute(first, "id", "x");
        let _ = dom.set_attribute(last, "id", "x");
        let _ = dom.set_attribute(explicit, "for", "x");
        let mut children = vec![first];
        children.extend((0..10_000).map(|_| element(&mut dom, "span")));
        children.extend([last, explicit]);
        assert!(dom.insert_children_before(root, &children, None));
        for label in [root, explicit] {
            assert_eq!(super::super::find_label_target(&dom, label), Some(first));
        }
        ensure_label_index(&mut dom, first);
        let mut out = vec![];
        labels_for_control(&dom, first, &mut out);
        assert_eq!(out, [root, explicit]);
    }

    #[test]
    fn labels_index_follows_root_versions_without_advancing_them() {
        let mut dom = EcsDom::new();
        let root = element(&mut dom, "div");
        let label = element(&mut dom, "label");
        let input = element(&mut dom, "input");
        let button = element(&mut dom, "button");
        assert!(dom.insert_children_before(root, &[label, input, button], None));
        let _ = dom.set_attribute(label, "for", "a");
        let _ = dom.set_attribute(input, "id", "a");
        let before = dom.inclusive_descendants_version(root);
        BUILDS.set(0);
        ensure_label_index(&mut dom, input);
        ensure_label_index(&mut dom, button);
        assert_eq!(dom.inclusive_descendants_version(root), before);
        let mut out = vec![];
        labels_for_control(&dom, input, &mut out);
        assert_eq!(out, [label]);
        assert_eq!(BUILDS.get(), 1);
        for (node, name, value) in [
            (input, "id", "b"),
            (label, "for", "b"),
            (input, "type", "hidden"),
        ] {
            BUILDS.set(0);
            let old = dom.inclusive_descendants_version(root);
            let _ = dom.set_attribute(node, name, value);
            let new = dom.inclusive_descendants_version(root);
            assert_ne!(old, new);
            out.clear();
            labels_for_control(&dom, input, &mut out);
            assert_eq!(out.len(), usize::from(name == "for"));
            assert_eq!(dom.world().get::<&LabelIndex>(root).unwrap().version, old);
            ensure_label_index(&mut dom, input);
            assert_eq!(dom.world().get::<&LabelIndex>(root).unwrap().version, new);
            ensure_label_index(&mut dom, button);
            // One private rebuild on the stale read and one shared by both getters.
            assert_eq!(BUILDS.get(), 2);
            assert_eq!(dom.inclusive_descendants_version(root), new);
        }
    }

    #[test]
    fn labels_index_dies_with_each_detached_root() {
        let mut dom = EcsDom::new();
        BUILDS.set(0);
        for _ in 0..128 {
            let root = element(&mut dom, "label");
            let input = element(&mut dom, "input");
            assert!(dom.append_child(root, input));
            ensure_label_index(&mut dom, input);
            assert!(dom.world().get::<&LabelIndex>(root).is_ok());
            assert!(dom.despawn_subtree(root));
        }
        assert_eq!(BUILDS.get(), 128);
        assert_eq!(dom.world().query::<&LabelIndex>().iter().count(), 0);
    }
}
