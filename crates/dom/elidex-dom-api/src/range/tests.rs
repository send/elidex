//! Range unit tests — split out from `range/mod.rs` per the ~1000-line
//! file convention (PR186 R2 #5).

#![allow(unused_must_use)]

use super::*;
use elidex_ecs::{Attributes, EcsDom, ShadowRootMode, TextContent};
use elidex_script_session::MutationKind;

fn build_range_tree() -> (EcsDom, Entity, Entity, Entity, Entity) {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("Hello");
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let t2 = dom.create_text_ownerless_fixture(" World");

    dom.append_child(root, t1);
    dom.append_child(root, span);
    dom.append_child(span, t2);

    (dom, root, t1, span, t2)
}

#[test]
fn range_defaults_collapsed() {
    let (dom, root, _, _, _) = build_range_tree();
    let range = Range::new(root);
    assert!(range.collapsed());
    assert_eq!(range.common_ancestor_container(&dom), root);
}

#[test]
fn range_set_start_end() {
    let (dom, _root, t1, _span, t2) = build_range_tree();
    let mut range = Range::new(t1);
    range.set_start(t1, 2);
    range.set_end(t2, 3);
    assert!(!range.collapsed());
    assert_eq!(range.start_offset, 2);
    assert_eq!(range.end_offset, 3);
    // Common ancestor should be root (div).
    let _ca = range.common_ancestor_container(&dom);
}

#[test]
fn range_collapsed() {
    let (_dom, root, _, _, _) = build_range_tree();
    let mut range = Range::new(root);
    range.set_start(root, 0);
    range.set_end(root, 0);
    assert!(range.collapsed());
}

#[test]
fn range_common_ancestor() {
    let (dom, root, t1, _span, t2) = build_range_tree();
    let mut range = Range::new(t1);
    range.set_start(t1, 0);
    range.set_end(t2, 3);
    assert_eq!(range.common_ancestor_container(&dom), root);
}

#[test]
fn range_select_node_contents() {
    let (mut dom, _root, t1, _, _) = build_range_tree();
    let mut live = registered(&mut dom, Range::new(t1));
    live.select_node_contents(t1, &dom).unwrap();
    let range = live.read(&dom).unwrap();
    assert_eq!(range.start_offset, 0);
    assert_eq!(range.end_offset, 5); // "Hello" length
}

#[test]
fn range_clone() {
    let (_dom, root, _, _, _) = build_range_tree();
    let mut range = Range::new(root);
    range.set_start(root, 1);
    range.set_end(root, 2);
    let cloned = range.clone_range();
    assert_eq!(cloned.start_offset, 1);
    assert_eq!(cloned.end_offset, 2);
}

#[test]
fn range_compare_boundary_points() {
    let (dom, root, _t1, _span, _t2) = build_range_tree();
    let mut r1 = Range::new(root);
    r1.set_start(root, 0);
    r1.set_end(root, 2);

    let mut r2 = Range::new(root);
    r2.set_start(root, 1);
    r2.set_end(root, 3);

    assert_eq!(
        r1.compare_boundary_points(START_TO_START, &r2, &dom)
            .unwrap(),
        -1
    );
}

#[test]
fn range_compare_boundary_points_mixed_modes() {
    let (dom, _, text, _, _) = build_range_tree();
    let mut range = Range::new(text);
    range.set_start(text, 1);
    range.set_end(text, 4);

    // DOM §5.6 compareBoundaryPoints step 4 selects (end, start) then
    // (start, end) for these modes. Step 5 returns +1 for after, −1 for before.
    assert_eq!(
        (
            range
                .compare_boundary_points(START_TO_END, &range, &dom)
                .unwrap(),
            range
                .compare_boundary_points(END_TO_START, &range, &dom)
                .unwrap(),
        ),
        (1, -1)
    );
}

#[test]
fn range_to_string_same_text_node() {
    let (dom, _root, t1, _, _) = build_range_tree();
    let mut range = Range::new(t1);
    range.set_start(t1, 1);
    range.set_end(t1, 4);
    assert_eq!(range.to_string(&dom), "ell");
}

#[test]
fn range_delete_contents_same_text() {
    let (mut dom, _root, t1, _, _) = build_range_tree();
    let mut range = Range::new(t1);
    range.set_start(t1, 1);
    range.set_end(t1, 4);
    let live = registered(&mut dom, range);
    live.delete_contents(&mut dom);

    let tc = dom.world().get::<&TextContent>(t1).unwrap();
    assert_eq!(tc.0, "Ho");
    assert!(live.read(&dom).unwrap().collapsed());
}

#[test]
fn range_delete_contents_splits_text() {
    let (mut dom, _root, t1, _, _) = build_range_tree();
    let mut range = Range::new(t1);
    range.set_start(t1, 2);
    range.set_end(t1, 4);
    registered(&mut dom, range).delete_contents(&mut dom);

    let tc = dom.world().get::<&TextContent>(t1).unwrap();
    assert_eq!(tc.0, "Heo");
}

#[test]
fn range_extract_contents() {
    let (mut dom, _root, t1, _, _) = build_range_tree();
    let mut range = Range::new(t1);
    range.set_start(t1, 1);
    range.set_end(t1, 4);
    let frag = crate::range::registered(&mut dom, range)
        .extract_contents(&mut dom, &mut Vec::new())
        .unwrap();

    // Fragment should contain "ell".
    let children: Vec<_> = dom.children_iter(frag).collect();
    assert_eq!(children.len(), 1);
    let tc = dom.world().get::<&TextContent>(children[0]).unwrap();
    assert_eq!(tc.0, "ell");

    // Original text should be "Ho".
    let tc = dom.world().get::<&TextContent>(t1).unwrap();
    assert_eq!(tc.0, "Ho");
}

/// Codex PR418 R1 — `deleteContents` over a cross-container range spanning a
/// nested subtree must emit **one** childList removal record per top-level
/// contained node (DOM §5.6 deleteContents step 4), NOT an extra record per descendant.
/// Before the contained-root fix, `<wrap><inner/></wrap>` produced
/// a spurious second removal record targeting the already-detached `wrap`.
#[test]
fn range_delete_contents_omits_nested_removal_records() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("a");
    let wrap = dom.create_element_ownerless_fixture("wrap", Attributes::default());
    let inner = dom.create_element_ownerless_fixture("inner", Attributes::default());
    let t2 = dom.create_text_ownerless_fixture("b");
    dom.append_child(root, t1);
    dom.append_child(root, wrap);
    dom.append_child(wrap, inner);
    dom.append_child(root, t2);

    // Cross-container range: start in t1, end in t2 → spans `wrap` (and its
    // descendant `inner`) fully.
    let mut range = Range::new(root);
    range.set_start(t1, 1);
    range.set_end(t2, 0);
    let records = crate::range::registered(&mut dom, range).delete_contents(&mut dom);

    // §5.6 deleteContents cross-container order = step 9 start-trunc →
    // step 10 removals → step 11 end-trunc. Both boundary nodes are
    // CharacterData, so steps 9/11 each queue a characterData record
    // through DOM §4.10 “replace data” step 4, even though the splice
    // counts here are zero-width. `wrap` is the only top-level removal
    // (`inner` is omitted: its parent `wrap` is also contained).
    assert_eq!(records.len(), 3, "start-trunc + wrap removal + end-trunc");
    // Step 9: start-trunc on t1 (characterData).
    assert_eq!(records[0].kind, MutationKind::CharacterData);
    assert_eq!(records[0].target, t1);
    // Step 10: childList removal of the top-level `wrap`.
    assert_eq!(records[1].kind, MutationKind::ChildList);
    assert_eq!(records[1].target, root);
    assert_eq!(records[1].removed_nodes, vec![wrap]);
    // Step 11: end-trunc on t2 (characterData).
    assert_eq!(records[2].kind, MutationKind::CharacterData);
    assert_eq!(records[2].target, t2);
    // `wrap` (and its subtree) is gone from `root`.
    let kids: Vec<_> = dom.children_iter(root).collect();
    assert_eq!(kids, vec![t1, t2]);
}

/// DOM §5.6 deleteContents step 4 excludes children before the start offset.
#[test]
fn range_delete_contents_excludes_nodes_before_element_start_offset() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let c0 = dom.create_element_ownerless_fixture("a", Attributes::default());
    let c1 = dom.create_element_ownerless_fixture("b", Attributes::default());
    let c2 = dom.create_element_ownerless_fixture("c", Attributes::default());
    let tail = dom.create_text_ownerless_fixture("z");
    dom.append_child(root, c0);
    dom.append_child(root, c1);
    dom.append_child(root, c2);
    dom.append_child(root, tail);

    // Range [root:1 .. tail:0] → cross-container (root != tail); contains c1, c2
    // (indices 1,2) but NOT c0 (index 0, before the start offset).
    let mut range = Range::new(root);
    range.set_start(root, 1);
    range.set_end(tail, 0);
    let records = crate::range::registered(&mut dom, range).delete_contents(&mut dom);

    // Start container `root` is an Element (not CharacterData) → no step-9
    // record; c1, c2 are the contained top-level removals (step 10); the
    // end container `tail` is a Text (CharacterData) → one step-11
    // end-trunc characterData record (B1.3-ii), zero-width but
    // unconditional per §5.6 deleteContents step 11.
    assert_eq!(records.len(), 3, "c1 + c2 removals + tail end-trunc");
    assert_eq!(records[0].kind, MutationKind::ChildList);
    assert_eq!(records[0].removed_nodes, vec![c1]);
    assert_eq!(records[1].kind, MutationKind::ChildList);
    assert_eq!(records[1].removed_nodes, vec![c2]);
    assert_eq!(records[2].kind, MutationKind::CharacterData);
    assert_eq!(records[2].target, tail);
    // c0 (before the start offset) and tail (end container) survive.
    let kids: Vec<_> = dom.children_iter(root).collect();
    assert_eq!(kids, vec![c0, tail]);
}

/// This fixture checks the engine restriction `#11-range-insert-node-validity`.
/// Rejecting a ShadowRoot at a Text boundary must leave the text unsplit. DOM §5.6
/// insert step 6 checks pre-insertion validity before step 7 splits Text.
#[test]
fn range_insert_node_rejects_shadow_root_before_split() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t = dom.create_text_ownerless_fixture("hello");
    dom.append_child(root, t);
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(root, host);
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();

    let mut range = Range::new(t);
    range.set_start(t, 2);
    range.set_end(t, 2);
    let outcome = registered(&mut dom, range).insert_node(&mut dom, shadow);

    assert!(
        outcome.is_err(),
        "inserting a ShadowRoot must be rejected, not inserted"
    );
    // The text node must NOT have been split — still the original single node.
    let tc = dom.world().get::<&TextContent>(t).unwrap();
    assert_eq!(tc.0, "hello");
    // `t` is still root's first child with no spurious split-tail sibling.
    let kids: Vec<_> = dom.children_iter(root).collect();
    assert_eq!(kids, vec![t, host]);
}

#[test]
fn range_to_string_utf16_offsets() {
    // Test that Range offsets are treated as UTF-16 code units.
    // U+1F600 is 4 bytes in UTF-8 but 2 UTF-16 code units.
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t = dom.create_text_ownerless_fixture("A\u{1F600}B"); // "A<emoji>B" = 3 chars, 4 UTF-16 units
    dom.append_child(root, t);

    let mut range = Range::new(t);
    // UTF-16: A(1) + surrogate pair(2) + B(1) = 4 units
    // offset 1..3 should extract the emoji (surrogate pair)
    range.set_start(t, 1);
    range.set_end(t, 3);
    assert_eq!(range.to_string(&dom), "\u{1F600}");

    // offset 3..4 should extract "B"
    range.set_start(t, 3);
    range.set_end(t, 4);
    assert_eq!(range.to_string(&dom), "B");
}

#[test]
fn range_delete_utf16_offsets() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t = dom.create_text_ownerless_fixture("A\u{1F600}B");
    dom.append_child(root, t);

    let mut range = Range::new(t);
    range.set_start(t, 1);
    range.set_end(t, 3);
    registered(&mut dom, range).delete_contents(&mut dom);

    let tc = dom.world().get::<&TextContent>(t).unwrap();
    assert_eq!(tc.0, "AB");
}

#[test]
fn range_select_node_contents_utf16() {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let t = dom.create_text_ownerless_fixture("A\u{1F600}B");
    dom.append_child(root, t);

    let mut live = registered(&mut dom, Range::new(t));
    live.select_node_contents(t, &dom).unwrap();
    let range = live.read(&dom).unwrap();
    assert_eq!(range.start_offset, 0);
    // UTF-16 length: A(1) + surrogate(2) + B(1) = 4
    assert_eq!(range.end_offset, 4);
}

#[test]
fn range_insert_node() {
    let (mut dom, root, t1, _, _) = build_range_tree();
    let mut range = Range::new(t1);
    range.set_start(t1, 2);
    range.set_end(t1, 2);

    let new_elem = dom.create_element_ownerless_fixture("b", Attributes::default());
    let live = registered(&mut dom, range);
    live.insert_node(&mut dom, new_elem).unwrap();
    let updated = live.read(&dom).unwrap();
    assert_eq!((updated.end_container, updated.end_offset), (root, 2));

    // t1 should be "He", then <b>, then "llo".
    let children: Vec<_> = dom.children_iter(root).collect();
    assert!(children.len() >= 3);
    let tc = dom.world().get::<&TextContent>(children[0]).unwrap();
    assert_eq!(tc.0, "He");
    assert_eq!(children[1], new_elem);
}

#[test]
fn range_extract_contents_element_children() {
    // Test extracting element nodes (not just text).
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let a = dom.create_element_ownerless_fixture("a", Attributes::default());
    let b = dom.create_element_ownerless_fixture("b", Attributes::default());
    let c = dom.create_element_ownerless_fixture("c", Attributes::default());
    dom.append_child(div, a);
    dom.append_child(div, b);
    dom.append_child(div, c);

    // Range: div children [1..2] -> should extract <b>.
    let mut range = Range::new(div);
    range.set_start(div, 1);
    range.set_end(div, 2);
    let frag = crate::range::registered(&mut dom, range)
        .extract_contents(&mut dom, &mut Vec::new())
        .unwrap();

    // Fragment should contain <b>.
    let frag_children: Vec<_> = dom.children_iter(frag).collect();
    assert_eq!(frag_children.len(), 1);
    assert_eq!(frag_children[0], b);

    // Original div should have <a> and <c>.
    let div_children: Vec<_> = dom.children_iter(div).collect();
    assert_eq!(div_children.len(), 2);
    assert_eq!(div_children[0], a);
    assert_eq!(div_children[1], c);
}

#[test]
fn range_extract_contents_cross_container() {
    // Range spanning from text node t1 to text node t2 across containers.
    let (mut dom, _root, t1, _span, t2) = build_range_tree();
    // Tree: root -> [t1("Hello"), span -> [t2(" World")]]

    let mut range = Range::new(t1);
    range.set_start(t1, 3); // "Hel|lo" -> extract "lo"
    range.set_end(t2, 3); // " Wo|rld" -> extract " Wo"
    let frag = crate::range::registered(&mut dom, range)
        .extract_contents(&mut dom, &mut Vec::new())
        .unwrap();

    // t1 should be "Hel".
    let tc1 = dom.world().get::<&TextContent>(t1).unwrap();
    assert_eq!(tc1.0, "Hel");

    // t2 should be "rld".
    let tc2 = dom.world().get::<&TextContent>(t2).unwrap();
    assert_eq!(tc2.0, "rld");

    let children = dom.children(frag);
    assert_eq!(children.len(), 2);
    assert_eq!(
        crate::char_data::get_char_data(children[0], &dom).unwrap(),
        "lo"
    );
    assert!(dom.has_tag(children[1], "span"));
    assert_eq!(dom.child_text_content(children[1]), " Wo");
}

/// Codex PR426 R1 — a Comment-container `deleteContents` (F5-broadened to all
/// CharacterData) must adjust OTHER live ranges anchored in the same Comment.
/// `EcsDom::replace_comment_data` now fires `MutationEvent::ReplaceData` (the
/// container-agnostic live-range fixup `LiveRangeBridge::after_replace_data`),
/// so a sibling range past the deleted span shifts left by the deleted count
/// under DOM §4.10 “replace data” steps 10–11.
#[test]
fn comment_delete_contents_adjusts_other_live_ranges() {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let comment = dom.create_comment_ownerless_fixture("hello world");
    let _ = dom.append_child(parent, comment);
    let (mut reg, bridge) = LiveRangeRegistry::new_pair();
    dom.set_mutation_dispatcher(make_range_only_test_dispatcher(bridge));

    // Observer range at (comment, 5) — past the [1,4] deletion span.
    let mut observer = Range::new(comment);
    observer.set_start(comment, 5);
    observer.set_end(comment, 5);
    let id = reg.register(observer);

    // A separate range deletes [1,4] ("ell") → "ho world".
    let mut deleter = Range::new(comment);
    deleter.set_start(comment, 1);
    deleter.set_end(comment, 4);
    let id_delete = reg.register(deleter);
    reg.range_ref(id_delete).unwrap().delete_contents(&mut dom);

    let cd = dom
        .world()
        .get::<&elidex_ecs::CommentData>(comment)
        .expect("comment data");
    assert_eq!(cd.0, "ho world");

    reg.with_range(id, &dom, |range, _| {
        assert_eq!(range.start_container, comment);
        assert_eq!(
            range.start_offset, 2,
            "offset 5 past the 3-unit deletion shifts to 2 (not left stale at 5)"
        );
        assert_eq!(range.end_offset, 2);
    })
    .expect("observer range present");
}

// ---------------------------------------------------------------------------
// tq — the contained-node walk takes tree children (shadow roots are not
// candidates; WHATWG DOM §5.6 *contained* root clause).
// ---------------------------------------------------------------------------

/// Which stored order the host's light child and shadow root take.
#[derive(Clone, Copy, PartialEq)]
enum LightShape {
    /// No light child.
    None,
    /// Light child stored before the shadow root.
    Before,
    /// Light child stored after the shadow root (`attachShadow` then `appendChild`).
    After,
}

struct HostTree {
    dom: EcsDom,
    body: Entity,
    pre: Entity,
    host: Entity,
    post: Entity,
    sr: Entity,
    sp_text: Entity,
    light: Option<Entity>,
}

/// `body` has children (`pre` "pre", `host`, `post` "post"); `host` has a closed shadow
/// root holding `span` > "SHADOW"; the light child is "LIGHT".
fn build_host_tree(shape: LightShape) -> HostTree {
    let mut dom = EcsDom::new();
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    let pre = dom.create_text_ownerless_fixture("pre");
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    let post = dom.create_text_ownerless_fixture("post");
    dom.append_child(body, pre);
    dom.append_child(body, host);
    dom.append_child(body, post);
    let light = (shape != LightShape::None).then(|| dom.create_text_ownerless_fixture("LIGHT"));
    if let (LightShape::Before, Some(l)) = (shape, light) {
        dom.append_child(host, l);
    }
    let sr = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
    let sp = dom.create_element_ownerless_fixture("span", Attributes::default());
    let sp_text = dom.create_text_ownerless_fixture("SHADOW");
    dom.append_child(sr, sp);
    dom.append_child(sp, sp_text);
    if let (LightShape::After, Some(l)) = (shape, light) {
        dom.append_child(host, l);
    }
    HostTree {
        dom,
        body,
        pre,
        host,
        post,
        sr,
        sp_text,
        light,
    }
}

/// The P1 range: `(host, 0)` – `(body, index(host) + 1)`.
fn host_range(t: &HostTree) -> Range {
    let mut range = Range::new(t.host);
    range.set_start(t.host, 0);
    range.set_end(t.body, 2);
    range
}

fn light_containment(shape: LightShape) {
    let t = build_host_tree(shape);
    let mut r = Range::new(t.body);
    r.set_start(t.pre, 3);
    r.set_end(t.post, 0);
    let resolved = containment::resolve((&r).into(), &t.dom).unwrap();
    assert_eq!(containment::contained_roots(&resolved), [t.host]);
    assert_eq!(
        containment::contained_text_nodes(&resolved, &t.dom),
        t.light.into_iter().collect::<Vec<_>>()
    );
}
#[test]
fn light_only_a() {
    light_containment(LightShape::None);
}
#[test]
fn light_only_b() {
    light_containment(LightShape::Before);
}
#[test]
fn shadow_contents_c() {
    let mut t = build_host_tree(LightShape::None);
    let inside = t.dom.get_parent(t.sp_text).unwrap();
    assert!(t.dom.set_text_data(t.sp_text, "in").is_some());
    let (mut registry, bridge) = LiveRangeRegistry::new_pair();
    t.dom
        .set_mutation_dispatcher(make_range_only_test_dispatcher(bridge));
    let id = registry.register(Range::new(t.sr));
    let mut live = registry.range_ref(id).unwrap();
    live.select_node_contents(t.sr, &t.dom).unwrap();
    let r = live.read(&t.dom).unwrap();
    let resolved = containment::resolve((&r).into(), &t.dom).unwrap();
    assert_eq!(
        containment::contained_roots(&resolved),
        t.dom.child_list_uncapped(t.sr)
    );
    assert_eq!(
        containment::contained_text_nodes(&resolved, &t.dom),
        [t.sp_text]
    );
    let mut observer = Range::new(t.sp_text);
    observer.set_start(t.sp_text, 1);
    observer.set_end(t.sp_text, 1);
    let other = registry.register(observer);
    assert_eq!(live.read(&t.dom).unwrap().to_string(&t.dom), "in");
    let records = live.delete_contents(&mut t.dom);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].target, t.sr);
    assert_eq!(records[0].removed_nodes, [inside]);
    assert!(t.dom.child_list_uncapped(t.sr).is_empty());
    let adjusted = registry.range_ref(other).unwrap().read(&t.dom).unwrap();
    assert!(adjusted.collapsed());
    assert_eq!((adjusted.start_container, adjusted.start_offset), (t.sr, 0));
}
#[test]
fn light_only_d() {
    light_containment(LightShape::After);
}

fn delete_contents_over_host(shape: LightShape) {
    let mut t = build_host_tree(shape);
    let range = host_range(&t);
    let records = crate::range::registered(&mut t.dom, range).delete_contents(&mut t.dom);
    match t.light {
        None => assert!(records.is_empty(), "no node is contained"),
        Some(l) => {
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].target, t.host);
            assert_eq!(records[0].removed_nodes, vec![l]);
        }
    }
    for r in &records {
        assert!(!r.removed_nodes.contains(&t.sr));
        assert!(!r.removed_nodes.contains(&t.sp_text));
    }
    assert_eq!(t.dom.get_parent(t.sr), Some(t.host));
    assert_eq!(t.dom.get_shadow_root(t.host), Some(t.sr));
    assert_eq!(t.dom.shadow_host(t.sr), Some(t.host));
}

#[test]
fn delete_contents_over_host_leaves_shadow_root_linked_p1() {
    delete_contents_over_host(LightShape::None);
}

#[test]
fn delete_contents_over_host_leaves_shadow_root_linked_p1_light() {
    delete_contents_over_host(LightShape::Before);
}

#[test]
fn delete_contents_over_host_leaves_shadow_root_linked_p1c() {
    delete_contents_over_host(LightShape::After);
}

#[test]
fn extract_contents_over_host_leaves_shadow_root_linked_p2() {
    // No light child.
    let mut t = build_host_tree(LightShape::None);
    let range = host_range(&t);
    let mut records = Vec::new();
    let out = crate::range::registered(&mut t.dom, range)
        .extract_contents(&mut t.dom, &mut records)
        .unwrap();
    assert_eq!(t.dom.children_iter(out).count(), 0);
    assert!(records.is_empty());
    assert_eq!(t.dom.get_shadow_root(t.host), Some(t.sr));
    assert_eq!(t.dom.shadow_host(t.sr), Some(t.host));
}

#[test]
fn extract_contents_over_host_leaves_shadow_root_linked_p2_light() {
    // Light child before the root.
    let mut t = build_host_tree(LightShape::Before);
    let range = host_range(&t);
    let mut records = Vec::new();
    let out = crate::range::registered(&mut t.dom, range)
        .extract_contents(&mut t.dom, &mut records)
        .unwrap();
    assert_eq!(
        t.dom.children_iter(out).collect::<Vec<_>>(),
        vec![t.light.unwrap()]
    );
    assert_eq!(t.dom.get_shadow_root(t.host), Some(t.sr));
    assert_eq!(t.dom.shadow_host(t.sr), Some(t.host));
    for r in &records {
        assert!(!r.removed_nodes.contains(&t.sr));
    }
}

#[test]
fn extract_contents_over_host_leaves_shadow_root_linked_p2c() {
    // Light child after the root: the host's first stored child is the root.
    let mut t = build_host_tree(LightShape::After);
    let range = host_range(&t);
    let mut records = Vec::new();
    let out = crate::range::registered(&mut t.dom, range)
        .extract_contents(&mut t.dom, &mut records)
        .unwrap();
    assert_eq!(
        t.dom.children_iter(out).collect::<Vec<_>>(),
        vec![t.light.unwrap()]
    );
    assert_eq!(t.dom.get_parent(t.sr), Some(t.host));
    assert_eq!(t.dom.get_shadow_root(t.host), Some(t.sr));
    assert_eq!(t.dom.shadow_host(t.sr), Some(t.host));
    for r in &records {
        assert!(!r.removed_nodes.contains(&t.sr));
        assert!(!r.removed_nodes.contains(&t.sp_text));
    }
}

fn to_string_over_host(shape: LightShape, want: &str) {
    let t = build_host_tree(shape);
    let mut range = Range::new(t.pre);
    range.set_start(t.pre, 1);
    range.set_end(t.post, 2);
    assert_eq!(range.to_string(&t.dom), want);
}

#[test]
fn to_string_over_host_skips_shadow_tree_text_p3a() {
    to_string_over_host(LightShape::None, "repo");
}

#[test]
fn to_string_over_host_skips_shadow_tree_text_p3b() {
    to_string_over_host(LightShape::Before, "reLIGHTpo");
}

#[test]
fn to_string_over_host_skips_shadow_tree_text_p3c() {
    to_string_over_host(LightShape::After, "reLIGHTpo");
}

#[test]
fn failed_boundary_edits_preserve_both_endpoints() {
    use elidex_script_session::DomApiErrorKind::{IndexSizeError, InvalidNodeTypeError};
    let (mut dom, root, text, _, end) = build_range_tree();
    let dt = dom.create_document_type(
        "html",
        "",
        "",
        elidex_ecs::NewNodeOwner::ownerless_fixture(),
    );
    let mut r = Range::new(root);
    r.set_start(text, 1);
    r.set_end(end, 3);
    let mut r = registered(&mut dom, r);
    for (result, expected) in [
        (r.set_start_to_boundary(text, 99, &dom), IndexSizeError),
        (r.set_end_to_boundary(text, 99, &dom), IndexSizeError),
        (r.set_start_to_boundary(dt, 1, &dom), InvalidNodeTypeError),
        (r.set_end_to_boundary(dt, 1, &dom), InvalidNodeTypeError),
        (r.set_start_before(root, &dom), InvalidNodeTypeError),
        (r.set_start_after(root, &dom), InvalidNodeTypeError),
        (r.set_end_before(root, &dom), InvalidNodeTypeError),
        (r.set_end_after(root, &dom), InvalidNodeTypeError),
        (r.select_node(root, &dom), InvalidNodeTypeError),
        (r.select_node_contents(dt, &dom), InvalidNodeTypeError),
    ] {
        assert_eq!(result.unwrap_err().kind, expected);
    }
    let r = r.read(&dom).unwrap();
    assert_eq!(
        (
            r.start_container,
            r.start_offset,
            r.end_container,
            r.end_offset
        ),
        (text, 1, end, 3)
    );
}

#[test]
fn derived_shadow_positions_keep_the_stored_parent_until_tree_model_tr() {
    let mut dom = EcsDom::new();
    let h = dom.create_element_ownerless_fixture("div", Attributes::default());
    let sr = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    let mut live = registered(&mut dom, Range::new(h));
    let points = |live: &LiveRangeRef| {
        let r = live.read(&dom).unwrap();
        (
            r.start_container,
            r.start_offset,
            r.end_container,
            r.end_offset,
        )
    };
    live.set_start_after(sr, &dom).unwrap();
    assert_eq!(points(&live), (h, 1, h, 1));
    live.select_node_contents(h, &dom).unwrap();
    live.set_end_after(sr, &dom).unwrap();
    assert_eq!(points(&live), (h, 0, h, 1));
    live.select_node(sr, &dom).unwrap();
    assert_eq!(points(&live), (h, 0, h, 1));
}
