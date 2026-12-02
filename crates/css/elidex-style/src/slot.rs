//! Direct slot assignment through DOM mutation entry points.
mod tests {
    use elidex_ecs::Entity;
    use elidex_ecs::{Attributes, EcsDom, ShadowRootMode};

    fn elem(dom: &mut EcsDom, tag: &str) -> Entity {
        elem_with_attrs(dom, tag, &[])
    }

    fn elem_with_attrs(dom: &mut EcsDom, tag: &str, attrs: &[(&str, &str)]) -> Entity {
        let mut a = Attributes::default();
        for (k, v) in attrs {
            a.set(*k, *v);
        }
        dom.create_element_ownerless_fixture(tag, a)
    }

    #[test]
    fn named_slot_distribution() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let light1 = elem_with_attrs(&mut dom, "span", &[("slot", "header")]);
        let light2 = elem(&mut dom, "p");
        let _ = dom.append_child(host, light1);
        let _ = dom.append_child(host, light2);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let named_slot = elem_with_attrs(&mut dom, "slot", &[("name", "header")]);
        let default_slot = elem(&mut dom, "slot");
        let _ = dom.append_child(sr, named_slot);
        let _ = dom.append_child(sr, default_slot);

        let named_assign = dom.assigned_nodes(named_slot, false);
        assert_eq!(named_assign, vec![light1]);

        let default_assign = dom.assigned_nodes(default_slot, false);
        assert_eq!(default_assign, vec![light2]);
    }

    #[test]
    fn default_slot_collects_unslotted() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let c1 = elem(&mut dom, "span");
        let c2 = elem(&mut dom, "p");
        let _ = dom.append_child(host, c1);
        let _ = dom.append_child(host, c2);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let _ = dom.append_child(sr, slot);

        let assign = dom.assigned_nodes(slot, false);
        assert_eq!(assign, vec![c1, c2]);
    }

    #[test]
    fn fallback_content_when_no_assigned_nodes() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        // No light DOM children.

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let fallback = dom.create_text_ownerless_fixture("fallback");
        let _ = dom.append_child(sr, slot);
        let _ = dom.append_child(slot, fallback);

        let assign = dom.assigned_nodes(slot, false);
        assert!(assign.is_empty());

        // composed_children should return fallback.
        let composed = dom.composed_children(slot);
        assert_eq!(composed, vec![fallback]);
    }

    #[test]
    fn shadow_root_entity_not_distributed() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let light = elem(&mut dom, "span");
        let _ = dom.append_child(host, light);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let _ = dom.append_child(sr, slot);

        // Shadow root entity should not appear in any slot.
        let assign = dom.assigned_nodes(slot, false);
        assert_eq!(assign, vec![light]);
        assert!(!assign.contains(&sr));
    }

    #[test]
    fn multiple_nodes_same_named_slot() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let c1 = elem_with_attrs(&mut dom, "span", &[("slot", "items")]);
        let c2 = elem_with_attrs(&mut dom, "p", &[("slot", "items")]);
        let _ = dom.append_child(host, c1);
        let _ = dom.append_child(host, c2);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem_with_attrs(&mut dom, "slot", &[("name", "items")]);
        let _ = dom.append_child(sr, slot);

        let assign = dom.assigned_nodes(slot, false);
        assert_eq!(assign, vec![c1, c2]);
    }

    #[test]
    fn no_matching_slot_means_not_distributed() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let c1 = elem_with_attrs(&mut dom, "span", &[("slot", "missing")]);
        let _ = dom.append_child(host, c1);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem_with_attrs(&mut dom, "slot", &[("name", "other")]);
        let _ = dom.append_child(sr, slot);

        let assign = dom.assigned_nodes(slot, false);
        assert!(assign.is_empty());
    }

    #[test]
    fn removal_clears_direct_membership() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let c1 = elem(&mut dom, "span");
        let c2 = elem(&mut dom, "p");
        let _ = dom.append_child(host, c1);
        let _ = dom.append_child(host, c2);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let _ = dom.append_child(sr, slot);

        assert!(dom.current_assigned_slot(c1, false).is_some());
        assert!(dom.current_assigned_slot(c2, false).is_some());

        // Remove c2 from light DOM so it should no longer be slotted.
        let _ = dom.remove_child(host, c2);

        assert!(dom.current_assigned_slot(c1, false).is_some());
        assert_eq!(dom.current_assigned_slot(c2, false), None);
        let assign = dom.assigned_nodes(slot, false);
        assert_eq!(assign, vec![c1]);
    }

    #[test]
    fn removed_slot_no_longer_assigns_members() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let c1 = elem(&mut dom, "span");
        let _ = dom.append_child(host, c1);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let _ = dom.append_child(sr, slot);

        assert!(dom.current_assigned_slot(c1, false).is_some());

        // Remove the slot element from shadow tree.
        let _ = dom.remove_child(sr, slot);

        assert!(
            dom.current_assigned_slot(c1, false).is_none(),
            "removed slot still assigns its old member"
        );
    }

    #[test]
    fn nested_slot_in_shadow_tree() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let light = elem(&mut dom, "span");
        let _ = dom.append_child(host, light);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let wrapper = elem(&mut dom, "div");
        let slot = elem(&mut dom, "slot");
        let _ = dom.append_child(sr, wrapper);
        let _ = dom.append_child(wrapper, slot);

        let assign = dom.assigned_nodes(slot, false);
        assert_eq!(assign, vec![light]);
    }

    #[test]
    fn text_nodes_distributed_to_slot() {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let text1 = dom.create_text_ownerless_fixture("hello");
        let child = elem(&mut dom, "span");
        let text2 = dom.create_text_ownerless_fixture("world");
        let _ = dom.append_child(host, text1);
        let _ = dom.append_child(host, child);
        let _ = dom.append_child(host, text2);

        let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let _ = dom.append_child(sr, slot);

        let assign = dom.assigned_nodes(slot, false);
        // Text nodes should be distributed alongside elements (order preserved).
        assert_eq!(assign, vec![text1, child, text2]);
    }
}
