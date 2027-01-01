use super::*;

#[test]
fn connectivity_and_composed_root_cross_a_deep_shadow_tree() {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let host = elem(&mut dom, "div");
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let leaf = elem(&mut dom, "span");
    let mut top = leaf;
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let parent = elem(&mut dom, "div");
        assert!(dom.append_child(parent, top));
        top = parent;
    }
    assert!(dom.append_child(shadow, top));
    assert!(dom.append_child(document, host));
    assert!(dom.is_connected(leaf));
    assert_eq!(dom.find_tree_root(leaf), shadow);
    assert_eq!(dom.find_tree_root_composed(leaf), document);
    assert!(dom.remove_child(document, host));
    assert!(!dom.is_connected(leaf));
    assert_eq!(dom.find_tree_root_composed(leaf), host);
}

#[test]
fn connectivity_and_composed_root_stop_on_a_parent_cycle() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "div");
    assert!(dom.append_child(a, b));
    dom.topology_fixture(|world| {
        world
            .get::<&mut TreeRelation>(a)
            .unwrap()
            .set_fixture_parent(Some(b));
    });
    assert!(!dom.is_connected(b));
    assert!([a, b].contains(&dom.find_tree_root_composed(b)));
}
