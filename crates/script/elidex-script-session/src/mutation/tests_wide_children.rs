use super::{apply_set_inner_html, SetInnerHtmlOptions};
use elidex_ecs::{Attributes, EcsDom};

#[test]
fn h1_inner_html_replaces_every_child() {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let old: Vec<_> = (0..10_002)
        .map(|_| dom.create_text_ownerless_fixture("x"))
        .collect();
    assert!(dom.insert_children_before(p, &old, None));
    let record = apply_set_inner_html(
        &mut dom,
        p,
        "<b></b>",
        SetInnerHtmlOptions::new(crate::ScriptingContext::Inert),
    )
    .unwrap();
    assert_eq!(record.removed_nodes.len(), old.len());
    assert_eq!(record.removed_nodes, old);
    assert_eq!(record.added_nodes.len(), 1);
    assert_eq!(dom.children(p), record.added_nodes);
}
