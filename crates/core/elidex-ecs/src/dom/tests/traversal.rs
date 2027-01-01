use super::*;

// ---------------------------------------------------------------------------
// traverse_descendants
// ---------------------------------------------------------------------------

#[test]
fn traverse_descendants_pre_order() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let a = elem(&mut dom, "a");
    let b = elem(&mut dom, "b");
    let c = elem(&mut dom, "c");
    assert!(dom.append_child(root, a));
    assert!(dom.append_child(root, b));
    assert!(dom.append_child(a, c));

    let mut visited = Vec::new();
    dom.traverse_descendants(root, |e| {
        visited.push(e);
        true
    });
    // Pre-order: a, c (child of a), b
    assert_eq!(visited, vec![a, c, b]);
}

#[test]
fn traverse_descendants_early_stop() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let a = elem(&mut dom, "a");
    let b = elem(&mut dom, "b");
    assert!(dom.append_child(root, a));
    assert!(dom.append_child(root, b));

    let mut visited = Vec::new();
    dom.traverse_descendants(root, |e| {
        visited.push(e);
        false // stop after first
    });
    assert_eq!(visited, vec![a]);
}

#[test]
fn traverse_descendants_empty() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");

    let mut count = 0;
    dom.traverse_descendants(root, |_| {
        count += 1;
        true
    });
    assert_eq!(count, 0);
}

// ---------------------------------------------------------------------------
// find_by_id
// ---------------------------------------------------------------------------

#[test]
fn find_by_id_found() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let child = dom.create_element_ownerless_fixture("span", {
        let mut a = Attributes::default();
        a.set("id", "target");
        a
    });
    assert!(dom.append_child(root, child));

    assert_eq!(dom.find_by_id(root, "target"), Some(child));
}

#[test]
fn find_by_id_not_found() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");
    assert!(dom.append_child(root, child));

    assert_eq!(dom.find_by_id(root, "nonexistent"), None);
}

#[test]
fn find_by_id_nested() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let mid = elem(&mut dom, "section");
    let deep = dom.create_element_ownerless_fixture("p", {
        let mut a = Attributes::default();
        a.set("id", "deep");
        a
    });
    assert!(dom.append_child(root, mid));
    assert!(dom.append_child(mid, deep));

    assert_eq!(dom.find_by_id(root, "deep"), Some(deep));
}

#[test]
fn find_by_id_ignores_non_descendants() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    // orphan is NOT a descendant of root
    let _orphan = dom.create_element_ownerless_fixture("span", {
        let mut a = Attributes::default();
        a.set("id", "orphan");
        a
    });

    assert_eq!(dom.find_by_id(root, "orphan"), None);
}

// ---------------------------------------------------------------------------
// first_element_child / last_element_child
// ---------------------------------------------------------------------------

#[test]
fn first_and_last_element_child_skip_text() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let text_head = dom.create_text_ownerless_fixture("lead");
    let a = elem(&mut dom, "a");
    let text_mid = dom.create_text_ownerless_fixture("middle");
    let b = elem(&mut dom, "b");
    let text_tail = dom.create_text_ownerless_fixture("trail");
    assert!(dom.append_child(root, text_head));
    assert!(dom.append_child(root, a));
    assert!(dom.append_child(root, text_mid));
    assert!(dom.append_child(root, b));
    assert!(dom.append_child(root, text_tail));

    assert_eq!(dom.first_element_child(root), Some(a));
    assert_eq!(dom.last_element_child(root), Some(b));
}

#[test]
fn first_element_child_empty_and_text_only() {
    let mut dom = EcsDom::new();
    let empty = elem(&mut dom, "div");
    assert_eq!(dom.first_element_child(empty), None);
    assert_eq!(dom.last_element_child(empty), None);

    let text_only = elem(&mut dom, "p");
    let t = dom.create_text_ownerless_fixture("x");
    assert!(dom.append_child(text_only, t));
    assert_eq!(dom.first_element_child(text_only), None);
    assert_eq!(dom.last_element_child(text_only), None);
}

// ---------------------------------------------------------------------------
// next_element_sibling / prev_element_sibling
// ---------------------------------------------------------------------------

#[test]
fn element_siblings_skip_non_elements() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let a = elem(&mut dom, "a");
    let t1 = dom.create_text_ownerless_fixture("t1");
    let t2 = dom.create_text_ownerless_fixture("t2");
    let b = elem(&mut dom, "b");
    assert!(dom.append_child(root, a));
    assert!(dom.append_child(root, t1));
    assert!(dom.append_child(root, t2));
    assert!(dom.append_child(root, b));

    assert_eq!(dom.next_element_sibling(a), Some(b));
    assert_eq!(dom.prev_element_sibling(b), Some(a));
    assert_eq!(dom.next_element_sibling(b), None);
    assert_eq!(dom.prev_element_sibling(a), None);
}

#[test]
fn element_walkers_agree_with_is_element_on_node_kind_only_entity() {
    // Regression for the predicate-alignment gap surfaced by PR #203
    // R2: `first/last_element_child` and `next/prev_element_sibling`
    // must use `EcsDom::is_element` (reads `NodeKind` only)
    // so they cannot disagree with `child_element_count` / `is_element`
    // on an entity that carries `NodeKind::Element` without `TagType`.
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    // Spawn an Element-by-NodeKind entity without a TagType component;
    // `is_element` returns `true` for it, so the walkers must too.
    let nk_only = dom
        .world_mut()
        .spawn((NodeKind::Element, TreeRelation::default()));
    assert!(dom.is_element(nk_only));
    let plain = elem(&mut dom, "span");
    assert!(dom.append_child(root, nk_only));
    assert!(dom.append_child(root, plain));

    assert_eq!(dom.first_element_child(root), Some(nk_only));
    assert_eq!(dom.last_element_child(root), Some(plain));
    assert_eq!(dom.next_element_sibling(nk_only), Some(plain));
    assert_eq!(dom.prev_element_sibling(plain), Some(nk_only));
}

// ---------------------------------------------------------------------------
// first_child_with_tag
// ---------------------------------------------------------------------------

#[test]
fn first_child_with_tag_requires_exact_html_name() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let foreign = dom.create_element_ns(
        "a",
        Namespace::Svg,
        Attributes::default(),
        NewNodeOwner::NONE,
    );
    assert!(dom.append_child(root, foreign));
    assert_eq!(dom.namespace_of(foreign).uri(), Namespace::Svg.uri());
    let a = elem(&mut dom, "a");
    let b = elem(&mut dom, "b");
    assert!(dom.append_child(root, a));
    assert!(dom.append_child(root, b));

    assert_eq!(dom.first_child_with_tag(root, "a"), Some(a));
    assert_eq!(dom.first_child_with_tag(root, "A"), None);
    assert_eq!(dom.first_child_with_tag(root, "b"), Some(b));
}

#[test]
fn first_child_with_tag_missing() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    assert!(dom.append_child(root, a));

    assert_eq!(dom.first_child_with_tag(root, "p"), None);
}

#[test]
fn first_child_with_tag_does_not_recurse() {
    // Spec: first_child_with_tag only scans direct children.
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let mid = elem(&mut dom, "section");
    let deep = elem(&mut dom, "p");
    assert!(dom.append_child(root, mid));
    assert!(dom.append_child(mid, deep));

    assert_eq!(dom.first_child_with_tag(root, "p"), None);
    assert_eq!(dom.first_child_with_tag(mid, "p"), Some(deep));
}

// ---------------------------------------------------------------------------
// for_each_uncapped_shadow_inclusive (W1–W4, plan
// `docs/plans/2026-10-eh-attrs-slice-a.md` §4.3)
// ---------------------------------------------------------------------------

fn uncapped_walk(dom: &EcsDom, root: Entity, mode: TemplateContentsWalk) -> Vec<Entity> {
    let mut out = Vec::new();
    dom.for_each_uncapped_shadow_inclusive(root, mode, &mut |e| out.push(e));
    out
}

#[test]
fn w1_uncapped_walk_reaches_past_depth_and_breadth_caps() {
    // Depth: a chain past MAX_ANCESTOR_DEPTH, built bottom-up (O(1) appends).
    let mut dom = EcsDom::new();
    let deepest = elem(&mut dom, "div");
    let mut root = deepest;
    for _ in 0..(MAX_ANCESTOR_DEPTH + 5) {
        let parent = elem(&mut dom, "div");
        assert!(dom.append_child(parent, root));
        root = parent;
    }
    let visited = uncapped_walk(&dom, root, TemplateContentsWalk::Exclude);
    assert_eq!(visited.len(), MAX_ANCESTOR_DEPTH + 6, "every chain node");
    assert_eq!(
        visited.last(),
        Some(&deepest),
        "the node below the depth cap is visited"
    );

    // Breadth: one parent with more than MAX_ANCESTOR_DEPTH children (a
    // separate DOM, so each append stays cheap).
    let mut dom = EcsDom::new();
    let wide = elem(&mut dom, "div");
    let mut last = wide;
    for _ in 0..(MAX_ANCESTOR_DEPTH + 5) {
        last = elem(&mut dom, "span");
        assert!(dom.append_child(wide, last));
    }
    let visited = uncapped_walk(&dom, wide, TemplateContentsWalk::Exclude);
    assert_eq!(
        visited.len(),
        MAX_ANCESTOR_DEPTH + 6,
        "parent + every child"
    );
    assert_eq!(
        visited.last(),
        Some(&last),
        "the child past the breadth cap is visited"
    );
}

#[test]
fn w2_uncapped_walk_visits_in_shadow_including_tree_order() {
    // WHATWG DOM §4.8: shadow-including preorder — host, its shadow root and
    // shadow tree, then its light children.
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let light_a = elem(&mut dom, "p");
    let light_a_child = elem(&mut dom, "em");
    let light_b = elem(&mut dom, "p");
    assert!(dom.append_child(host, light_a));
    assert!(dom.append_child(light_a, light_a_child));
    assert!(dom.append_child(host, light_b));
    let sr = dom
        .attach_shadow(host, ShadowRootMode::Open)
        .expect("attach");
    let shadow_a = elem(&mut dom, "span");
    let shadow_a_child = elem(&mut dom, "b");
    let shadow_b = elem(&mut dom, "span");
    assert!(dom.append_child(sr, shadow_a));
    assert!(dom.append_child(shadow_a, shadow_a_child));
    assert!(dom.append_child(sr, shadow_b));

    assert_eq!(
        uncapped_walk(&dom, host, TemplateContentsWalk::Exclude),
        vec![
            host,
            sr,
            shadow_a,
            shadow_a_child,
            shadow_b,
            light_a,
            light_a_child,
            light_b
        ]
    );
}

#[test]
fn w3_template_contents_excluded_or_included_by_mode() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = elem(&mut dom, "div");
    assert!(dom.append_child(doc, root));
    let template = elem(&mut dom, "template");
    assert!(dom.append_child(root, template));
    let fragment = dom.attach_template_contents(template, dom.node_document_for_new_nodes(doc));
    let inside = elem(&mut dom, "button");
    assert!(dom.append_child(fragment, inside));
    let after = elem(&mut dom, "p");
    assert!(dom.append_child(root, after));

    let excluded = uncapped_walk(&dom, root, TemplateContentsWalk::Exclude);
    assert_eq!(
        excluded,
        vec![root, template, after],
        "Exclude: contents are not descendants"
    );

    let included = uncapped_walk(&dom, root, TemplateContentsWalk::Include);
    assert!(
        included.contains(&fragment) && included.contains(&inside),
        "Include reaches them"
    );
    let pos = |e: Entity| included.iter().position(|x| *x == e).expect("visited");
    assert!(pos(template) < pos(fragment) && pos(fragment) < pos(inside));
    assert_eq!(included.len(), 5);
}

/// C0c U18 fixture: `root` > (`tpl` [light `a`; contents `frag` > `inner`],
/// `host` [shadow `sr` > `s1`; light `l`]).
struct U18 {
    dom: EcsDom,
    root: Entity,
    tpl: Entity,
    a: Entity,
    frag: Entity,
    inner: Entity,
    host: Entity,
    sr: Entity,
    s1: Entity,
    l: Entity,
}

fn u18_fixture() -> U18 {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = elem(&mut dom, "div");
    let tpl = elem(&mut dom, "template");
    assert!(dom.append_child(root, tpl));
    let a = elem(&mut dom, "a");
    assert!(dom.append_child(tpl, a));
    let frag = dom.attach_template_contents(tpl, dom.node_document_for_new_nodes(doc));
    let inner = elem(&mut dom, "i");
    assert!(dom.append_child(frag, inner));
    let host = elem(&mut dom, "div");
    assert!(dom.append_child(root, host));
    let sr = dom
        .attach_shadow(host, ShadowRootMode::Open)
        .expect("div is a valid shadow host");
    let s1 = elem(&mut dom, "b");
    assert!(dom.append_child(sr, s1));
    let l = elem(&mut dom, "p");
    assert!(dom.append_child(host, l));
    U18 {
        dom,
        root,
        tpl,
        a,
        frag,
        inner,
        host,
        sr,
        s1,
        l,
    }
}

/// C0c U18 (red on the base; D-19): with `Include`, a template's contents
/// come right after the template (DOM §4.5 *adopt* step 3.4 runs the
/// template's adopting steps, HTML §4.12.3 step 2, inside the
/// per-descendant loop), before its light children.
#[test]
fn u18_include_visits_contents_right_after_the_template() {
    let f = u18_fixture();
    assert_eq!(
        uncapped_walk(&f.dom, f.root, TemplateContentsWalk::Include),
        vec![f.root, f.tpl, f.frag, f.inner, f.a, f.host, f.sr, f.s1, f.l]
    );
}

/// U18's control (green on the base; not changed by D-19): the host's
/// shadow tree comes right after the host, before its light children.
#[test]
fn u18_control_shadow_tree_right_after_the_host() {
    let f = u18_fixture();
    let walk = uncapped_walk(&f.dom, f.root, TemplateContentsWalk::Include);
    let pos = |e: Entity| walk.iter().position(|x| *x == e).expect("visited");
    assert_eq!(pos(f.sr), pos(f.host) + 1);
    assert_eq!(pos(f.s1), pos(f.host) + 2);
    assert_eq!(pos(f.l), pos(f.host) + 3);
}

#[test]
fn w4_uncapped_walk_terminates_on_cyclic_links() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    assert!(dom.append_child(root, a));
    assert!(dom.append_child(root, b));
    // Corrupt: a cyclic sibling chain (b → a) and a child link back to an
    // ancestor (a's first child is root).
    dom.topology_fixture(|world| {
        world
            .get::<&mut TreeRelation>(b)
            .expect("relation")
            .set_fixture_next_sibling(Some(a));
    });
    dom.topology_fixture(|world| {
        world
            .get::<&mut TreeRelation>(a)
            .expect("relation")
            .set_fixture_first_child(Some(root));
    });

    let visited = uncapped_walk(&dom, root, TemplateContentsWalk::Include);
    assert_eq!(visited.len(), 3, "each entity is visited once: {visited:?}");
    for e in [root, a, b] {
        assert!(visited.contains(&e));
    }
}

// ---------------------------------------------------------------------------
// for_each_clone_created (RC-2a; plan `docs/plans/2026-11-range-rc2a-clone-created.md` §4.3, §6)
// ---------------------------------------------------------------------------

fn clone_created_walk(dom: &EcsDom, root: Entity, scope: CloneScope) -> Vec<Entity> {
    let mut out = Vec::new();
    dom.for_each_clone_created(root, scope, &mut |e| out.push(e));
    out
}

/// host (light: `a` > `a1`, `b`; shadow: `s1` > `s1a`).
struct CloneFixture {
    dom: EcsDom,
    host: Entity,
    sr: Entity,
    a: Entity,
    a1: Entity,
    b: Entity,
    s1: Entity,
    s1a: Entity,
}

fn clone_fixture() -> CloneFixture {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let a = elem(&mut dom, "p");
    let a1 = elem(&mut dom, "span");
    let b = elem(&mut dom, "p");
    assert!(dom.append_child(host, a));
    assert!(dom.append_child(a, a1));
    assert!(dom.append_child(host, b));
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let s1 = elem(&mut dom, "i");
    let s1a = elem(&mut dom, "b");
    assert!(dom.append_child(sr, s1));
    assert!(dom.append_child(s1, s1a));
    CloneFixture {
        dom,
        host,
        sr,
        a,
        a1,
        b,
        s1,
        s1a,
    }
}

#[test]
fn clone_created_self_only_visits_root_and_shadow_tree_not_light_children() {
    let f = clone_fixture();
    assert_eq!(
        clone_created_walk(&f.dom, f.host, CloneScope::SelfOnly),
        vec![f.host, f.sr, f.s1, f.s1a],
        "root, its ShadowRoot, then the shadow tree; never light children"
    );
}

#[test]
fn clone_created_subtree_is_creation_order_and_matches_capped_walk_on_shallow_tree() {
    let f = clone_fixture();
    let got = clone_created_walk(&f.dom, f.host, CloneScope::Subtree);
    // Creation order: node, light subtrees (step 5), shadow children (step 6.7).
    assert_eq!(got, vec![f.host, f.a, f.a1, f.b, f.s1, f.s1a]);
    let mut capped = Vec::new();
    f.dom
        .for_each_shadow_inclusive_descendant(f.host, &mut |e| capped.push(e));
    assert_eq!(got, capped);
}

#[test]
fn clone_created_self_only_without_shadow_root_visits_root_only() {
    let mut f = clone_fixture();
    let plain = elem(&mut f.dom, "div");
    let child = elem(&mut f.dom, "p");
    assert!(f.dom.append_child(plain, child));
    assert_eq!(
        clone_created_walk(&f.dom, plain, CloneScope::SelfOnly),
        vec![plain]
    );
}

/// Negative control for the removed cap: a chain below `MAX_ANCESTOR_DEPTH`
/// must still be visited (the capped walker stops at the cap).
#[test]
fn clone_created_subtree_reaches_past_max_ancestor_depth() {
    let mut dom = EcsDom::new();
    let deepest = elem(&mut dom, "div");
    let mut root = deepest;
    for _ in 0..(MAX_ANCESTOR_DEPTH + 5) {
        let parent = elem(&mut dom, "div");
        assert!(dom.append_child(parent, root));
        root = parent;
    }
    let visited = clone_created_walk(&dom, root, CloneScope::Subtree);
    assert_eq!(visited.len(), MAX_ANCESTOR_DEPTH + 6, "every chain node");
    assert_eq!(visited.first(), Some(&root));
    assert_eq!(visited.last(), Some(&deepest), "the deepest is visited");
    // The capped walker, by contrast, stops short (the contrast this cell guards).
    let mut capped = 0usize;
    dom.for_each_shadow_inclusive_descendant(root, &mut |_| capped += 1);
    assert!(capped < visited.len());
}

#[test]
fn clone_created_self_only_reaches_past_max_ancestor_depth_in_shadow_tree() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let deepest = elem(&mut dom, "div");
    let mut top = deepest;
    for _ in 0..(MAX_ANCESTOR_DEPTH + 5) {
        let parent = elem(&mut dom, "div");
        assert!(dom.append_child(parent, top));
        top = parent;
    }
    assert!(dom.append_child(sr, top));
    let visited = clone_created_walk(&dom, host, CloneScope::SelfOnly);
    // host, ShadowRoot, then the whole chain.
    assert_eq!(visited.len(), MAX_ANCESTOR_DEPTH + 8);
    assert_eq!(&visited[..3], &[host, sr, top]);
    assert_eq!(visited.last(), Some(&deepest));
}

#[test]
fn element_ends_advance_across_removed_text_and_recycled_ids() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let first = elem(&mut dom, "a");
    let middle = elem(&mut dom, "b");
    let last = elem(&mut dom, "i");
    let left = dom.create_text_ownerless_fixture(" ");
    let right = dom.create_text_ownerless_fixture(" ");
    let mut nodes: Vec<_> = (0..64)
        .map(|_| dom.create_text_ownerless_fixture(" "))
        .collect();
    nodes.extend([first, left, middle, right, last]);
    nodes.extend((0..64).map(|_| dom.create_text_ownerless_fixture(" ")));
    assert!(dom.insert_children_before(parent, &nodes, None));
    let version = dom.inclusive_descendants_version(parent);
    let revision = dom.link_revision;
    {
        let rel = dom.world().get::<&TreeRelation>(parent).unwrap();
        assert_eq!(dom.first_element_child(parent), Some(first));
        assert_eq!(dom.last_element_child(parent), Some(last));
        assert_eq!(rel.element_scan_start::<false>().0, Some(first));
        assert_eq!(rel.element_scan_start::<true>().0, Some(last));
    }
    assert_eq!(version, dom.inclusive_descendants_version(parent));
    assert_eq!(revision, dom.link_revision);

    assert!(dom.destroy_entity(first));
    let recycled = elem(&mut dom, "p");
    assert_eq!(first.id(), recycled.id());
    assert_ne!(first, recycled);
    assert!(dom.remove_child(parent, last));
    {
        let rel = dom.world().get::<&TreeRelation>(parent).unwrap();
        assert_eq!(rel.element_scan_start::<false>().0, Some(left));
        assert_eq!(rel.element_scan_start::<true>().0, Some(right));
    }
    assert!(dom.append_child(recycled, left));
    assert!(dom.remove_child(parent, right));
    assert_eq!(dom.first_element_child(parent), Some(middle));
    assert_eq!(dom.last_element_child(parent), Some(middle));

    assert!(dom.insert_before(parent, last, nodes[0]));
    assert_eq!(dom.first_element_child(parent), Some(last));
    assert!(dom.append_child(parent, last));
    assert_eq!(dom.first_element_child(parent), Some(middle));
    assert_eq!(dom.last_element_child(parent), Some(last));
    assert!(dom.replace_child(parent, recycled, middle));
    assert_eq!(dom.first_element_child(parent), Some(recycled));
}

#[test]
fn element_ends_skip_whitespace_during_repeated_fragment_removal() {
    let mut dom = EcsDom::new();
    let parent = dom.create_document_fragment_ownerless_fixture();
    let mut elements = Vec::new();
    for _ in 0..128 {
        let whitespace = dom.create_text_ownerless_fixture("\n");
        let child = elem(&mut dom, "b");
        assert!(dom.append_child(parent, whitespace));
        assert!(dom.append_child(parent, child));
        elements.push(child);
    }
    for (i, child) in elements.into_iter().enumerate() {
        assert_eq!(dom.first_element_child(parent), Some(child));
        if i >= 64 {
            let rel = dom.world().get::<&TreeRelation>(parent).unwrap();
            assert_eq!(rel.element_scan_start::<false>().0, Some(child));
        }
        assert!(dom.remove_child(parent, child));
    }
    assert_eq!(dom.first_element_child(parent), None);
}

// ---------------------------------------------------------------------------
// children
// ---------------------------------------------------------------------------

/// Each child once, in order, whatever child the last one's sibling link goes back to.
#[test]
fn children_lists_each_child_once() {
    for len in 0..=20 {
        for back in 0..=len {
            let mut dom = EcsDom::new();
            let parent = elem(&mut dom, "ul");
            let children: Vec<_> = (0..len).map(|_| elem(&mut dom, "li")).collect();
            for &child in &children {
                assert!(dom.append_child(parent, child));
            }
            // `back == len`: a well-formed list.
            if let Some(&to) = children.get(back) {
                let last = children[len - 1];
                dom.edit_slot_topology_fixture(last, |w| {
                    w.get::<&mut TreeRelation>(last)
                        .unwrap()
                        .set_fixture_next_sibling(Some(to));
                });
            }
            assert_eq!(dom.children(parent), children, "{len} back to {back}");
        }
    }
}

#[test]
fn children_lists_a_long_list() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "ul");
    let children: Vec<_> = (0..20_000).map(|_| elem(&mut dom, "li")).collect();
    for &child in &children {
        assert!(dom.append_child(parent, child));
    }
    assert_eq!(dom.children(parent), children);
}
