//! DOM §4.2.10. A partial read must observe the same sequence as a full read.

use super::*;
use CollectionFilter as Filter;

fn element(dom: &mut EcsDom, tag: &str) -> Entity {
    dom.create_element_ownerless_fixture(tag, Attributes::default())
}

fn list(root: Entity, filter: Filter) -> LiveCollection {
    LiveCollection::new(root, filter, CollectionKind::HtmlCollection)
}

fn visits(list: &LiveCollection) -> usize {
    list.cursor.as_ref().expect("unfinished walk").visits
}

#[test]
fn indexed_reads_stop_at_the_requested_match_and_resume() {
    let mut dom = EcsDom::new();
    let root = element(&mut dom, "div");
    let nodes: Vec<_> = (0..5000).map(|_| element(&mut dom, "i")).collect();
    assert!(dom.insert_children_before(root, &nodes, None));
    let mut items = list(root, Filter::ByTagName("i".into()));
    assert_eq!(items.item(0, &dom), Some(nodes[0]));
    assert_eq!(visits(&items), 1);
    assert_eq!(items.item(7, &dom), Some(nodes[7]));
    assert_eq!(visits(&items), 8);
    assert_eq!(items.item(1, &dom), Some(nodes[1]));
    assert_eq!(visits(&items), 8);
    for &first in &nodes[..8] {
        assert_eq!(items.item(0, &dom), Some(first));
        assert!(dom.remove_child(root, first));
        assert!(items.item(0, &dom).is_some());
        assert_eq!(visits(&items), 1);
    }
    assert_eq!(items.item(usize::MAX, &dom), None);
    assert_eq!(items.length(&dom), nodes.len() - 8);
    assert_eq!(items.snapshot(&dom), &nodes[8..]);
}

#[test]
fn named_read_and_mutation_discard_the_old_position_and_prefix() {
    let mut dom = EcsDom::new();
    let root = element(&mut dom, "div");
    let host = element(&mut dom, "section");
    let outside = element(&mut dom, "aside");
    let shadow = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let mut items = list(root, Filter::ByClassNames(vec!["x".into()]));
    assert_eq!(items.item(0, &dom), None);
    let [a, b, c, d] = std::array::from_fn(|_| element(&mut dom, "i"));
    for node in [a, b, c, d] {
        let _ = dom.set_attribute(node, "class", "x");
    }
    let _ = dom.set_attribute(a, "id", "a");
    assert!(dom.append_child(shadow, d));
    assert!(dom.insert_children_before(host, &[a, b], None));
    assert!(dom.insert_children_before(root, &[host, c], None));
    assert_eq!(items.named_item(&dom, &[u16::from(b'a')]), Some(a));
    assert_eq!(items.cached_snapshot, [a]);
    let _ = dom.set_attribute(a, "class", "other");
    assert_eq!(items.item(0, &dom), Some(b));
    assert!(dom.append_child(outside, c));
    assert_eq!(items.snapshot(&dom), [b]);
    assert!(dom.append_child(root, c));
    assert_eq!(items.snapshot(&dom), [b, c]);
}

#[test]
fn option_walk_preserves_optgroup_scope_and_explicit_selection() {
    let mut dom = EcsDom::new();
    let select = element(&mut dom, "select");
    let outer = element(&mut dom, "optgroup");
    let nested = element(&mut dom, "optgroup");
    let second = element(&mut dom, "optgroup");
    let wrapper = element(&mut dom, "div");
    let [a, b, c, d] = std::array::from_fn(|_| element(&mut dom, "option"));
    for opt in [b, c, d] {
        let _ = dom.set_attribute(opt, "selected", "");
    }
    assert!(dom.append_child(nested, c));
    assert!(dom.insert_children_before(wrapper, &[b, nested], None));
    assert!(dom.insert_children_before(outer, &[a, wrapper], None));
    assert!(dom.append_child(second, d));
    assert!(dom.insert_children_before(select, &[outer, second], None));
    let mut options = list(select, Filter::Options);
    assert_eq!(options.item(0, &dom), Some(a));
    assert_eq!(visits(&options), 2);
    assert_eq!(options.snapshot(&dom), [a, b, d]);
    let mut selected = list(select, Filter::SelectedOptions);
    assert_eq!(selected.item(0, &dom), Some(b));
    assert_eq!(selected.snapshot(&dom), [b, d]);
}

#[test]
fn row_walk_resumes_across_sections_and_skips_foreign_rows() {
    let mut dom = EcsDom::new();
    let table = element(&mut dom, "table");
    let foot = element(&mut dom, "tfoot");
    let head = element(&mut dom, "thead");
    let body = element(&mut dom, "tbody");
    let svg = dom.create_element_ns(
        "tr",
        elidex_ecs::Namespace::Svg,
        Attributes::default(),
        elidex_ecs::NewNodeOwner::ownerless_fixture(),
    );
    let [a, b, c, d] = std::array::from_fn(|_| element(&mut dom, "tr"));
    assert!(dom.append_child(foot, d));
    assert!(dom.append_child(head, a));
    assert!(dom.insert_children_before(body, &[svg, c], None));
    assert!(dom.insert_children_before(table, &[foot, b, body, head], None));
    let mut rows = list(table, Filter::TableRows);
    assert_eq!(rows.item(0, &dom), Some(a));
    assert_eq!(visits(&rows), 5);
    assert_eq!(rows.item(2, &dom), Some(c));
    assert_eq!(rows.item(1, &dom), Some(b));
    assert_eq!(rows.snapshot(&dom), [a, b, c, d]);
}

#[test]
fn first_match_does_not_scan_the_remaining_siblings() {
    for (filter, parent, tag) in [
        (Filter::ByTagName("i".into()), "div", "i"),
        (Filter::ByClassNames(vec!["x".into()]), "div", "i"),
        (Filter::ByName("x".into()), "div", "input"),
        (Filter::Images, "div", "img"),
        (Filter::Forms, "div", "form"),
        (Filter::Links, "div", "a"),
        (Filter::FormControls, "form", "input"),
        (Filter::Options, "select", "option"),
        (Filter::DatalistOptions, "datalist", "option"),
        (Filter::SelectedOptions, "select", "option"),
        (
            Filter::DirectChildrenByTagName(vec!["tr".into()]),
            "tbody",
            "tr",
        ),
    ] {
        let mut dom = EcsDom::new();
        let root = element(&mut dom, parent);
        let mut attrs = Attributes::default();
        for key in ["name", "class", "href", "selected"] {
            attrs.set(key, "x");
        }
        let nodes: Vec<_> = (0..32)
            .map(|_| dom.create_element_ownerless_fixture(tag, attrs.clone()))
            .collect();
        assert!(dom.insert_children_before(root, &nodes, None));
        let mut items = list(root, filter);
        assert_eq!(items.item(0, &dom), Some(nodes[0]));
        assert_eq!(visits(&items), 1);
        assert_eq!(items.item(3, &dom), Some(nodes[3]));
        assert_eq!(visits(&items), 4);
        assert_eq!(items.snapshot(&dom), nodes);
    }
}

#[test]
fn detached_next_node_restarts_the_walk_during_despawn_capture() {
    let mut dom = EcsDom::new();
    let parent = element(&mut dom, "div");
    let [a, b, c] = ["i", "div", "i"].map(|tag| element(&mut dom, tag));
    for (node, id) in [(a, "a"), (b, "b"), (c, "c")] {
        let _ = dom.set_attribute(node, "id", id);
    }
    assert!(dom.insert_children_before(parent, &[a, b, c], None));
    dom.set_before_despawn(|dom, b| {
        let parent = dom.get_parent(b).unwrap();
        let a = dom.get_prev_sibling(b).unwrap();
        let c = dom.get_next_sibling(b).unwrap();
        let mut items = list(parent, Filter::ByTagName("i".into()));
        assert_eq!(items.item(0, dom), Some(a));
        Some(Box::new(move |dom| {
            assert_eq!(dom.get_parent(b), None);
            assert_eq!(items.snapshot(dom), [a, c]);
        }))
    });
    assert!(dom.despawn_subtree(b));
}

#[test]
fn implicit_selection_agrees_with_option_disabled_through_wrappers() {
    for (disabled_group, disabled_option) in [(true, false), (false, true), (false, false)] {
        let mut dom = EcsDom::new();
        let select = element(&mut dom, "select");
        let group = element(&mut dom, "optgroup");
        let wrapper = element(&mut dom, "div");
        let nested = element(&mut dom, "optgroup");
        let [skipped, first, last] = std::array::from_fn(|_| element(&mut dom, "option"));
        if disabled_group {
            let _ = dom.set_attribute(group, "disabled", "");
        }
        if disabled_option {
            let _ = dom.set_attribute(first, "disabled", "");
        }
        assert!(dom.append_child(nested, skipped));
        assert!(dom.insert_children_before(wrapper, &[nested, first], None));
        assert!(dom.append_child(group, wrapper));
        assert!(dom.insert_children_before(select, &[group, last], None));
        let mut options = list(select, Filter::Options);
        assert_eq!(options.snapshot(&dom), [first, last]);
        let expected = options
            .snapshot(&dom)
            .iter()
            .copied()
            .find(|&o| !crate::element::is_option_disabled(&dom, o))
            .unwrap();
        let mut selected = list(select, Filter::SelectedOptions);
        assert_eq!(selected.snapshot(&dom), [expected]);
    }
}
