use super::filter::*;
use super::node_iterator::*;
use super::tree_walker::*;
use super::*;
use elidex_ecs::{Attributes, EcsDom};

/// Build: root(div) -> [span, text("hello"), p -> [text("world")], comment]
fn build_tree() -> (EcsDom, Entity, Entity, Entity, Entity, Entity, Entity) {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let text1 = dom.create_text_ownerless_fixture("hello");
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let text2 = dom.create_text_ownerless_fixture("world");
    let comment = dom.create_comment_ownerless_fixture("a comment");

    dom.append_child(root, span);
    dom.append_child(root, text1);
    dom.append_child(root, p);
    dom.append_child(p, text2);
    dom.append_child(root, comment);

    (dom, root, span, text1, p, text2, comment)
}

// --- TreeWalker tests ---

#[test]
fn treewalker_next_node_walks_elements() {
    let (dom, root, span, _text1, p, _text2, _comment) = build_tree();
    let mut tw = TreeWalker::new(root, SHOW_ELEMENT);

    assert_eq!(tw.next_node(&dom), Some(span));
    assert_eq!(tw.next_node(&dom), Some(p));
    assert_eq!(tw.next_node(&dom), None);
}

#[test]
fn treewalker_show_text_filters() {
    let (dom, root, _span, text1, _p, text2, _comment) = build_tree();
    let mut tw = TreeWalker::new(root, SHOW_TEXT);

    assert_eq!(tw.next_node(&dom), Some(text1));
    assert_eq!(tw.next_node(&dom), Some(text2));
    assert_eq!(tw.next_node(&dom), None);
}

#[test]
fn treewalker_parent_node_stops_at_root() {
    let (dom, root, _span, _text1, p, text2, _comment) = build_tree();
    let mut tw = TreeWalker::new(root, SHOW_ALL);
    tw.current_node = text2;

    assert_eq!(tw.parent_node(&dom), Some(p));
    assert_eq!(tw.parent_node(&dom), Some(root));
    // At root, should not go further.
    assert_eq!(tw.parent_node(&dom), None);
}

#[test]
fn treewalker_first_child_last_child() {
    let (dom, root, span, _text1, _p, _text2, comment) = build_tree();
    let mut tw = TreeWalker::new(root, SHOW_ALL);

    assert_eq!(tw.first_child(&dom), Some(span));
    tw.current_node = root;
    assert_eq!(tw.last_child(&dom), Some(comment));
}

// --- NodeIterator tests ---

#[test]
fn nodeiterator_next_previous_roundtrip() {
    let (dom, root, span, text1, p, text2, comment) = build_tree();
    let mut ni = NodeIterator::new(root, SHOW_ALL);

    // Forward
    assert_eq!(ni.next_node(&dom), Some(root));
    assert_eq!(ni.next_node(&dom), Some(span));
    assert_eq!(ni.next_node(&dom), Some(text1));
    assert_eq!(ni.next_node(&dom), Some(p));
    assert_eq!(ni.next_node(&dom), Some(text2));
    assert_eq!(ni.next_node(&dom), Some(comment));
    assert_eq!(ni.next_node(&dom), None);

    // Backward
    assert_eq!(ni.previous_node(&dom), Some(comment));
    assert_eq!(ni.previous_node(&dom), Some(text2));
    assert_eq!(ni.previous_node(&dom), Some(p));
    assert_eq!(ni.previous_node(&dom), Some(text1));
    assert_eq!(ni.previous_node(&dom), Some(span));
    assert_eq!(ni.previous_node(&dom), Some(root));
    assert_eq!(ni.previous_node(&dom), None);
}

#[test]
fn nodeiterator_pre_remove_check_advances() {
    let (dom, root, span, text1, _p, _text2, _comment) = build_tree();
    let mut ni = NodeIterator::new(root, SHOW_ALL);

    // Advance to span.
    ni.next_node(&dom); // root
    ni.next_node(&dom); // span
    assert_eq!(ni.reference_node, span);

    // Pre-remove span: should advance to text1.
    ni.pre_remove_check(span, &dom);
    assert_eq!(ni.reference_node, text1);
}

#[test]
fn nodeiterator_validate_reference_resets_on_removal() {
    let (mut dom, root, span, _text1, _p, _text2, _comment) = build_tree();
    let mut ni = NodeIterator::new(root, SHOW_ALL);

    // Advance to span.
    ni.next_node(&dom); // root
    ni.next_node(&dom); // span
    assert_eq!(ni.reference_node, span);

    // Actually remove span from the tree.
    dom.remove_child(root, span);

    // Next traversal should reset to root since span is no longer in tree.
    let next = ni.next_node(&dom);
    // After reset, pointer_before_reference is true, so returns root first.
    assert_eq!(next, Some(root));
}

// --- step_with_filter / FilterAction tests ---

/// Mock FilterAction that records visited nodes + returns a
/// fixed sequence of results indexed by visit count.
struct RecordingFilter {
    results: Vec<NodeFilterResult>,
    visited: Vec<Entity>,
    cursor: usize,
}

impl RecordingFilter {
    fn new(results: Vec<NodeFilterResult>) -> Self {
        Self {
            results,
            visited: Vec::new(),
            cursor: 0,
        }
    }
}

impl FilterAction for RecordingFilter {
    fn accept(&mut self, node: Entity) -> Result<NodeFilterResult, FilterError> {
        self.visited.push(node);
        let r = self.results[self.cursor];
        self.cursor += 1;
        Ok(r)
    }
}

/// FILTER_REJECT must prune descendants; FILTER_SKIP must descend.
/// Tree: div -> [section -> [p, em], aside]
/// Filter rejects `section`. Walker MUST jump to `aside` next,
/// skipping `p` / `em` (descendants of rejected node).
#[test]
fn step_with_filter_reject_prunes_subtree() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let section = dom.create_element_ownerless_fixture("section", Attributes::default());
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let em = dom.create_element_ownerless_fixture("em", Attributes::default());
    let aside = dom.create_element_ownerless_fixture("aside", Attributes::default());
    dom.append_child(root, section);
    dom.append_child(section, p);
    dom.append_child(section, em);
    dom.append_child(root, aside);

    let mut walker = TreeWalker::new(root, SHOW_ELEMENT);
    // Filter: Reject section, Accept aside.
    let mut filter = RecordingFilter::new(vec![NodeFilterResult::Reject, NodeFilterResult::Accept]);

    let next = step_with_filter(&mut walker, &dom, &mut filter).expect("step ok");

    assert_eq!(next, Some(aside), "Reject must prune `section`'s subtree");
    assert_eq!(
        filter.visited,
        vec![section, aside],
        "filter must NOT visit p / em (descendants of rejected node)"
    );
}

/// FILTER_SKIP descends into children (opposite of Reject).
/// Same tree; filter skips `section`. Walker MUST visit `p`.
#[test]
fn step_with_filter_skip_descends_into_subtree() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let section = dom.create_element_ownerless_fixture("section", Attributes::default());
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.append_child(root, section);
    dom.append_child(section, p);

    let mut walker = TreeWalker::new(root, SHOW_ELEMENT);
    let mut filter = RecordingFilter::new(vec![NodeFilterResult::Skip, NodeFilterResult::Accept]);

    let next = step_with_filter(&mut walker, &dom, &mut filter).expect("step ok");

    assert_eq!(next, Some(p), "Skip must descend into `section`");
    assert_eq!(filter.visited, vec![section, p]);
}

/// FILTER_ACCEPT returns the first matching node and stops.
#[test]
fn step_with_filter_accept_returns_immediately() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(root, span);

    let mut walker = TreeWalker::new(root, SHOW_ELEMENT);
    let mut filter = RecordingFilter::new(vec![NodeFilterResult::Accept]);

    let next = step_with_filter(&mut walker, &dom, &mut filter).expect("step ok");

    assert_eq!(next, Some(span));
    assert_eq!(walker.current_node, span, "Accept must move walker.current");
}

// --- Normalize full-tree test ---

#[test]
fn normalize_merges_adjacent_text_full_tree() {
    use elidex_ecs::TextContent;

    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("hello");
    let t2 = dom.create_text_ownerless_fixture(" ");
    let t3 = dom.create_text_ownerless_fixture("world");

    dom.append_child(root, p);
    dom.append_child(p, t1);
    dom.append_child(p, t2);
    dom.append_child(p, t3);

    // normalize via the handler
    crate::node_methods::Normalize::normalize_entity(root, &mut dom);

    // p should have one text child: "hello world"
    let children: Vec<_> = dom.children_iter(p).collect();
    assert_eq!(children.len(), 1);
    let text = dom.world().get::<&TextContent>(children[0]).unwrap();
    assert_eq!(text.0, "hello world");
}
