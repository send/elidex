use super::*;

// -----------------------------------------------------------------------
// Normalize
// -----------------------------------------------------------------------

#[test]
fn normalize_merge() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("hello ");
    let t2 = dom.create_text_ownerless_fixture("world");
    dom.append_child(div, t1);
    dom.append_child(div, t2);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    let children = dom.children(div);
    assert_eq!(children.len(), 1);
    let text = dom
        .world()
        .get::<&TextContent>(children[0])
        .unwrap()
        .0
        .clone();
    assert_eq!(text, "hello world");
}

#[test]
fn normalize_remove_empty() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t = dom.create_text_ownerless_fixture("");
    dom.append_child(div, t);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    assert!(dom.children(div).is_empty());
}

#[test]
fn normalize_no_change() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let t = dom.create_text_ownerless_fixture("hello");
    dom.append_child(div, span);
    dom.append_child(div, t);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    assert_eq!(dom.children(div).len(), 2);
}

#[test]
fn normalize_recursive() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("a");
    let t2 = dom.create_text_ownerless_fixture("b");
    dom.append_child(div, span);
    dom.append_child(span, t1);
    dom.append_child(span, t2);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    let span_children = dom.children(span);
    assert_eq!(span_children.len(), 1);
    let text = dom
        .world()
        .get::<&TextContent>(span_children[0])
        .unwrap()
        .0
        .clone();
    assert_eq!(text, "ab");
}

// -----------------------------------------------------------------------
// Normalize — sibling-walk fix (H4)
// -----------------------------------------------------------------------

#[test]
fn normalize_adjacent_merge() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("hello ");
    let t2 = dom.create_text_ownerless_fixture("world");
    dom.append_child(div, t1);
    dom.append_child(div, t2);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    let children = dom.children(div);
    assert_eq!(children.len(), 1);
    let tc = dom.world().get::<&TextContent>(children[0]).unwrap();
    assert_eq!(tc.0, "hello world");
}

#[test]
fn normalize_removes_empty() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("");
    let t2 = dom.create_text_ownerless_fixture("hello");
    dom.append_child(div, t1);
    dom.append_child(div, t2);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    let children = dom.children(div);
    assert_eq!(children.len(), 1);
    let tc = dom.world().get::<&TextContent>(children[0]).unwrap();
    assert_eq!(tc.0, "hello");
}

#[test]
fn normalize_three_adjacent() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("a");
    let t2 = dom.create_text_ownerless_fixture("b");
    let t3 = dom.create_text_ownerless_fixture("c");
    dom.append_child(div, t1);
    dom.append_child(div, t2);
    dom.append_child(div, t3);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    let children = dom.children(div);
    assert_eq!(children.len(), 1);
    let tc = dom.world().get::<&TextContent>(children[0]).unwrap();
    assert_eq!(tc.0, "abc");
}

#[test]
fn normalize_comment_boundary() {
    // Text nodes separated by a comment should NOT be merged.
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("before");
    let comment = dom.create_comment_ownerless_fixture("separator");
    let t2 = dom.create_text_ownerless_fixture("after");
    dom.append_child(div, t1);
    dom.append_child(div, comment);
    dom.append_child(div, t2);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    let children = dom.children(div);
    assert_eq!(children.len(), 3, "comment should prevent text merge");
    let tc1 = dom.world().get::<&TextContent>(children[0]).unwrap();
    assert_eq!(tc1.0, "before");
    let tc2 = dom.world().get::<&TextContent>(children[2]).unwrap();
    assert_eq!(tc2.0, "after");
}

#[test]
fn normalize_all_empty_text() {
    // All empty text nodes should be removed.
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("");
    let t2 = dom.create_text_ownerless_fixture("");
    dom.append_child(div, t1);
    dom.append_child(div, t2);

    Normalize.invoke(div, &[], &mut session, &mut dom).unwrap();

    let records = session.take_notify_records();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].removed_nodes, [t1]);
    assert_eq!(records[0].previous_sibling, None);
    assert_eq!(records[0].next_sibling, Some(t2));
    assert_eq!(records[1].removed_nodes, [t2]);
    assert_eq!(records[1].previous_sibling, None);
    assert_eq!(records[1].next_sibling, None);
    assert!(dom.children(div).is_empty());
}

// -----------------------------------------------------------------------
// GetTextContentNodeKind
// -----------------------------------------------------------------------

#[test]
fn text_content_get_element() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t = dom.create_text_ownerless_fixture("hello");
    dom.append_child(div, t);

    let r = GetTextContentNodeKind
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::String("hello".into()));
}

#[test]
fn text_content_get_document_null() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();

    let r = GetTextContentNodeKind
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Null);
}

#[test]
fn text_content_get_doctype_null() {
    let (mut dom, mut session) = setup();
    let dt = dom.create_document_type(
        "html",
        "",
        "",
        elidex_ecs::NewNodeOwner::ownerless_fixture(),
    );

    let r = GetTextContentNodeKind
        .invoke(dt, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Null);
}

#[test]
fn text_content_get_comment() {
    let (mut dom, mut session) = setup();
    let comment = dom.create_comment_ownerless_fixture("test comment");

    let r = GetTextContentNodeKind
        .invoke(comment, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::String("test comment".into()));
}

#[test]
fn text_content_get_text_node() {
    let (mut dom, mut session) = setup();
    let t = dom.create_text_ownerless_fixture("direct text");

    let r = GetTextContentNodeKind
        .invoke(t, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::String("direct text".into()));
}

#[test]
fn text_content_get_element_empty() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());

    let r = GetTextContentNodeKind
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::String(String::new().into()));
}

// -----------------------------------------------------------------------
// SetTextContentNodeKind
// -----------------------------------------------------------------------

#[test]
fn text_content_set_element() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let old = dom.create_text_ownerless_fixture("old");
    dom.append_child(div, old);

    SetTextContentNodeKind
        .invoke(
            div,
            &[JsValue::String("new".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let children = dom.children(div);
    assert_eq!(children.len(), 1);
    let text = dom
        .world()
        .get::<&TextContent>(children[0])
        .unwrap()
        .0
        .clone();
    assert_eq!(text, "new");
    // Old child removed (different entity).
    assert_ne!(children[0], old);
}

#[test]
fn text_content_set_document_noop() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let child = dom.create_element_ownerless_fixture("html", Attributes::default());
    dom.append_child(doc, child);

    SetTextContentNodeKind
        .invoke(
            doc,
            &[JsValue::String("ignored".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    // Children unchanged.
    assert_eq!(dom.children(doc).len(), 1);
}

#[test]
fn text_content_set_comment() {
    let (mut dom, mut session) = setup();
    let comment = dom.create_comment_ownerless_fixture("old");

    SetTextContentNodeKind
        .invoke(
            comment,
            &[JsValue::String("new".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let data = dom.world().get::<&CommentData>(comment).unwrap().0.clone();
    assert_eq!(data, "new");
}

// -----------------------------------------------------------------------
// SetNodeValue
// -----------------------------------------------------------------------

#[test]
fn node_value_set_text() {
    let (mut dom, mut session) = setup();
    let t = dom.create_text_ownerless_fixture("old");

    SetNodeValue
        .invoke(t, &[JsValue::String("new".into())], &mut session, &mut dom)
        .unwrap();

    let text = dom.world().get::<&TextContent>(t).unwrap().0.clone();
    assert_eq!(text, "new");
}

#[test]
fn node_value_set_comment() {
    let (mut dom, mut session) = setup();
    let c = dom.create_comment_ownerless_fixture("old");

    SetNodeValue
        .invoke(c, &[JsValue::String("new".into())], &mut session, &mut dom)
        .unwrap();

    let data = dom.world().get::<&CommentData>(c).unwrap().0.clone();
    assert_eq!(data, "new");
}

#[test]
fn node_value_set_element_noop() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());

    let r = SetNodeValue
        .invoke(
            div,
            &[JsValue::String("ignored".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(r, JsValue::Undefined);
}

#[test]
fn node_value_set_document_noop() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();

    let r = SetNodeValue
        .invoke(
            doc,
            &[JsValue::String("ignored".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(r, JsValue::Undefined);
}

// -----------------------------------------------------------------------
// textContent / nodeValue — CdataSection (M7) + existing behavior
// -----------------------------------------------------------------------

#[test]
fn text_content_text_node_direct() {
    let (mut dom, mut session) = setup();
    let text = dom.create_text_ownerless_fixture("hello");

    let result = GetTextContentNodeKind
        .invoke(text, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("hello".into()));
}

#[test]
fn set_text_content_text_node_direct() {
    let (mut dom, mut session) = setup();
    let text = dom.create_text_ownerless_fixture("old");

    SetTextContentNodeKind
        .invoke(
            text,
            &[JsValue::String("new".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let tc = dom.world().get::<&TextContent>(text).unwrap();
    assert_eq!(tc.0, "new");
}

#[test]
fn set_node_value_text_node_direct() {
    let (mut dom, mut session) = setup();
    let text = dom.create_text_ownerless_fixture("old");

    SetNodeValue
        .invoke(
            text,
            &[JsValue::String("new".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let tc = dom.world().get::<&TextContent>(text).unwrap();
    assert_eq!(tc.0, "new");
}

#[test]
fn normalize_preserves_exclusive_text_boundaries_and_detached_units() {
    use elidex_ecs::NodeKind;
    use elidex_plugin::DomString;
    let (mut dom, mut session) = setup();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let comment = dom.create_comment_ownerless_fixture("stop");
    let cdata = dom.create_text_ownerless_fixture("cdata");
    dom.world_mut()
        .insert_one(cdata, NodeKind::CdataSection)
        .unwrap();
    let high = dom.create_text_ownerless_fixture(DomString::from_units(vec![0xd83d]));
    let low = dom.create_text_ownerless_fixture(DomString::from_units(vec![0xde00]));
    let empty = std::array::from_fn::<_, 3, _>(|_| dom.create_text_ownerless_fixture(""));
    let x = dom.create_text_ownerless_fixture("x");
    let y = dom.create_text_ownerless_fixture("y");
    for child in [
        empty[0], high, empty[1], low, empty[2], comment, x, cdata, y,
    ] {
        assert!(dom.append_child(root, child));
    }
    Normalize.invoke(root, &[], &mut session, &mut dom).unwrap();
    let effects = session.take_notify_records();
    assert_eq!(effects.len(), 5);
    assert_eq!(effects[2].target, high);
    assert_eq!(
        effects[2].old_value,
        Some(DomString::from_units(vec![0xd83d]))
    );
    assert_eq!(effects[4].next_sibling, Some(comment));
    assert_eq!(dom.children(root), [high, comment, x, cdata, y]);
    assert_eq!(dom.world().get::<&TextContent>(high).unwrap().0, "😀");
    assert!(dom
        .world()
        .get::<&TextContent>(low)
        .unwrap()
        .0
        .units()
        .eq([0xde00]));
    for removed in empty.into_iter().chain([low]) {
        assert_eq!(dom.get_parent(removed), None);
    }
}

mod prefix_trace {
    use super::*;
    use crate::range::{LiveRangeBridge, LiveRangeRegistry, Range, RangeId};
    use elidex_ecs::{MutationDispatcher, MutationEvent};
    use elidex_plugin::DomString;
    use std::sync::{Arc, Mutex};

    // DOM §4.4 normalize() step 1 removes an empty Text and continues.
    // §4.2.3 remove step 3 invokes §5.6 live range pre-remove steps 4–7.
    // Only a later nonempty follower can then migrate the parent boundary
    // to the survivor (§4.4 steps 8–9).
    #[test]
    fn normalize_empty_text_boundaries_follow_removal_then_optional_merge() {
        type Points = Vec<((Entity, usize), (Entity, usize))>;
        type Snapshots = Arc<Mutex<Vec<(Entity, Points)>>>;
        struct RemovalTrace {
            bridge: LiveRangeBridge,
            registry: LiveRangeRegistry,
            ids: [RangeId; 5],
            snapshots: Snapshots,
        }
        impl MutationDispatcher for RemovalTrace {
            fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
                self.bridge.handle(event, dom);
                if let MutationEvent::Remove { node, .. } = *event {
                    let points = self
                        .ids
                        .iter()
                        .map(|&id| {
                            self.registry
                                .with_range(id, dom, |r, _| {
                                    (
                                        (r.start_container, r.start_offset),
                                        (r.end_container, r.end_offset),
                                    )
                                })
                                .unwrap()
                        })
                        .collect();
                    self.snapshots.lock().unwrap().push((node, points));
                }
            }
        }

        for merge in [false, true] {
            let (mut dom, mut session) = setup();
            let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
            let first = dom.create_text_ownerless_fixture("A");
            let empty = dom.create_text_ownerless_fixture("");
            let next = if merge {
                dom.create_text_ownerless_fixture("B")
            } else {
                dom.create_comment_ownerless_fixture("stop")
            };
            for child in [first, empty, next] {
                assert!(dom.append_child(parent, child));
            }

            let (mut registry, bridge) = LiveRangeRegistry::new_pair();
            let ids = [(empty, 0), (parent, 1), (parent, 2), (next, 1), (parent, 3)].map(
                |(node, offset)| {
                    registry.register(Range {
                        start_offset: offset,
                        end_offset: offset,
                        ..Range::new(node)
                    })
                },
            );
            let snapshots = Arc::new(Mutex::new(Vec::new()));
            dom.set_mutation_dispatcher(Box::new(RemovalTrace {
                bridge,
                registry,
                ids,
                snapshots: Arc::clone(&snapshots),
            }));
            Normalize
                .invoke(parent, &[], &mut session, &mut dom)
                .unwrap();

            let collapsed = |points: [(Entity, usize); 5]| -> Points {
                points.into_iter().map(|point| (point, point)).collect()
            };
            let mut expected = vec![(
                empty,
                collapsed([
                    (parent, 1),
                    (parent, 1),
                    (parent, 1),
                    (next, 1),
                    (parent, 2),
                ]),
            )];
            if merge {
                expected.push((
                    next,
                    collapsed([(first, 1), (first, 1), (first, 1), (first, 2), (parent, 1)]),
                ));
            }
            assert_eq!(*snapshots.lock().unwrap(), expected);
        }
    }

    type Events = Arc<Mutex<Vec<(&'static str, Entity, DomString)>>>;
    struct Trace {
        bridge: LiveRangeBridge,
        registry: LiveRangeRegistry,
        endpoints: Vec<(RangeId, RangeId)>,
        migrated: usize,
        after: RangeId,
        parent: Entity,
        first: Entity,
        events: Events,
    }
    impl Trace {
        fn check_migrated(&mut self, dom: &EcsDom) {
            for (index, &(inside, at_index)) in
                self.endpoints.iter().take(self.migrated).enumerate()
            {
                let offset = index + 1;
                for (id, end) in [(inside, offset + 1), (at_index, offset)] {
                    self.registry
                        .with_range(id, dom, |r, _| {
                            assert_eq!((r.start_container, r.start_offset), (self.first, offset));
                            assert_eq!((r.end_container, r.end_offset), (self.first, end));
                        })
                        .unwrap();
                }
            }
        }
    }

    impl MutationDispatcher for Trace {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            self.bridge.handle(event, dom);
            let (kind, child) = match *event {
                MutationEvent::TextChange {
                    node,
                    new_utf16_len,
                } => {
                    assert_eq!(node, self.first);
                    assert_eq!(
                        new_utf16_len,
                        dom.world().get::<&TextContent>(node).unwrap().0.len()
                    );
                    ("write", dom.get_next_sibling(node).unwrap())
                }
                MutationEvent::NormalizeMerge {
                    merged_child,
                    prev,
                    prev_old_len_utf16,
                    parent,
                    merged_child_index,
                } => {
                    assert_eq!(prev, self.first);
                    assert_eq!(parent, Some(self.parent));
                    assert_eq!(merged_child_index, Some(1));
                    assert_eq!(dom.get_parent(merged_child), parent);
                    self.migrated += 1;
                    assert_eq!(prev_old_len_utf16, self.migrated);
                    self.check_migrated(dom);
                    ("merge", merged_child)
                }
                MutationEvent::Remove {
                    node,
                    removed_index,
                    ..
                } => {
                    assert_eq!(removed_index, 1);
                    assert_eq!(dom.get_parent(node), None);
                    self.check_migrated(dom);
                    let end = dom.children(self.parent).len();
                    self.registry
                        .with_range(self.after, dom, |r, _| {
                            assert_eq!((r.start_container, r.start_offset), (self.parent, end));
                            assert_eq!((r.end_container, r.end_offset), (self.parent, end));
                        })
                        .unwrap();
                    ("remove", node)
                }
                _ => panic!("unexpected event during normalize"),
            };
            let value = dom
                .world()
                .get::<&TextContent>(self.first)
                .unwrap()
                .0
                .clone();
            self.events.lock().unwrap().push((kind, child, value));
        }
    }

    fn check_trace(units: &[Option<u16>]) {
        let (mut dom, mut session) = setup();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let nodes: Vec<_> = units
            .iter()
            .map(|unit| {
                dom.create_text_ownerless_fixture(DomString::from_units(
                    unit.iter().copied().collect(),
                ))
            })
            .collect();
        let outside = dom.create_comment_ownerless_fixture("stop");
        for node in nodes.iter().copied().chain([outside]) {
            assert!(dom.append_child(parent, node));
        }
        let (mut registry, bridge) = LiveRangeRegistry::new_pair();
        let mut endpoints = Vec::new();
        for (index, &node) in nodes.iter().enumerate().skip(1) {
            if units[index].is_none() {
                continue;
            }
            let inside = registry.register(Range {
                end_offset: 1,
                ..Range::new(node)
            });
            let at_index = registry.register(Range {
                start_offset: index,
                end_offset: index,
                ..Range::new(parent)
            });
            endpoints.push((inside, at_index));
        }
        let after = registry.register(Range {
            start_offset: nodes.len() + 1,
            end_offset: nodes.len() + 1,
            ..Range::new(parent)
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        dom.set_mutation_dispatcher(Box::new(Trace {
            bridge,
            registry,
            endpoints,
            migrated: 0,
            after,
            parent,
            first: nodes[0],
            events: Arc::clone(&events),
        }));
        Normalize
            .invoke(parent, &[], &mut session, &mut dom)
            .unwrap();
        let events = events.lock().unwrap();
        let mut actual = events.iter();
        for (index, &child) in nodes.iter().enumerate().skip(1) {
            let phases: &[&str] = if units[index].is_some() {
                &["write", "merge", "remove"]
            } else {
                &["remove"]
            };
            for &expected in phases {
                let (phase, node, value) = actual.next().unwrap();
                assert_eq!(*phase, expected);
                assert_eq!(*node, child);
                assert!(value.units().eq(units[..=index].iter().flatten().copied()));
            }
        }
        assert!(actual.next().is_none());
        assert_eq!(dom.children(parent), [nodes[0], outside]);
    }

    #[test]
    fn normalize_migrates_each_prefix_before_removal() {
        check_trace(&[65, 0xd83d, 0xde00, 66].map(Some));
    }

    #[test]
    fn normalize_empty_followers_only_remove_and_keep_migrated_endpoints() {
        check_trace(&[Some(65), None, Some(66), None, Some(67)]);
    }
}

fn normalize_generated_case(parts: &[&str], generated: &str) {
    use crate::range::{make_range_only_test_dispatcher, LiveRangeRegistry, Range};
    use elidex_css::{parse_stylesheet, Origin};
    use elidex_plugin::Size;
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, host));
    let nodes: Vec<_> = parts
        .iter()
        .map(|s| dom.create_text_ownerless_fixture(*s))
        .collect();
    assert!(dom.insert_children_before(host, &nodes, None));
    let css = parse_stylesheet(
        &format!("div::before {{content:'{generated}'}} div::after {{content:'R'}}"),
        Origin::Author,
    );
    elidex_style::resolve_styles(&mut dom, &[&css], Size::new(800.0, 600.0));
    let physical = dom.children(host);
    assert_eq!(physical.len(), nodes.len() + 2);
    let before = physical[0];
    let after = *physical.last().unwrap();
    let first = nodes[usize::from(parts[0].is_empty())];
    let last = *nodes.last().unwrap();
    let last_len = parts.last().unwrap().encode_utf16().count();
    let mut range = Range::new(last);
    range.set_end(last, last_len);
    let (mut registry, bridge) = LiveRangeRegistry::new_pair();
    dom.set_mutation_dispatcher(make_range_only_test_dispatcher(bridge));
    let live = registry.register(range);
    let positions = (parts == ["A", "B"]).then(|| {
        [first, last].map(|node| {
            let idx = dom.index_in_parent(node).unwrap();
            let mut point = Range::new(host);
            point.set_start(host, idx);
            point.set_end(host, idx);
            (registry.register(point), idx)
        })
    });
    Normalize.invoke(host, &[], &mut session, &mut dom).unwrap();
    let records = session.take_notify_records();
    if let Some([(at_first, original), (at_last, _)]) = positions {
        for (live, expected) in [(at_first, (host, original)), (at_last, (first, 1))] {
            let r = registry.range_ref(live).unwrap().read(&dom).unwrap();
            assert_eq!((r.start_container, r.start_offset), expected);
            assert_eq!((r.end_container, r.end_offset), expected);
        }
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].target, first);
        assert_eq!(records[1].removed_nodes, [last]);
        assert_eq!(records[1].previous_sibling, Some(first));
        assert_eq!(records[1].next_sibling, None);
    } else if parts[0].is_empty() {
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].removed_nodes, [nodes[0]]);
        assert_eq!(records[0].previous_sibling, None);
        assert_eq!(records[0].next_sibling, Some(first));
    } else if parts.len() == 1 {
        assert!(records.is_empty());
    }
    let mut authored = Vec::new();
    dom.visit_authored_children(host, |node| authored.push(node));
    let data = parts.concat();
    let total = data.encode_utf16().count();
    assert_eq!(dom.child_text_content(host), data.as_str());
    let range = registry.range_ref(live).unwrap().read(&dom).unwrap();
    assert_eq!(authored, [first]);
    assert_eq!(dom.children(host), [before, first, after]);
    assert_eq!(
        dom.world().get::<&TextContent>(before).unwrap().0,
        generated
    );
    assert_eq!(dom.world().get::<&TextContent>(after).unwrap().0, "R");
    assert_eq!(
        (range.start_container, range.start_offset),
        (first, total - last_len)
    );
    assert_eq!((range.end_container, range.end_offset), (first, total));
}

#[test]
fn normalize_generated_single() {
    normalize_generated_case(&["A"], "L");
}

#[test]
fn normalize_generated_pair() {
    normalize_generated_case(&["A", "B"], "L");
}

#[test]
fn normalize_generated_empty() {
    normalize_generated_case(&["😀", "", "BC"], "L");
    normalize_generated_case(&["", "A"], "L");
    normalize_generated_case(&["", "A"], "");
}

#[test]
fn normalize_respects_shadow_tree_boundary() {
    // DOM §4.4 normalize() visits descendants of the receiver.
    let (mut dom, mut session) = setup();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let light = ["A", "B"].map(|s| dom.create_text_ownerless_fixture(s));
    let shadow = ["C", "D"].map(|s| dom.create_text_ownerless_fixture(s));
    assert!(dom.insert_children_before(host, &light, None));
    assert!(dom.insert_children_before(root, &shadow, None));

    Normalize.invoke(host, &[], &mut session, &mut dom).unwrap();
    let records = session.take_notify_records();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].target, light[0]);
    assert_eq!(records[1].target, host);
    assert_eq!(records[1].next_sibling, None);
    assert_eq!(dom.children(host), [light[0]]);
    assert_eq!(dom.child_text_content(host), "AB");
    assert_eq!(dom.children(root), shadow);
    assert_eq!(dom.world().get::<&TextContent>(shadow[0]).unwrap().0, "C");
    assert_eq!(dom.world().get::<&TextContent>(shadow[1]).unwrap().0, "D");

    Normalize.invoke(root, &[], &mut session, &mut dom).unwrap();
    let records = session.take_notify_records();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].target, shadow[0]);
    assert_eq!(records[1].target, root);
    assert_eq!(dom.children(root), [shadow[0]]);
    assert_eq!(dom.child_text_content(root), "CD");
}
