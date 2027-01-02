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
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    let bold = el(&mut dom, parent, "b");
    let italic = el(&mut dom, bold, "i");
    let left = dom.create_text_ownerless_fixture("ab");
    assert!(dom.append_child(italic, left));
    let middle = el(&mut dom, parent, "u");
    let emphasis = el(&mut dom, parent, "em");
    let right = dom.create_text_ownerless_fixture("cd");
    assert!(dom.append_child(emphasis, right));
    let live = registered(&mut dom, span(left, 1, right, 1));
    let fragment = live.extract_contents(&mut dom, &mut Vec::new()).unwrap();
    let nodes = dom.children(fragment);
    assert_eq!(nodes.len(), 3);
    assert!(dom.matches_element_name(nodes[0], elidex_ecs::ElementNameQuery::Html("b")));
    let inner = dom.get_first_child(nodes[0]).unwrap();
    assert!(dom.matches_element_name(inner, elidex_ecs::ElementNameQuery::Html("i")));
    assert_eq!(dom.child_text_content(inner), "b");
    assert_eq!(nodes[1], middle);
    assert!(dom.matches_element_name(nodes[2], elidex_ecs::ElementNameQuery::Html("em")));
    assert_eq!(dom.child_text_content(nodes[2]), "c");
    assert_eq!(dom.children(parent), [bold, emphasis]);
    assert_eq!(dom.child_text_content(italic), "a");
    assert_eq!(dom.child_text_content(emphasis), "d");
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
        let f = live.extract_contents(&mut dom, &mut Vec::new()).unwrap();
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
    let mut records = Vec::new();
    for result in [
        live.clone_contents(&mut dom, &mut records),
        live.extract_contents(&mut dom, &mut records),
    ] {
        assert_eq!(
            result.unwrap_err().kind,
            DomApiErrorKind::HierarchyRequestError
        );
    }
    assert!(records.is_empty());
    assert_eq!(dom.world().len(), count);
    assert_eq!(dom.children(doc), [dt]);
    assert_eq!(registry.boundary_version(id), Some(0));
}

use elidex_ecs::{CloneScope, CreationCause, MutationDispatcher, MutationEvent, ShadowInit};
use elidex_plugin::DomString;
use std::sync::{Arc, Mutex};

#[test]
fn empty_edge_keeps_data_node() {
    for suffix in [true, false] {
        let mut dom = EcsDom::new();
        let p = dom.create_element_ownerless_fixture("p", Attributes::default());
        let ab = dom.create_text_ownerless_fixture("ab");
        let i = el(&mut dom, p, "i");
        let r = if suffix {
            assert!(dom.insert_before(p, ab, i));
            span(ab, 2, p, 2)
        } else {
            assert!(dom.append_child(p, ab));
            span(p, 0, ab, 0)
        };
        let live = registered(&mut dom, r);
        let mut records = Vec::new();
        let f = live.extract_contents(&mut dom, &mut records).unwrap();
        let kids = dom.children(f);
        assert_eq!(kids.len(), 2);
        assert_eq!(kids[usize::from(suffix)], i);
        let copy = kids[usize::from(!suffix)];
        assert_ne!(copy, ab);
        assert_eq!(crate::char_data::get_char_data(copy, &dom).unwrap(), "");
        let source: Vec<_> = records.iter().filter(|m| m.target != f).collect();
        assert_eq!(source.len(), 2);
        assert_eq!(source[usize::from(!suffix)].target, ab);
        assert_eq!(
            source[usize::from(!suffix)].old_value.as_ref().unwrap(),
            "ab"
        );
        assert_eq!(source[usize::from(suffix)].removed_nodes, [i]);
        let empty = live.clone_contents(&mut dom, &mut Vec::new()).unwrap();
        assert!(dom.children(empty).is_empty());
    }
}

#[test]
fn cuts_keep_cdata_and_isolated_utf16_units() {
    for cross in [false, true] {
        let mut dom = EcsDom::new();
        let p = dom.create_element_ownerless_fixture("p", Attributes::default());
        let text = dom.create_text_ownerless_fixture("😀");
        dom.world_mut()
            .insert_one(text, NodeKind::CdataSection)
            .unwrap();
        assert!(dom.append_child(p, text));
        let r = if cross {
            span(text, 1, p, 1)
        } else {
            span(text, 1, text, 2)
        };
        let live = registered(&mut dom, r);
        for extract in [false, true] {
            let f = if extract {
                live.extract_contents(&mut dom, &mut Vec::new())
            } else {
                live.clone_contents(&mut dom, &mut Vec::new())
            }
            .unwrap();
            let copy = dom.get_first_child(f).unwrap();
            assert_eq!(dom.node_kind(copy), Some(NodeKind::CdataSection));
            assert_eq!(
                crate::char_data::get_char_data(copy, &dom).unwrap(),
                DomString::from_units(vec![0xde00])
            );
        }
        assert_eq!(
            crate::char_data::get_char_data(text, &dom).unwrap(),
            DomString::from_units(vec![0xd83d])
        );
    }
}

#[test]
fn reject_pi_before_allocating() {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let pi = dom.create_comment_ownerless_fixture("x");
    dom.world_mut()
        .insert_one(pi, NodeKind::ProcessingInstruction)
        .unwrap();
    assert!(dom.append_child(p, pi));
    for r in [span(pi, 0, p, 1), span(p, 0, pi, 1), span(pi, 0, pi, 0)] {
        let live = registered(&mut dom, r);
        let count = dom.world().len();
        let mut records = Vec::new();
        for result in [
            live.clone_contents(&mut dom, &mut records),
            live.extract_contents(&mut dom, &mut records),
        ] {
            assert_eq!(result.unwrap_err().kind, DomApiErrorKind::NotSupportedError);
        }
        assert!(records.is_empty());
        assert_eq!(count, dom.world().len());
    }
}

#[test]
fn reject_mismatched_data_before_allocating() {
    let mut dom = EcsDom::new();
    let t = dom.create_text_ownerless_fixture("ab");
    dom.world_mut().insert_one(t, NodeKind::Comment).unwrap();
    let live = registered(&mut dom, span(t, 0, t, 1));
    let count = dom.world().len();
    let mut records = Vec::new();
    for result in [
        live.clone_contents(&mut dom, &mut records),
        live.extract_contents(&mut dom, &mut records),
    ] {
        assert_eq!(result.unwrap_err().kind, DomApiErrorKind::InvalidStateError);
    }
    assert!(records.is_empty());
    assert_eq!(count, dom.world().len());
}

#[derive(Default)]
struct Trace {
    clones: Vec<(Entity, CloneScope)>,
    inserts: Vec<Entity>,
    first: Option<(Entity, usize, Entity, usize)>,
}
struct Probe {
    trace: Arc<Mutex<Trace>>,
    live: super::LiveRangeRef,
    bridge: super::LiveRangeBridge,
}
impl MutationDispatcher for Probe {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        let mut trace = self.trace.lock().unwrap();
        if trace.first.is_none() {
            let r = self.live.read(dom).unwrap();
            trace.first = Some((
                r.start_container,
                r.start_offset,
                r.end_container,
                r.end_offset,
            ));
        }
        match *event {
            MutationEvent::SubtreeCreated {
                root,
                cause: CreationCause::Clone(scope),
            } => trace.clones.push((root, scope)),
            MutationEvent::Insert { parent, .. } => trace.inserts.push(parent),
            _ => {}
        }
        drop(trace);
        self.bridge.handle(event, dom);
    }
}

fn traced(dom: &mut EcsDom, range: Range) -> (super::LiveRangeRef, Arc<Mutex<Trace>>) {
    let (mut registry, bridge) = LiveRangeRegistry::new_pair();
    let id = registry.register(range);
    let live = registry.range_ref(id).unwrap();
    let trace = Arc::new(Mutex::new(Trace::default()));
    dom.set_mutation_dispatcher(Box::new(Probe {
        trace: trace.clone(),
        live: live.clone(),
        bridge,
    }));
    (live, trace)
}

fn text(dom: &mut EcsDom, p: Entity, s: &str) -> Entity {
    let t = dom.create_text_ownerless_fixture(s);
    assert!(dom.append_child(p, t));
    t
}

fn contents_order(extract: bool) {
    use CloneScope::{SelfOnly, Subtree};
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    let before = text(&mut dom, parent, "a");
    let bold = el(&mut dom, parent, "b");
    let bc = text(&mut dom, bold, "bc");
    let italic = el(&mut dom, bold, "i");
    let descendant = text(&mut dom, italic, "d");
    let suffix = text(&mut dom, bold, "e");
    let end = text(&mut dom, parent, "f");
    let (live, trace) = traced(&mut dom, span(bc, 1, end, 1));
    let mut records = Vec::new();
    let frag = if extract {
        live.extract_contents(&mut dom, &mut records)
    } else {
        live.clone_contents(&mut dom, &mut records)
    }
    .unwrap();
    let trace = trace.lock().unwrap();
    let source: Vec<_> = records
        .iter()
        .filter(|r| [bc, bold, end].contains(&r.target))
        .collect();
    if extract {
        assert_eq!(dom.children(bold), [bc]);
        assert_eq!(dom.child_text_content(bold), "b");
        assert_eq!(dom.child_text_content(parent), "a");
        assert_eq!(
            source.iter().map(|r| r.target).collect::<Vec<_>>(),
            [bc, bold, bold, end]
        );
        assert_eq!(source[1].removed_nodes, [italic]);
        assert_eq!(source[2].removed_nodes, [suffix]);
    } else {
        assert_eq!(dom.children(bold), [bc, italic, suffix]);
        assert_eq!(dom.child_text_content(bold), "bce");
        assert_eq!(dom.child_text_content(parent), "af");
        assert!(source.is_empty());
    }
    let outer = dom.children(frag);
    assert_eq!(outer.len(), 2);
    let wrapper = outer[0];
    assert_ne!(wrapper, bold);
    assert!(dom.matches_element_name(wrapper, elidex_ecs::ElementNameQuery::Html("b")));
    let inner = dom.children(wrapper);
    assert_eq!(inner.len(), 3);
    assert_eq!(dom.child_text_content(wrapper), "ce");
    assert_eq!(dom.child_text_content(inner[1]), "d");
    assert_eq!(dom.child_text_content(frag), "f");
    assert_eq!(dom.children(parent), [before, bold, end]);
    let mut expected = vec![(wrapper, SelfOnly), (inner[0], SelfOnly)];
    if !extract {
        expected.extend([(inner[1], Subtree), (inner[2], Subtree)]);
    }
    expected.push((outer[1], SelfOnly));
    assert_eq!(trace.clones, expected);
    assert_eq!(inner[1] == italic, extract);
    assert_eq!(dom.get_first_child(inner[1]) == Some(descendant), extract);
    assert_eq!(inner[2] == suffix, extract);
    let range = live.read(&dom).unwrap();
    let original = (bc, 1, end, 1);
    let bounds = if extract {
        (parent, 2, parent, 2)
    } else {
        original
    };
    assert_eq!(trace.first, Some(bounds));
    assert_eq!(
        (
            range.start_container,
            range.start_offset,
            range.end_container,
            range.end_offset
        ),
        bounds
    );
    let batch = records.iter().position(|r| r.target == wrapper).unwrap();
    assert_eq!(records[batch - 1].removed_nodes, inner);
    assert_eq!(records[batch].added_nodes, inner);
}
#[test]
fn contents_creation_scopes() {
    contents_order(false);
}
#[test]
fn contents_source_order() {
    contents_order(true);
}
#[test]
fn collapse_at_first_event() {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    text(&mut dom, p, "a");
    let b = el(&mut dom, p, "b");
    let bc = text(&mut dom, b, "bc");
    let f = text(&mut dom, p, "f");
    let (live, trace) = traced(&mut dom, span(bc, 1, f, 1));
    live.extract_contents(&mut dom, &mut Vec::new()).unwrap();
    assert_eq!(trace.lock().unwrap().first, Some((p, 2, p, 2)));
}

#[test]
fn inner_shadow_receives_its_batch_first() {
    for extract in [true, false] {
        let mut dom = EcsDom::new();
        let p = dom.create_element_ownerless_fixture("p", Attributes::default());
        let outer = el(&mut dom, p, "div");
        let inner = el(&mut dom, outer, "div");
        for host in [outer, inner] {
            let root = dom
                .attach_shadow_with_init(
                    host,
                    ShadowInit {
                        clonable: true,
                        ..ShadowInit::default()
                    },
                )
                .unwrap();
            el(&mut dom, root, "slot");
        }
        let ab = text(&mut dom, inner, "ab");
        let (live, trace) = traced(&mut dom, span(ab, 1, p, 1));
        let frag = if extract {
            live.extract_contents(&mut dom, &mut Vec::new())
        } else {
            live.clone_contents(&mut dom, &mut Vec::new())
        }
        .unwrap();
        let x = dom.get_first_child(frag).unwrap();
        let y = dom.children(x)[0];
        let targets: Vec<_> = trace
            .lock()
            .unwrap()
            .inserts
            .iter()
            .copied()
            .filter(|&n| n == x || n == y)
            .collect();
        assert_eq!(targets, [y, x]);
        for host in [x, y] {
            let root = dom.get_shadow_root(host).unwrap();
            let slot = dom.get_first_child(root).unwrap();
            assert_eq!(dom.assigned_nodes(slot, false), dom.children(host));
        }
    }
}

fn deep(dom: &mut EcsDom, depth: usize, width: usize, right: bool) -> (Entity, Range) {
    let p = dom.create_element_ownerless_fixture("section", Attributes::default());
    let mut leaf = p;
    for _ in 0..depth {
        if !right {
            el(dom, leaf, "b");
        }
        let next = el(dom, leaf, "div");
        if right {
            el(dom, leaf, "i");
        }
        leaf = next;
    }
    if !right {
        for _ in 1..width {
            el(dom, leaf, "em");
        }
    }
    let ab = text(dom, leaf, "ab");
    if right {
        for _ in 1..width {
            el(dom, leaf, "em");
        }
    }
    let r = if right {
        span(ab, 1, p, dom.exposed_child_count(p))
    } else {
        span(p, 0, ab, 1)
    };
    (p, r)
}

#[test]
fn one_resolution_per_call() {
    use super::containment::RESOLVES;
    for n in [8, 32, 128] {
        for (depth, width) in [(n, 8), (8, n)] {
            for right in [false, true] {
                let mut dom = EcsDom::new();
                let (_, r) = deep(&mut dom, depth, width, right);
                let live = registered(&mut dom, r);
                for extract in [false, true] {
                    RESOLVES.with(|c| c.set(0));
                    if extract {
                        live.extract_contents(&mut dom, &mut Vec::new())
                    } else {
                        live.clone_contents(&mut dom, &mut Vec::new())
                    }
                    .unwrap();
                    assert_eq!(RESOLVES.with(std::cell::Cell::get), 1);
                }
            }
        }
    }
}

#[test]
fn right_prefix_precedes_empty_partial_child() {
    for extract in [false, true] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let left = el(&mut dom, parent, "a");
        let x = el(&mut dom, left, "x");
        let middle = el(&mut dom, parent, "m");
        let right = el(&mut dom, parent, "b");
        let y = el(&mut dom, right, "y");
        let end = el(&mut dom, right, "c");
        let live = registered(&mut dom, span(left, 0, end, 0));
        let mut records = Vec::new();
        let fragment = if extract {
            live.extract_contents(&mut dom, &mut records)
        } else {
            live.clone_contents(&mut dom, &mut records)
        }
        .unwrap();
        let [first, center, last]: [Entity; 3] = dom.children(fragment).try_into().unwrap();
        let [prefix, terminal]: [Entity; 2] = dom.children(last).try_into().unwrap();
        let [child]: [Entity; 1] = dom.children(first).try_into().unwrap();
        for (copy, source, tag) in [(first, left, "a"), (last, right, "b"), (terminal, end, "c")] {
            assert!(dom.matches_element_name(copy, elidex_ecs::ElementNameQuery::Html(tag)));
            assert_ne!(copy, source);
        }
        assert!(dom.children(terminal).is_empty());
        for (node, source, tag) in [(child, x, "x"), (center, middle, "m"), (prefix, y, "y")] {
            assert!(dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Html(tag)));
            assert_eq!(node == source, extract);
        }
    }
}
