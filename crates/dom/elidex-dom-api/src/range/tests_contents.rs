//! DOM §5.6 Range contents.
use super::Range;
use elidex_ecs::{Attributes, EcsDom, Entity, NodeKind, ShadowRootMode};

fn span(start: Entity, from: usize, end: Entity, to: usize) -> Range {
    let mut r = Range::new(start);
    r.set_start(start, from);
    r.set_end(end, to);
    r
}
fn element(dom: &mut EcsDom, parent: Entity, name: &str) -> Entity {
    let node = dom.create_element_ownerless_fixture(name, Attributes::default());
    assert!(dom.append_child(parent, node));
    node
}
fn text(dom: &mut EcsDom, parent: Entity, data: &str) -> Entity {
    let node = dom.create_text_ownerless_fixture(data);
    assert!(dom.append_child(parent, node));
    node
}

#[test]
fn a1_start_suffix() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let b = element(&mut dom, div, "b");
    text(&mut dom, b, "x");
    let i = element(&mut dom, div, "i");
    text(&mut dom, i, "y");
    let tail = text(&mut dom, div, "tail");
    assert_eq!(span(div, 1, tail, 2).to_string(&dom), "yta");
}

#[test]
fn a2_end_prefix() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("body", Attributes::default());
    let div = element(&mut dom, root, "div");
    let a = text(&mut dom, div, "a");
    let section = element(&mut dom, root, "section");
    for s in ["X", "Y"] {
        let p = element(&mut dom, section, "p");
        text(&mut dom, p, s);
    }
    assert_eq!(span(a, 0, section, 1).to_string(&dom), "aX");
}

#[test]
fn a2_end_ancestor() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("body", Attributes::default());
    let div = element(&mut dom, root, "div");
    let head = text(&mut dom, div, "head");
    for (name, data) in [("p", "ab"), ("span", "X"), ("u", "Z")] {
        let child = element(&mut dom, div, name);
        text(&mut dom, child, data);
    }
    text(&mut dom, root, "after");
    assert_eq!(span(head, 1, div, 3).to_string(&dom), "eadabX");
}

#[test]
fn a3_cdata() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let a = text(&mut dom, div, "a");
    let c = text(&mut dom, div, "c");
    dom.world_mut()
        .insert_one(c, NodeKind::CdataSection)
        .unwrap();
    let b = text(&mut dom, div, "b");
    assert_eq!(span(a, 0, b, 1).to_string(&dom), "acb");
}

#[test]
fn a8_setter_collapses_before_first_light_child() {
    let mut dom = EcsDom::new();
    let h = dom.create_element_ownerless_fixture("div", Attributes::default());
    let sr = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    let a = element(&mut dom, h, "a");
    let b = element(&mut dom, h, "b");
    let mut r = Range::new(h);
    r.set_start_to_boundary(h, 1, &dom);
    r.collapse(true);
    r.set_end_to_boundary(a, 0, &dom);
    assert!(r.collapsed());
    assert_eq!((r.start_container, r.start_offset), (a, 0));
    assert_eq!(r.to_string(&dom), "");
    assert!(r.delete_contents(&mut dom).is_empty());
    assert_eq!(dom.child_list_uncapped(h), [a, b]);
    assert_eq!(dom.get_parent(sr), Some(h));
}

#[test]
fn a9_stay_inside_shadow_tree() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("body", Attributes::default());
    let h = element(&mut dom, root, "div");
    let sr = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    let p = element(&mut dom, sr, "p");
    let inside = text(&mut dom, p, "in");
    text(&mut dom, root, "post");
    assert_eq!(span(inside, 0, sr, 1).to_string(&dom), "in");
}

#[test]
fn a17_wide_start_path() {
    let mut dom = EcsDom::new();
    let g = dom.create_element_ownerless_fixture("div", Attributes::default());
    let p = element(&mut dom, g, "p");
    let prefix: Vec<_> = (0..10_001)
        .map(|_| dom.create_text_ownerless_fixture("x"))
        .collect();
    assert!(dom.insert_children_before(p, &prefix, None));
    let c = text(&mut dom, p, "c");
    let z = text(&mut dom, p, "z");
    let range = span(c, 0, g, 1);
    let resolved = super::containment::resolve((&range).into(), &dom).unwrap();
    assert_eq!(super::containment::contained_roots(&resolved), [z]);
    assert_eq!(span(c, 0, g, 1).to_string(&dom), "cz");
}

#[test]
fn a18_clamp_end() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    for s in ["a", "b", "c"] {
        text(&mut dom, div, s);
    }
    assert_eq!(span(div, 1, div, 99).to_string(&dom), "bc");
}
