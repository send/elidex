//! DOM §5.6 Range extraction and cloning.
use super::{registered, LiveRangeRegistry, Range};
use elidex_ecs::{Attributes, EcsDom, Entity, NewNodeOwner, NodeKind};
use elidex_script_session::DomApiErrorKind;

fn span(a: Entity, from: usize, b: Entity, to: usize) -> Range {
    let mut r = Range::new(a);
    r.set_start(a, from);
    r.set_end(b, to);
    r
}

fn el(dom: &mut EcsDom, p: Entity, name: &str) -> Entity {
    let child = dom.create_element_ownerless_fixture(name, Attributes::default());
    assert!(dom.append_child(p, child));
    child
}

#[test]
fn nested_partial_ancestors() {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let a = el(&mut dom, p, "b");
    let b = el(&mut dom, a, "i");
    let left = dom.create_text_ownerless_fixture("ab");
    assert!(dom.append_child(b, left));
    let middle = el(&mut dom, p, "u");
    let c = el(&mut dom, p, "em");
    let right = dom.create_text_ownerless_fixture("cd");
    assert!(dom.append_child(c, right));
    let live = registered(&mut dom, span(left, 1, right, 1));
    let (f, _) = live.extract_contents(&mut dom).unwrap();
    let nodes = dom.children(f);
    assert_eq!(nodes.len(), 3);
    assert!(dom.has_tag(nodes[0], "b"));
    let inner = dom.get_first_child(nodes[0]).unwrap();
    assert!(dom.has_tag(inner, "i"));
    assert_eq!(dom.child_text_content(inner), "b");
    assert_eq!(nodes[1], middle);
    assert!(dom.has_tag(nodes[2], "em"));
    assert_eq!(dom.child_text_content(nodes[2]), "c");
    assert_eq!(dom.children(p), [a, c]);
    assert_eq!(dom.child_text_content(b), "a");
    assert_eq!(dom.child_text_content(c), "d");
}

#[test]
fn comment_slice_keeps_kind() {
    for cross in [false, true] {
        let mut dom = EcsDom::new();
        let p = dom.create_element_ownerless_fixture("p", Attributes::default());
        let comment = dom.create_comment_ownerless_fixture("ab");
        assert!(dom.append_child(p, comment));
        let live = registered(
            &mut dom,
            if cross {
                span(comment, 1, p, 1)
            } else {
                span(comment, 1, comment, 2)
            },
        );
        let (f, _) = live.extract_contents(&mut dom).unwrap();
        let copy = dom.get_first_child(f).unwrap();
        assert_eq!(dom.node_kind(copy), Some(NodeKind::Comment));
        assert_eq!(crate::char_data::get_char_data(copy, &dom).unwrap(), "b");
        assert_eq!(crate::char_data::get_char_data(comment, &dom).unwrap(), "a");
    }
}

#[test]
fn doctype_precedes_mutation() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let dt = dom.create_document_type("html", "", "", NewNodeOwner::ownerless_fixture());
    assert!(dom.append_child(doc, dt));
    let (mut registry, bridge) = LiveRangeRegistry::new_pair();
    dom.set_mutation_dispatcher(super::make_range_only_test_dispatcher(bridge));
    let id = registry.register(span(doc, 0, doc, 1));
    let live = registry.range_ref(id).unwrap();
    let count = dom.world().len();
    assert_eq!(
        live.extract_contents(&mut dom).unwrap_err().kind,
        DomApiErrorKind::HierarchyRequestError
    );
    assert_eq!(dom.world().len(), count);
    assert_eq!(dom.children(doc), [dt]);
    assert_eq!(registry.boundary_version(id), Some(0));
}
