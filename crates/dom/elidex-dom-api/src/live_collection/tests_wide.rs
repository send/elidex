//! Direct child collections over a parent wider than `MAX_ANCESTOR_DEPTH` children.

use super::*;

/// `#11-capped-walker-deep-element-processing` (childNodes facet): DOM §4.4
/// `childNodes` getter: a `NodeList` rooted at this matching only children —
/// every child, text included, with no bound on their number.
#[test]
fn child_nodes_reaches_the_last_of_a_wide_mixed_child_list() {
    let wide = elidex_ecs::MAX_ANCESTOR_DEPTH + 2;
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let children: Vec<_> = (0..wide)
        .map(|i| {
            if i % 2 == 0 {
                dom.create_element_ownerless_fixture("span", Attributes::default())
            } else {
                dom.create_text_ownerless_fixture("t")
            }
        })
        .collect();
    assert!(dom.insert_children_before(parent, &children, None));
    // `wide - 1` = MAX_ANCESTOR_DEPTH + 1 is odd, so the last child is a text node.

    let mut coll = LiveCollection::new(
        parent,
        CollectionFilter::ChildNodes,
        CollectionKind::NodeList,
    );
    assert_eq!(coll.length(&dom), wide);
    assert_eq!(coll.item(wide - 2, &dom), Some(children[wide - 2]));
    assert_eq!(coll.item(wide - 1, &dom), Some(children[wide - 1]));
    assert_eq!(coll.item(wide, &dom), None);

    let mut elements = LiveCollection::new(
        parent,
        CollectionFilter::ElementChildren,
        CollectionKind::HtmlCollection,
    );
    assert_eq!(elements.length(&dom), wide / 2);
    assert_eq!(elements.item(wide / 2 - 1, &dom), Some(children[wide - 2]));
    assert!(elements.cached_version.is_none());
}

#[test]
fn child_nodes_reads_both_ends_without_refreshing_a_stale_snapshot() {
    let mut dom = EcsDom::new();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    let a = dom.create_text_ownerless_fixture("a");
    let b = dom.create_comment_ownerless_fixture("b");
    let c = dom.create_text_ownerless_fixture("c");
    assert!(dom.insert_children_before(host, &[a, b, c], None));
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let mut list =
        LiveCollection::new(host, CollectionFilter::ChildNodes, CollectionKind::NodeList);
    assert_eq!(list.length(&dom), 3);
    assert_eq!(list.item(0, &dom), Some(a));
    assert_eq!(list.item(2, &dom), Some(c));
    assert_eq!(list.item(usize::MAX, &dom), None);
    assert!(list.cached_version.is_none());
    assert_eq!(list.snapshot(&dom), &[a, b, c]);
    let old = list.cached_version;
    assert!(dom.append_child(host, a));
    assert_eq!(list.item(0, &dom), Some(b));
    assert_eq!(list.item(2, &dom), Some(a));
    assert_eq!(list.cached_version, old);
    assert_eq!(list.item(1, &dom), Some(c));
    assert_eq!(list.snapshot(&dom), &[b, c, a]);
    assert!(dom.append_child(root, b));
    assert!(dom.remove_child(host, c));
    assert_eq!(list.length(&dom), 1);
    assert_eq!(list.item(0, &dom), Some(a));
    assert!(dom.remove_child(host, a));
    assert_eq!(list.length(&dom), 0);
    assert_eq!(list.item(0, &dom), None);
    assert!(list.snapshot(&dom).is_empty());
}

#[test]
fn child_nodes_drains_a_wide_list_without_materializing_it() {
    let mut dom = EcsDom::new();
    let parent = dom.create_document_fragment_ownerless_fixture();
    let children: Vec<_> = (0..=elidex_ecs::MAX_ANCESTOR_DEPTH)
        .map(|_| dom.create_text_ownerless_fixture("x"))
        .collect();
    assert!(dom.insert_children_before(parent, &children, None));
    let mut list = LiveCollection::new(
        parent,
        CollectionFilter::ChildNodes,
        CollectionKind::NodeList,
    );
    for (i, &child) in children.iter().enumerate() {
        let len = list.length(&dom);
        assert_eq!(len, children.len() - i);
        assert_eq!(list.item(0, &dom), Some(child));
        assert_eq!(list.item(len - 1, &dom), children.last().copied());
        assert!(dom.remove_child(parent, child));
    }
    assert_eq!(list.length(&dom), 0);
    assert!(list.cached_version.is_none());
    assert_eq!(list.cached_snapshot.capacity(), 0);
}

#[test]
fn child_nodes_are_empty_in_despawn_capture() {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let a = dom.create_text_ownerless_fixture("a");
    let b = dom.create_element_ownerless_fixture("b", Attributes::default());
    assert!(dom.insert_children_before(parent, &[a, b], None));
    dom.set_before_despawn(|dom, p| {
        assert_eq!(dom.exposed_child_count(p), 2);
        assert_eq!(dom.child_element_count(p), 1);
        let mut saved =
            LiveCollection::new(p, CollectionFilter::ChildNodes, CollectionKind::NodeList);
        assert_eq!(saved.snapshot(dom).len(), 2);
        Some(Box::new(move |dom| {
            assert!(saved.snapshot(dom).is_empty());
            assert_eq!(dom.child_element_count(p), 0);
            let mut list =
                LiveCollection::new(p, CollectionFilter::ChildNodes, CollectionKind::NodeList);
            assert_eq!(list.length(dom), 0);
            assert_eq!(list.item(0, dom), None);
            assert_eq!(list.item(1, dom), None);
            assert!(list.snapshot(dom).is_empty());
            assert_eq!(dom.get_first_child(p), None);
            assert_eq!(dom.get_last_child(p), None);
        }))
    });
    assert!(dom.destroy_entity(parent));
}

#[test]
fn element_children_reads_live_ends_but_refreshes_only_for_the_middle() {
    let mut dom = EcsDom::new();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    let text = dom.create_text_ownerless_fixture("t");
    let comment = dom.create_comment_ownerless_fixture("c");
    let [a, b, c] =
        ["a", "b", "i"].map(|tag| dom.create_element_ownerless_fixture(tag, Attributes::default()));
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    assert!(dom.insert_children_before(host, &[text, a, b, c, comment], None));
    let mut list = LiveCollection::new(
        host,
        CollectionFilter::ElementChildren,
        CollectionKind::HtmlCollection,
    );
    assert_eq!(list.length(&dom), 3);
    assert_eq!(list.item(0, &dom), Some(a));
    assert_eq!(list.item(2, &dom), Some(c));
    assert_eq!(list.item(usize::MAX, &dom), None);
    assert!(list.cached_version.is_none());
    assert_eq!(list.snapshot(&dom), &[a, b, c]);
    let old = list.cached_version;
    assert!(dom.insert_before(host, a, comment));
    assert_eq!(list.item(0, &dom), Some(b));
    assert_eq!(list.item(2, &dom), Some(a));
    assert_eq!(list.cached_version, old);
    assert_eq!(list.item(1, &dom), Some(c));
    assert_eq!(list.snapshot(&dom), &[b, c, a]);
    for child in [b, c, a] {
        assert!(dom.append_child(root, child));
    }
    assert_eq!(list.length(&dom), 0);
    assert_eq!(list.item(0, &dom), None);
    assert!(dom.append_child(host, c));
    assert_eq!(list.length(&dom), 1);
    assert_eq!(list.item(0, &dom), Some(c));
    assert_eq!(list.snapshot(&dom), &[c]);
}

#[test]
fn element_children_drain_without_materializing_a_snapshot() {
    let mut dom = EcsDom::new();
    let parent = dom.create_document_fragment_ownerless_fixture();
    let children: Vec<_> = (0..128)
        .map(|_| dom.create_element_ownerless_fixture("b", Attributes::default()))
        .collect();
    assert!(dom.insert_children_before(parent, &children, None));
    let mut list = LiveCollection::new(
        parent,
        CollectionFilter::ElementChildren,
        CollectionKind::HtmlCollection,
    );
    for (i, &child) in children.iter().enumerate() {
        let len = list.length(&dom);
        assert_eq!(len, children.len() - i);
        assert_eq!(list.item(0, &dom), Some(child));
        assert_eq!(list.item(len - 1, &dom), children.last().copied());
        assert!(dom.remove_child(parent, child));
    }
    assert_eq!(list.length(&dom), 0);
    assert_eq!(list.cached_snapshot.capacity(), 0);
}
