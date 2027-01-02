//! HTML §4.10.4 reverse association, shared by controls in one tree.

use std::collections::HashMap;

use elidex_ecs::LightTreeStep;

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
        for step in dom.light_tree_steps(root) {
            let node = match step {
                LightTreeStep::Enter(node) => node,
                LightTreeStep::Leave(node) => {
                    if pending.last().is_some_and(|&i| labels[i].0 == node) {
                        pending.pop();
                    }
                    continue;
                }
            };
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

    fn check_associations(
        dom: &mut EcsDom,
        labels: &[(Entity, Option<Entity>)],
        controls: &[Entity],
    ) {
        for prepare in [false, true] {
            if prepare {
                for &control in controls {
                    ensure_label_index(dom, control);
                }
            }
            for &(label, expected) in labels {
                assert_eq!(super::super::find_label_target(dom, label), expected);
                let explicit = dom
                    .has_attribute(label, "for")
                    .then_some(expected)
                    .flatten();
                assert_eq!(super::super::resolve_label_for(dom, label), explicit);
            }
            for &control in controls {
                let mut actual = Vec::new();
                labels_for_control(dom, control, &mut actual);
                let expected: Vec<_> = labels
                    .iter()
                    .filter_map(|&(label, target)| (target == Some(control)).then_some(label))
                    .collect();
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn explicit_labels_consider_the_detached_root_before_its_descendants() {
        for tag in ["div", "button"] {
            let mut dom = EcsDom::new();
            let root = element(&mut dom, tag);
            let label = element(&mut dom, "label");
            let other = element(&mut dom, "label");
            let first = element(&mut dom, "input");
            let last = element(&mut dom, "input");
            assert!(dom.insert_children_before(root, &[label, first, last, other], None));
            for node in [root, first, last] {
                let _ = dom.set_attribute(node, "id", "x");
            }
            for node in [label, other] {
                let _ = dom.set_attribute(node, "for", "x");
            }
            let check = |dom: &mut EcsDom, target| {
                check_associations(
                    dom,
                    &[(label, target), (other, target)],
                    &[root, first, last],
                );
            };
            check(&mut dom, (tag == "button").then_some(root));
            let _ = dom.remove_attribute(root, "id");
            check(&mut dom, Some(first));
            assert!(dom.insert_before(root, last, first));
            check(&mut dom, Some(last));
            let _ = dom.set_attribute(last, "id", "X");
            check(&mut dom, Some(first));
            let _ = dom.set_attribute(first, "type", "hidden");
            check(&mut dom, None);
        }
    }

    #[test]
    fn labels_keep_code_units_and_stay_in_their_tree() {
        use elidex_ecs::ShadowRootMode;
        use elidex_plugin::DomString;
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let host = element(&mut dom, "div");
        assert!(dom.append_child(doc, host));
        let shadow = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
        let fragment = dom.create_document_fragment_ownerless_fixture();
        let id = DomString::from_units(vec![0xd800]);
        let mut labels = Vec::new();
        let mut controls = Vec::new();
        for parent in [shadow, fragment, host] {
            let label = element(&mut dom, "label");
            let replacement = element(&mut dom, "input");
            let exact = element(&mut dom, "button");
            let _ = dom.set_attribute(label, "for", id.clone());
            let _ = dom.set_attribute(replacement, "id", "\u{fffd}");
            let _ = dom.set_attribute(exact, "id", id.clone());
            assert!(dom.insert_children_before(parent, &[label, replacement, exact], None));
            labels.push((label, Some(exact)));
            controls.extend([replacement, exact]);
        }
        check_associations(&mut dom, &labels, &controls);
        let _ = dom.remove_attribute(controls[5], "id");
        labels[2].1 = None;
        check_associations(&mut dom, &labels, &controls);
        let _ = dom.set_attribute(labels[2].0, "for", "\u{fffd}");
        labels[2].1 = Some(controls[4]);
        check_associations(&mut dom, &labels, &controls);
    }

    #[test]
    fn implicit_labels_stop_at_their_own_exit_and_require_absent_for() {
        let mut dom = EcsDom::new();
        let outer = element(&mut dom, "label");
        let inner = element(&mut dom, "label");
        let hidden = element(&mut dom, "input");
        let input = element(&mut dom, "input");
        let _ = dom.set_attribute(hidden, "type", "hidden");
        assert!(dom.append_child(inner, hidden));
        assert!(dom.insert_children_before(outer, &[inner, input], None));
        let check = |dom: &mut EcsDom, target| {
            check_associations(
                dom,
                &[(outer, Some(input)), (inner, target)],
                &[hidden, input],
            );
        };
        check(&mut dom, None);
        assert!(dom.append_child(inner, input));
        check(&mut dom, Some(input));
        let _ = dom.set_attribute(inner, "for", "");
        check(&mut dom, None);
        let _ = dom.remove_attribute(inner, "for");
        check(&mut dom, Some(input));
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
    fn explicit_labels_find_an_early_match_in_wide_detached_trees() {
        for width in [1000, 2000, 10_002] {
            for wrapped in [false, true] {
                let mut dom = EcsDom::new();
                let root = element(&mut dom, "div");
                let parent = if wrapped {
                    let wrapper = element(&mut dom, "div");
                    assert!(dom.append_child(root, wrapper));
                    wrapper
                } else {
                    root
                };
                let first = element(&mut dom, "input");
                let last = element(&mut dom, "input");
                let label = element(&mut dom, "label");
                let _ = dom.set_attribute(first, "id", "x");
                let _ = dom.set_attribute(label, "for", "x");
                let mut children = vec![first];
                children.extend((0..width).map(|_| element(&mut dom, "span")));
                children.extend([last, label]);
                assert!(dom.insert_children_before(parent, &children, None));
                for duplicate in [false, true] {
                    if duplicate {
                        let _ = dom.set_attribute(last, "id", "x");
                    }
                    for _ in 0..width {
                        assert_eq!(super::super::find_label_target(&dom, label), Some(first));
                    }
                    check_associations(&mut dom, &[(label, Some(first))], &[first, last]);
                }
            }
        }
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
