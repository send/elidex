//! Validity of a `StaticRange` (WHATWG DOM §5.5 Interface StaticRange).
//!
//! A `StaticRange` keeps its two boundary points as the tree changes under
//! them, so whether they still describe a range is asked when it is needed.

use elidex_ecs::{EcsDom, Entity};

use super::{compare_points, node_length};

/// DOM §5.5 *valid*, for the boundary points `(node, offset)`: start and end
/// are in the same node tree, each offset is between 0 and its node's length
/// inclusive, and start is before or equal to end.
///
/// An engine-defined addition: a container that was despawned makes the range
/// not valid.
///
/// A detached subtree is a node tree too, so two boundary points inside one can
/// be valid; containers under unrelated roots are not.
#[must_use]
pub fn static_range_is_valid(start: (Entity, usize), end: (Entity, usize), dom: &EcsDom) -> bool {
    dom.contains(start.0)
        && dom.contains(end.0)
        && dom.find_tree_root(start.0) == dom.find_tree_root(end.0)
        && start.1 <= node_length(start.0, dom)
        && end.1 <= node_length(end.0, dom)
        && compare_points(start.0, start.1, end.0, end.1, dom) <= 0
}

#[cfg(test)]
mod tests {
    use elidex_ecs::Attributes;

    use super::*;

    /// A detached `<div>` holding the text nodes "ab" and "cd".
    fn detached() -> (EcsDom, Entity, Entity, Entity) {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        let first = dom.create_text_ownerless_fixture("ab");
        let second = dom.create_text_ownerless_fixture("cd");
        assert!(dom.append_child(parent, first));
        assert!(dom.append_child(parent, second));
        (dom, parent, first, second)
    }

    #[test]
    fn a_detached_live_subtree_can_hold_a_valid_range() {
        let (dom, parent, first, second) = detached();
        assert!(static_range_is_valid((first, 0), (second, 2), &dom));
        assert!(static_range_is_valid((first, 2), (first, 2), &dom));
        assert!(static_range_is_valid((parent, 0), (parent, 2), &dom));
    }

    #[test]
    fn containers_under_unrelated_roots_are_not_valid() {
        let (mut dom, _, first, _) = detached();
        let other = dom.create_text_ownerless_fixture("ef");
        assert!(!static_range_is_valid((first, 0), (other, 0), &dom));
    }

    #[test]
    fn a_start_offset_past_the_length_is_not_valid() {
        let (dom, _, first, second) = detached();
        assert!(!static_range_is_valid((first, 3), (second, 0), &dom));
    }

    #[test]
    fn an_end_offset_past_the_length_is_not_valid() {
        let (dom, _, first, second) = detached();
        assert!(!static_range_is_valid((first, 0), (second, 3), &dom));
    }

    #[test]
    fn a_start_after_the_end_is_not_valid() {
        let (dom, _, first, second) = detached();
        assert!(!static_range_is_valid((first, 2), (first, 1), &dom));
        assert!(!static_range_is_valid((second, 0), (first, 0), &dom));
    }

    #[test]
    fn a_despawned_container_is_not_valid_also_after_its_index_is_reused() {
        let (mut dom, _, first, _) = detached();
        assert!(dom.destroy_entity(first));
        assert!(!static_range_is_valid((first, 0), (first, 0), &dom));
        let reused = dom.create_element_ownerless_fixture("p", Attributes::default());
        assert_eq!(reused.id(), first.id());
        assert!(!static_range_is_valid((first, 0), (first, 0), &dom));
    }
}
