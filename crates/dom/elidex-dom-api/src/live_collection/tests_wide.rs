//! `ChildNodes` over a parent wider than `MAX_ANCESTOR_DEPTH` children.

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
}
