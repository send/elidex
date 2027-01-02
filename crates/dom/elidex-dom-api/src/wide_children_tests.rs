//! Effects of reading the complete child list at DOM API boundaries.
use crate::{
    char_data::{GetBody, GetDoctype, SetTitle},
    document::GetElementById,
    element::{document_base, table_mutation},
    node_methods::CloneNode,
    range::{make_range_only_test_dispatcher, LiveRangeRegistry, Range},
    test_util::entity_of,
    traversal::{NodeIteratorAdjuster, NodeIteratorState},
};
use elidex_ecs::{Attributes, EcsDom, Entity, MutationDispatcher, MutationEvent, ShadowInit};
use elidex_plugin::JsValue;
use elidex_script_session::{DomApiHandler, SessionCore};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

const WIDE: usize = 10_002; // Past the former sibling cap of 10,000.

fn el(dom: &mut EcsDom, tag: &str) -> Entity {
    dom.create_element_ownerless_fixture(tag, Attributes::default())
}
fn fill(dom: &mut EcsDom, parent: Entity, tag: Option<&str>, n: usize) {
    let nodes: Vec<_> = (0..n)
        .map(|_| match tag {
            Some(t) => el(dom, t),
            None => dom.create_comment_ownerless_fixture(""),
        })
        .collect();
    assert!(dom.insert_children_before(parent, &nodes, None));
}
fn add(dom: &mut EcsDom, p: Entity, tag: &str) -> Entity {
    let e = el(dom, tag);
    assert!(dom.append_child(p, e));
    e
}

fn k1_clone_node_copies_light_shadow_and_template_tails(tag: &str) {
    let mut dom = EcsDom::new();
    let mut session = SessionCore::new();
    let p = el(&mut dom, "p");

    let parent = add(&mut dom, p, tag);
    let target = match tag {
        "div" => el(&mut dom, "span"),
        "template" => dom.attach_template_contents(parent, dom.node_document_for_new_nodes(parent)),
        _ => parent,
    };
    fill(
        &mut dom,
        target,
        Some("i"),
        if tag == "b" { WIDE - 2 } else { WIDE - 1 },
    );
    let input = add(&mut dom, target, "input");
    if tag == "div" {
        // Attach one wide subtree. Inserting each sibling directly into the
        // shadow root would recompute the slot projection on every append.
        let root = dom
            .attach_shadow_with_init(
                parent,
                ShadowInit {
                    clonable: true,
                    ..ShadowInit::default()
                },
            )
            .unwrap();
        assert!(dom.append_child(root, target));
    }
    let result = CloneNode
        .invoke(parent, &[JsValue::Bool(true)], &mut session, &mut dom)
        .unwrap();
    let copy = entity_of(&result, &session);
    let cloned = match tag {
        "div" => dom
            .get_first_child(dom.get_shadow_root(copy).unwrap())
            .unwrap(),
        "template" => dom.template_contents_fragment(copy).unwrap(),
        _ => copy,
    };
    let nodes = dom.children(cloned);
    let expected = if tag == "b" { WIDE - 1 } else { WIDE };
    assert_eq!(dom.children(target).len(), expected, "{tag}");
    assert_eq!(nodes.len(), expected, "{tag}");
    let last = *nodes.last().unwrap();
    assert!(dom.matches_element_name(last, elidex_ecs::ElementNameQuery::Html("input")));
    assert_ne!(last, input);
}

#[test]
fn k1_light() {
    k1_clone_node_copies_light_shadow_and_template_tails("b");
}

#[test]
fn k1_shadow() {
    k1_clone_node_copies_light_shadow_and_template_tails("div");
}

#[test]
fn k1_template() {
    k1_clone_node_copies_light_shadow_and_template_tails("template");
}

fn removal_tree(dom: &mut EcsDom, width: usize) -> (Entity, Entity, Entity) {
    let p = el(dom, "p");
    let b = add(dom, p, "b");
    fill(dom, b, Some("i"), width - 1);
    let z = dom.create_text_ownerless_fixture("z");
    assert!(dom.append_child(b, z));
    (p, b, z)
}

// DOM §4.2.3 live range pre-remove steps, including a move into a fragment.
fn d1_other_range_leaves_the_removed_subtree(extract: bool) {
    let mut dom = EcsDom::new();
    let (p, b, z) = removal_tree(&mut dom, if extract { WIDE - 1 } else { WIDE });
    let (mut registry, bridge) = LiveRangeRegistry::new_pair();
    let id = registry.register(Range::new(z));
    let mut cut = Range::new(p);
    cut.set_end(p, 1);
    let cut_id = registry.register(cut);
    dom.set_mutation_dispatcher(make_range_only_test_dispatcher(bridge));
    if extract {
        let frag = registry
            .range_ref(cut_id)
            .unwrap()
            .extract_contents(&mut dom, &mut Vec::new())
            .unwrap();
        assert_eq!(dom.get_parent(b), Some(frag));
    } else {
        assert!(dom.remove_child(p, b));
    }
    let r = registry.range_ref(id).unwrap().read(&dom).unwrap();
    assert_eq!(
        (
            r.start_container,
            r.start_offset,
            r.end_container,
            r.end_offset
        ),
        (p, 0, p, 0)
    );
}

#[test]
fn d1_remove() {
    d1_other_range_leaves_the_removed_subtree(false);
}

#[test]
fn d1_extract() {
    d1_other_range_leaves_the_removed_subtree(true);
}

struct Adjust(NodeIteratorAdjuster);
impl MutationDispatcher for Adjust {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        self.0.handle(event, dom);
    }
}

fn n1_n2_adjust_reference_at_tail_and_inside_removed_parent(subtree: bool) {
    let mut dom = EcsDom::new();
    let (p, b, z) = removal_tree(&mut dom, WIDE);
    let previous = dom.get_prev_sibling(z).unwrap();
    let state = NodeIteratorState {
        root: if subtree { p } else { b },
        what_to_show: u32::MAX,
        filter: None,
        reference: z,
        pointer_before: false,
    };
    let states = Arc::new(Mutex::new(HashMap::from([(1, state)])));
    dom.set_mutation_dispatcher(Box::new(Adjust(NodeIteratorAdjuster::new(states.clone()))));
    if subtree {
        assert!(dom.remove_child(p, b));
    } else {
        assert!(dom.remove_child(b, z));
    }
    let state = &states.lock().unwrap()[&1];
    assert_eq!(
        (state.reference, state.pointer_before),
        (if subtree { p } else { previous }, false)
    );
}

#[test]
fn n1_tail() {
    n1_n2_adjust_reference_at_tail_and_inside_removed_parent(false);
}

#[test]
fn n2_subtree() {
    n1_n2_adjust_reference_at_tail_and_inside_removed_parent(true);
}

#[test]
fn g1_b1_t5_both_ends_of_head() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = add(&mut dom, doc, "html");
    let head = add(&mut dom, html, "head");
    let mut attrs = Attributes::default();
    attrs.set("id", "k");
    attrs.set("href", "https://example.org/");
    let base = dom.create_element_ownerless_fixture("base", attrs);
    assert!(dom.append_child(head, base));
    fill(&mut dom, head, None, WIDE - 2);
    let style = add(&mut dom, head, "style");
    let mut session = SessionCore::new();
    let found = GetElementById
        .invoke(doc, &[JsValue::String("k".into())], &mut session, &mut dom)
        .unwrap();
    document_base::initialize_base_url_for_document(
        &mut dom,
        doc,
        &"https://example.com/".parse().unwrap(),
    );
    let url = document_base::document_base_url(&dom, doc);
    assert_eq!(
        (
            matches!(found, JsValue::ObjectRef(_)),
            url.as_str(),
            crate::cssom_sheet::collect_stylesheet_owners(doc, &dom)
        ),
        (true, "https://example.org/", vec![style])
    );
    assert_eq!(entity_of(&found, &session), base);
}

#[test]
fn t2_t9_document_children() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    fill(&mut dom, doc, None, WIDE - 2);
    let dt = dom.create_document_type("html", "", "", dom.node_document_for_new_nodes(doc));
    assert!(dom.append_child(doc, dt));
    let html = add(&mut dom, doc, "html");
    fill(&mut dom, html, None, WIDE - 2);
    let body = add(&mut dom, html, "body");
    let mut session = SessionCore::new();
    let d = GetDoctype.invoke(doc, &[], &mut session, &mut dom).unwrap();
    let b = GetBody.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert_eq!(
        (entity_of(&d, &session), entity_of(&b, &session)),
        (dt, body)
    );
}

#[test]
fn t3_replace_whole_title() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = add(&mut dom, doc, "html");
    let head = add(&mut dom, html, "head");
    let title = add(&mut dom, head, "title");
    fill(&mut dom, title, None, WIDE);
    SetTitle
        .invoke(
            doc,
            &[JsValue::String("x".into())],
            &mut SessionCore::new(),
            &mut dom,
        )
        .unwrap();
    assert_eq!(dom.children(title).len(), 1);
}

#[test]
fn t4_t7_last_row_and_cell() {
    let mut dom = EcsDom::new();
    let section = el(&mut dom, "tbody");
    fill(&mut dom, section, Some("tr"), WIDE);
    let row = dom.get_last_child(section).unwrap();
    fill(&mut dom, row, Some("td"), WIDE);
    let cell = dom.get_last_child(row).unwrap();
    let index = i32::try_from(WIDE - 1).unwrap();
    let c = table_mutation::delete_cell_from_row(row, &mut dom, index);
    let r = table_mutation::delete_row_from_section(section, &mut dom, index);
    assert!(c.is_ok() && r.is_ok());
    assert_eq!((dom.get_parent(cell), dom.get_parent(row)), (None, None));
}

#[test]
fn t6_t8_first_matching_child() {
    let mut dom = EcsDom::new();
    let details = el(&mut dom, "details");
    fill(&mut dom, details, None, WIDE - 2);
    let summary = add(&mut dom, details, "summary");
    let table = el(&mut dom, "table");
    fill(&mut dom, table, None, WIDE - 2);
    let head = add(&mut dom, table, "thead");
    assert_eq!(
        (
            crate::focus::tab_index_default_for(&dom, summary),
            table_mutation::first_section_child(table, &dom, "thead")
        ),
        (0, Some(head))
    );
}
