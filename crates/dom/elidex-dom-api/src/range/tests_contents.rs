//! DOM §5.6 Range contents.
use super::{LiveRangeBridge, LiveRangeRef, LiveRangeRegistry, Range};
use elidex_ecs::{Attributes, EcsDom, Entity, NodeKind, ShadowRootMode};
use elidex_ecs::{MutationDispatcher, MutationEvent};
use elidex_plugin::DomString;
use std::sync::{Arc, Mutex};

fn stringify(dom: &mut EcsDom, r: Range) -> DomString {
    super::registered(dom, r).read(dom).unwrap().to_string(dom)
}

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
    assert_eq!(stringify(&mut dom, span(div, 1, tail, 2)), "yta");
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
    assert_eq!(stringify(&mut dom, span(a, 0, section, 1)), "aX");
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
    assert_eq!(stringify(&mut dom, span(head, 1, div, 3)), "eadabX");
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
    assert_eq!(stringify(&mut dom, span(a, 0, b, 1)), "acb");
}

#[test]
fn a8_setter_collapses_before_first_light_child() {
    let mut dom = EcsDom::new();
    let h = dom.create_element_ownerless_fixture("div", Attributes::default());
    let sr = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    let a = element(&mut dom, h, "a");
    let b = element(&mut dom, h, "b");
    let mut r = Range::new(h);
    r.assign_start(h, 1, &dom);
    r.collapse(true);
    r.assign_end(a, 0, &dom);
    assert!(r.collapsed());
    assert_eq!((r.start_container, r.start_offset), (a, 0));
    let live = super::registered(&mut dom, r);
    assert_eq!(live.read(&dom).unwrap().to_string(&dom), "");
    assert!(live.delete_contents(&mut dom).is_empty());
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
    assert_eq!(stringify(&mut dom, span(inside, 0, sr, 1)), "in");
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
    assert_eq!(stringify(&mut dom, span(c, 0, g, 1)), "cz");
}

#[test]
fn a18_clamp_end() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    for s in ["a", "b", "c"] {
        text(&mut dom, div, s);
    }
    assert_eq!(stringify(&mut dom, span(div, 1, div, 99)), "bc");
}

fn pair() -> (EcsDom, Entity, Entity, Entity) {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let p = element(&mut dom, div, "p");
    let ab = text(&mut dom, p, "ab");
    let q = element(&mut dom, div, "q");
    let cd = text(&mut dom, q, "cd");
    (dom, div, ab, cd)
}
fn check_partial(extract: bool, mirror: bool) {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let first = element(&mut dom, div, "p");
    let second = element(&mut dom, div, "span");
    let (p, s) = if mirror {
        (second, first)
    } else {
        (first, second)
    };
    let ab = text(&mut dom, p, "ab");
    let b = element(&mut dom, s, "b");
    text(&mut dom, b, "X");
    let i = element(&mut dom, s, "i");
    text(&mut dom, i, "Y");
    let (range, removed, kept, expected) = if mirror {
        (span(s, 1, ab, 1), i, b, "Ya")
    } else {
        (span(ab, 1, s, 1), b, i, "bX")
    };
    let range = super::registered(&mut dom, range);
    let original = range.read(&dom).unwrap().to_string(&dom);
    if extract {
        let frag = range.extract_contents(&mut dom, &mut Vec::new()).unwrap();
        let children = dom.child_list_uncapped(frag);
        assert_eq!(children.len(), 2);
        assert!(dom.has_tag(children[0], "p"));
        assert!(dom.has_tag(children[1], "span"));
        assert_ne!(children[0], first);
        assert_ne!(children[1], second);
        assert_eq!(dom.children(children[usize::from(!mirror)]), [removed]);
        let copy = dom.get_first_child(children[usize::from(mirror)]).unwrap();
        assert_eq!(
            crate::char_data::get_char_data(ab, &dom).unwrap(),
            if mirror { "b" } else { "a" }
        );
        assert_eq!(
            crate::char_data::get_char_data(copy, &dom).unwrap(),
            if mirror { "a" } else { "b" }
        );
    } else {
        let records = range.delete_contents(&mut dom);
        assert_eq!(records.len(), 2);
        assert_eq!(records[usize::from(!mirror)].removed_nodes, [removed]);
        assert_eq!(records[usize::from(mirror)].target, ab);
    }
    assert_eq!(dom.child_list_uncapped(s), [kept]);
    assert_eq!(original, expected);
}
#[test]
fn a4_delete() {
    check_partial(false, false);
}
#[test]
fn a4_extract() {
    check_partial(true, false);
}
#[test]
fn a4_delete_mirror() {
    check_partial(false, true);
}
#[test]
fn a4_extract_mirror() {
    check_partial(true, true);
}
fn check_collapse(extract: bool) {
    let (mut dom, div, ab, cd) = pair();
    let (r, events) = observe(&mut dom, span(ab, 1, cd, 1), ab);
    if extract {
        r.extract_contents(&mut dom, &mut Vec::new()).unwrap();
    } else {
        r.delete_contents(&mut dom);
    }
    let r = r.read(&dom).unwrap();
    assert_eq!(events.lock().unwrap()[0].0, (div, 1, div, 1));
    assert!(r.collapsed());
    assert_eq!((r.start_container, r.start_offset), (div, 1));
}
#[test]
fn a5_delete() {
    check_collapse(false);
}
#[test]
fn a5_extract() {
    check_collapse(true);
}

#[test]
fn a8_cross_host() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("body", Attributes::default());
    let pre = text(&mut dom, root, "pre");
    let h = element(&mut dom, root, "div");
    let sr = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    let _a = text(&mut dom, h, "a");
    let b = text(&mut dom, h, "b");
    let r = span(pre, 1, h, 1);
    let r = super::registered(&mut dom, r);
    let original = r.read(&dom).unwrap().to_string(&dom);
    let _ = r.delete_contents(&mut dom);
    assert_eq!(dom.child_list_uncapped(h), [b]);
    assert_eq!(dom.get_parent(sr), Some(h));
    assert_eq!(original, "rea");
}
fn points(r: &Range) -> (Entity, usize, Entity, usize) {
    (
        r.start_container,
        r.start_offset,
        r.end_container,
        r.end_offset,
    )
}
fn refused(mut dom: EcsDom, r: Range) {
    let before = points(&r);
    let count = dom.world().len();
    let source = r.start_container;
    let (live, events) = observe(&mut dom, r, source);
    assert_eq!(live.read(&dom).unwrap().to_string(&dom), "");
    assert!(live.delete_contents(&mut dom).is_empty());
    assert_eq!(points(&live.read(&dom).unwrap()), before);
    assert_eq!(
        live.extract_contents(&mut dom, &mut Vec::new())
            .unwrap_err()
            .kind,
        elidex_script_session::DomApiErrorKind::InvalidStateError
    );
    assert_eq!(points(&live.read(&dom).unwrap()), before);
    assert_eq!(dom.world().len(), count);
    assert!(events.lock().unwrap().is_empty());
}
#[test]
fn a14_element() {
    let (dom, d, _, _) = pair();
    refused(dom, span(d, 2, d, 1));
}
#[test]
fn a14_host() {
    let mut dom = EcsDom::new();
    let h = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    let a = element(&mut dom, h, "a");
    element(&mut dom, h, "b");
    refused(dom, span(h, 1, a, 0));
}
#[test]
fn a14_cross() {
    let (dom, _, ab, cd) = pair();
    refused(dom, span(cd, 1, ab, 1));
}
#[test]
fn a14_text() {
    let (dom, _, ab, _) = pair();
    refused(dom, span(ab, 2, ab, 1));
}
#[test]
fn a15_shadow() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("body", Attributes::default());
    let h = element(&mut dom, root, "div");
    let sr = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    let p = element(&mut dom, sr, "p");
    let inside = text(&mut dom, p, "in");
    let post = text(&mut dom, root, "post");
    refused(dom, span(inside, 0, post, 1));
}
#[test]
fn a16_detached() {
    let (mut dom, d, _, cd) = pair();
    let doc = dom.create_document_root();
    assert!(dom.append_child(doc, d));
    let t = dom.create_text_ownerless_fixture("out");
    let range = span(t, 1, cd, 1);
    assert_eq!(
        super::containment::common_ancestor(&(&range).into(), &dom),
        None
    );
    refused(dom, range);
}
fn bad_insert(case: u8) {
    let (mut dom, d, ab, _) = pair();
    let doc = dom.create_document_root();
    assert!(dom.append_child(doc, d));
    let comment = dom.create_comment_ownerless_fixture("x");
    let doctype = dom.create_document_type(
        "html",
        "",
        "",
        elidex_ecs::NewNodeOwner::ownerless_fixture(),
    );
    let t = dom.create_text_ownerless_fixture("x");
    let el = dom.create_element_ownerless_fixture("span", Attributes::default());
    let (start, offset, node) = match case {
        0 => (comment, 0, el),
        1 => (d, 0, doctype),
        2 => (doc, 0, t),
        3 => (ab, 1, doctype),
        _ => (ab, 1, ab),
    };
    let r = span(start, offset, start, offset);
    let count = dom.world().len();
    let before = points(&r);
    let (live, events) = observe(&mut dom, r, ab);
    let parent = dom.get_parent(ab).unwrap();
    let children = dom.child_list_uncapped(parent);
    assert_eq!(
        live.insert_node(&mut dom, node).unwrap_err().kind,
        elidex_script_session::DomApiErrorKind::HierarchyRequestError
    );
    assert_eq!(dom.child_list_uncapped(parent), children);
    assert_eq!(points(&live.read(&dom).unwrap()), before);
    assert!(events.lock().unwrap().is_empty());
    assert_eq!(dom.world().len(), count);
}
#[test]
fn a10_comment() {
    bad_insert(0);
}
#[test]
fn a11_element() {
    bad_insert(1);
}
#[test]
fn a11_document() {
    bad_insert(2);
}
#[test]
fn a11_split() {
    bad_insert(3);
}
#[test]
fn self_insert() {
    bad_insert(4);
}
#[test]
fn a12_move() {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("div", Attributes::default());
    let a = text(&mut dom, p, "a");
    let x = text(&mut dom, p, "x");
    let b = text(&mut dom, p, "b");
    let mut live = super::registered(&mut dom, Range::new(p));
    live.select_node(x, &dom).unwrap();
    let records = live.insert_node(&mut dom, x).unwrap();
    assert_eq!(points(&live.read(&dom).unwrap()), (p, 1, p, 2));
    assert_eq!(dom.child_list_uncapped(p), [a, x, b]);
    assert_eq!(records.len(), 2);
    for record in &records {
        assert_eq!(record.target, p);
        assert_eq!(record.previous_sibling, Some(a));
        assert_eq!(record.next_sibling, Some(b));
    }
    assert_eq!(records[0].removed_nodes, [x]);
    assert_eq!(records[1].added_nodes, [x]);
}
#[test]
fn a13_cdata() {
    let (mut dom, _, ab, _) = pair();
    let p = dom.get_parent(ab).unwrap();
    dom.world_mut()
        .insert_one(ab, NodeKind::CdataSection)
        .unwrap();
    let el = dom.create_element_ownerless_fixture("span", Attributes::default());
    let r = span(ab, 1, ab, 1);
    super::registered(&mut dom, r)
        .insert_node(&mut dom, el)
        .unwrap();
    assert_eq!(dom.get_parent(el), Some(p));
    assert_eq!(dom.child_list_uncapped(p).len(), 3);
}

type Observation = ((Entity, usize, Entity, usize), Option<DomString>, bool);
type Events = Arc<Mutex<Vec<Observation>>>;
struct Observer {
    bridge: LiveRangeBridge,
    range: LiveRangeRef,
    source: Entity,
    events: Events,
}
impl MutationDispatcher for Observer {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        if matches!(
            event,
            MutationEvent::Insert { .. } | MutationEvent::Remove { .. }
        ) || matches!(event, MutationEvent::ReplaceData {node,..} | MutationEvent::TextChange {node,..} if *node == self.source)
        {
            let r = self.range.read(dom).unwrap();
            self.events.lock().unwrap().push((
                points(&r),
                crate::char_data::get_char_data(self.source, dom).ok(),
                matches!(event, MutationEvent::Insert { .. }),
            ));
        }
        self.bridge.handle(event, dom);
    }
}
fn observe(dom: &mut EcsDom, r: Range, source: Entity) -> (LiveRangeRef, Events) {
    let (mut registry, bridge) = LiveRangeRegistry::new_pair();
    let id = registry.register(r);
    let range = registry.range_ref(id).unwrap();
    let events = Events::default();
    dom.set_mutation_dispatcher(Box::new(Observer {
        bridge,
        range: range.clone(),
        source,
        events: events.clone(),
    }));
    (range, events)
}

#[test]
fn extract_appends_before_splicing_same_text() {
    let (mut dom, _, ab, _) = pair();
    let (live, events) = observe(&mut dom, span(ab, 0, ab, 1), ab);
    let mut records = Vec::new();
    let frag = live.extract_contents(&mut dom, &mut records).unwrap();
    let events = events.lock().unwrap();
    assert_eq!(events[0], ((ab, 0, ab, 1), Some("ab".into()), true));
    assert!(!events[1].2);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].target, frag);
    assert_eq!(records[0].added_nodes, [dom.get_first_child(frag).unwrap()]);
    assert_eq!(records[1].target, ab);
    assert_eq!(records[1].old_value.as_ref().unwrap(), "ab");
    assert_eq!(
        crate::char_data::get_char_data(dom.get_first_child(frag).unwrap(), &dom).unwrap(),
        "a"
    );
    assert_eq!(crate::char_data::get_char_data(ab, &dom).unwrap(), "b");
}

#[test]
fn a6_other_ranges_follow_the_removal() {
    let (mut dom, div, ab, _) = pair();
    let (mut reg, bridge) = LiveRangeRegistry::new_pair();
    dom.set_mutation_dispatcher(super::make_range_only_test_dispatcher(bridge));
    let inner = reg.register(span(ab, 1, ab, 1));
    let after = reg.register(span(div, 2, div, 2));
    let selected = reg.register(span(div, 0, div, 1));
    let records = reg.range_ref(selected).unwrap().delete_contents(&mut dom);
    assert_eq!(records.len(), 1);
    for (id, offset) in [(inner, 0), (after, 1)] {
        let r = reg.range_ref(id).unwrap().read(&dom).unwrap();
        assert_eq!(points(&r), (div, offset, div, offset));
    }
}
#[test]
fn a7_empty_start_text_keeps_the_original_removal_set() {
    let (mut dom, div, ab, cd) = pair();
    let mid = dom.create_element_ownerless_fixture("b", Attributes::default());
    let q = dom.get_parent(cd).unwrap();
    assert!(dom.insert_before(div, mid, q));
    let r = super::registered(&mut dom, span(ab, 0, cd, 0));
    let records = r.delete_contents(&mut dom);
    assert_eq!(records[1].removed_nodes, [mid]);
    assert_eq!(crate::char_data::get_char_data(ab, &dom).unwrap(), "");
    assert_eq!(points(&r.read(&dom).unwrap()), (div, 1, div, 1));
}
#[test]
fn text_offsets_are_not_child_positions() {
    for extract in [false, true] {
        let (mut dom, _, ab, _) = pair();
        let range = span(ab, 1, ab, 2);
        let resolved = super::containment::resolve((&range).into(), &dom).unwrap();
        assert!(super::containment::contained_roots(&resolved).is_empty());
        let live = super::registered(&mut dom, range);
        assert_eq!(live.read(&dom).unwrap().to_string(&dom), "b");
        if extract {
            let frag = live.extract_contents(&mut dom, &mut Vec::new()).unwrap();
            assert_eq!(
                crate::char_data::get_char_data(dom.get_first_child(frag).unwrap(), &dom).unwrap(),
                "b"
            );
        } else {
            live.delete_contents(&mut dom);
        }
        assert_eq!(crate::char_data::get_char_data(ab, &dom).unwrap(), "a");
        assert_eq!(points(&live.read(&dom).unwrap()), (ab, 1, ab, 1));
    }
}
#[test]
fn string_cuts_surrogate_pairs() {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let a = text(&mut dom, p, "😀");
    text(&mut dom, p, "!");
    let b = text(&mut dom, p, "😀");
    let r = super::registered(&mut dom, span(a, 1, b, 1));
    assert_eq!(
        r.read(&dom)
            .unwrap()
            .to_string(&dom)
            .units()
            .collect::<Vec<_>>(),
        [0xde00, 33, 0xd83d]
    );
}
#[test]
fn fragment_extends_collapsed_range_by_its_original_width() {
    let (mut dom, div, _, _) = pair();
    let fragment = dom.create_document_fragment_with_owner(dom.node_document_for_new_nodes(div));
    text(&mut dom, fragment, "x");
    text(&mut dom, fragment, "y");
    let live = super::registered(&mut dom, span(div, 1, div, 1));
    live.insert_node(&mut dom, fragment).unwrap();
    assert_eq!(points(&live.read(&dom).unwrap()), (div, 1, div, 3));
    assert!(dom.child_list_uncapped(fragment).is_empty());
}
#[test]
fn parentless_text_cannot_be_split_by_insert() {
    let mut dom = EcsDom::new();
    let t = dom.create_text_ownerless_fixture("ab");
    let x = dom.create_text_ownerless_fixture("x");
    let live = super::registered(&mut dom, span(t, 1, t, 1));
    assert_eq!(
        live.insert_node(&mut dom, x).unwrap_err().kind,
        elidex_script_session::DomApiErrorKind::HierarchyRequestError
    );
    assert_eq!(crate::char_data::get_char_data(t, &dom).unwrap(), "ab");
}
#[test]
fn document_checks_precede_insert_even_after_ten_thousand_comments() {
    for html in [true, false] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let comments: Vec<_> = (0..10_000)
            .map(|_| dom.create_comment_ownerless_fixture(""))
            .collect();
        assert!(dom.insert_children_before(doc, &comments, None));
        let doctype = |dom: &mut EcsDom| {
            dom.create_document_type(
                "html",
                "",
                "",
                elidex_ecs::NewNodeOwner::ownerless_fixture(),
            )
        };
        if html {
            element(&mut dom, doc, "html");
        } else {
            let dt = doctype(&mut dom);
            assert!(dom.append_child(doc, dt));
        }
        let mut candidates = vec![doctype(&mut dom)];
        if html {
            candidates.push(dom.create_element_ownerless_fixture("html", Attributes::default()));
        }
        let before = dom.child_list_uncapped(doc);
        let n = before.len();
        let (live, events) = observe(&mut dom, span(doc, n, doc, n), doc);
        for node in candidates {
            assert_eq!(
                live.insert_node(&mut dom, node).unwrap_err().kind,
                elidex_script_session::DomApiErrorKind::HierarchyRequestError
            );
            assert_eq!(dom.child_list_uncapped(doc), before);
            assert_eq!(points(&live.read(&dom).unwrap()), (doc, n, doc, n));
            assert!(events.lock().unwrap().is_empty());
        }
    }
}

#[test]
fn missing_destination_relation_rejects_before_source_removal() {
    let mut dom = EcsDom::new();
    // The ownerless element fixture's components except the private TreeRelation.
    let destination = dom.world_mut().spawn((
        NodeKind::Element,
        elidex_ecs::TagType("p".into()),
        Attributes::default(),
    ));
    let source = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = element(&mut dom, source, "x");
    let (mut registry, bridge) = LiveRangeRegistry::new_pair();
    let target_id = registry.register(Range::new(destination));
    let other_id = registry.register(span(source, 1, source, 1));
    let range = registry.range_ref(target_id).unwrap();
    let events = Events::default();
    dom.set_mutation_dispatcher(Box::new(Observer {
        bridge,
        range: range.clone(),
        source,
        events: events.clone(),
    }));
    assert_eq!(
        range.insert_node(&mut dom, child).unwrap_err().kind,
        elidex_script_session::DomApiErrorKind::HierarchyRequestError
    );
    assert_eq!(dom.child_list_uncapped(source), [child]);
    assert_eq!(dom.get_parent(child), Some(source));
    assert_eq!(
        points(&range.read(&dom).unwrap()),
        (destination, 0, destination, 0)
    );
    let other = registry.range_ref(other_id).unwrap().read(&dom).unwrap();
    assert_eq!(points(&other), (source, 1, source, 1));
    assert_eq!(registry.boundary_version(other_id), Some(0));
    assert!(events.lock().unwrap().is_empty());
}
