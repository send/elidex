//! Range boundary positions (WHATWG DOM §5.2 and §5.6).

use super::{
    make_range_only_test_dispatcher, node_length, static_range_is_valid, LiveRangeRegistry, Range,
};
use elidex_ecs::{Attributes, EcsDom, Entity, ShadowRootMode, MAX_ANCESTOR_DEPTH};

// W7b. Live insertions can move a valid range beyond the traversal budget.
fn shifted_tail() -> (EcsDom, Range, Entity) {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let mut children: Vec<_> = (0..9999)
        .map(|_| dom.create_text_ownerless_fixture("x"))
        .collect();
    let z = dom.create_text_ownerless_fixture("Z");
    children.push(z);
    assert!(dom.insert_children_before(p, &children, None));
    let (mut registry, bridge) = LiveRangeRegistry::new_pair();
    dom.set_mutation_dispatcher(make_range_only_test_dispatcher(bridge));
    let mut range = Range::new(p);
    range.set_start(p, 9999);
    range.set_end(p, 10000);
    let id = registry.register(range);
    let x = dom.create_text_ownerless_fixture("x");
    let y = dom.create_text_ownerless_fixture("y");
    assert!(dom.insert_before(p, x, children[0]));
    assert!(dom.insert_before(p, y, x));
    let offsets = registry.with_range(id, &dom, |r, _| (r.start_offset, r.end_offset));
    assert_eq!(offsets, Some((10001, 10002)));
    (dom, registry.unregister(id).unwrap(), z)
}

#[test]
fn tidx_f1_w7b_string() {
    let (dom, range, _) = shifted_tail();
    assert_eq!(range.to_string(&dom), "Z");
}

#[test]
fn tidx_f1_w7b_delete() {
    let (mut dom, range, z) = shifted_tail();
    let records = crate::range::registered(&mut dom, range).delete_contents(&mut dom);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].removed_nodes, vec![z]);
}

#[test]
fn tidx_f1_w7b_extract() {
    let (mut dom, range, z) = shifted_tail();
    let fragment = crate::range::registered(&mut dom, range)
        .extract_contents(&mut dom, &mut Vec::new())
        .unwrap();
    assert_eq!(dom.child_list_uncapped(fragment), vec![z]);
}

fn span(start: Entity, from: usize, end: Entity, to: usize) -> Range {
    let mut r = Range::new(start);
    r.set_start(start, from);
    r.set_end(end, to);
    r
}

fn points(r: &Range) -> (Entity, usize, Entity, usize) {
    (
        r.start_container,
        r.start_offset,
        r.end_container,
        r.end_offset,
    )
}

struct Host {
    dom: EcsDom,
    body: Entity,
    h: Entity,
    sr: Entity,
    a: Entity,
    b: Entity,
    ta: Entity,
    tb: Entity,
}

fn host(slot: usize) -> Host {
    let mut dom = EcsDom::new();
    let [body, h, a, b] = ["body", "div", "a", "b"]
        .map(|tag| dom.create_element_ownerless_fixture(tag, Attributes::default()));
    let [pre, post, ta, tb] =
        ["pre", "post", "A", "B"].map(|s| dom.create_text_ownerless_fixture(s));
    assert!(dom.insert_children_before(body, &[pre, h, post], None));
    assert!(dom.append_child(a, ta));
    assert!(dom.append_child(b, tb));
    let children = [a, b];
    for &child in &children[..slot] {
        assert!(dom.append_child(h, child));
    }
    let sr = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    for &child in &children[slot..] {
        assert!(dom.append_child(h, child));
    }
    Host {
        dom,
        body,
        h,
        sr,
        a,
        b,
        ta,
        tb,
    }
}

macro_rules! shapes {
    ($name:ident, $pattern:pat, $check:block) => {
        mod $name {
            use super::*;
            fn check($pattern: Host) $check
            #[test] fn first(){check(host(0));}
            #[test] fn middle(){check(host(1));}
            #[test] fn last(){check(host(2));}
        }
    };
}

shapes!(h1a, Host { dom, h, a, .. }, {
    let mut r = span(h, 1, h, 1);
    r.collapse(true);
    r.assign_end(a, 0, &dom);
    assert_eq!(points(&r), (a, 0, a, 0));
});
shapes!(h1b, Host { dom, h, b, .. }, {
    let mut r = span(h, 2, h, 2);
    r.collapse(true);
    r.assign_end(b, 0, &dom);
    assert_eq!(points(&r), (b, 0, b, 0));
});
shapes!(h2, Host { dom, h, b, .. }, {
    let mut r = span(h, 0, h, 2);
    r.assign_start(b, 0, &dom);
    assert_eq!(points(&r), (b, 0, h, 2));
});
shapes!(h3, Host { dom, h, a, b, .. }, {
    let orders = [(1, a), (2, b)].map(|(offset, child)| {
        let x = span(h, offset, h, offset);
        let y = span(child, 0, child, 0);
        (
            x.compare_boundary_points(0, &y, &dom).unwrap(),
            y.compare_boundary_points(0, &x, &dom).unwrap(),
        )
    });
    assert_eq!(orders, [(1, -1), (1, -1)]);
});
shapes!(
    h4,
    Host {
        dom,
        h,
        a,
        b,
        tb,
        ..
    },
    {
        let r = span(h, 1, h, 2);
        assert_eq!(
            [a, b, tb].map(|n| r.compare_point(n, 0, &dom)),
            [Ok(-1), Ok(0), Ok(0)]
        );
    }
);
shapes!(h5, Host { dom, h, a, b, .. }, {
    let r = span(h, 1, h, 2);
    assert_eq!(
        [a, b].map(|n| r.is_point_in_range(n, 0, &dom)),
        [Ok(false), Ok(true)]
    );
});
shapes!(
    h6,
    Host {
        dom,
        a,
        b,
        ta,
        tb,
        ..
    },
    {
        assert_eq!(
            [(a, ta), (b, tb)].map(|(n, t)| span(t, 0, t, 1).intersects_node(n, &dom)),
            [true, true]
        );
    }
);
shapes!(h7a, Host{mut dom,h,body,a,b,sr,..}, {
    let records = crate::range::registered(&mut dom,span(h,1,body,2)).delete_contents(&mut dom);
    assert_eq!(dom.child_list_uncapped(h),[a]);
    assert_eq!(dom.get_shadow_root(h),Some(sr));
    assert_eq!(records.len(),1);
    assert_eq!(records[0].target,h);
    assert_eq!(records[0].removed_nodes,[b]);
});
shapes!(h7b, Host{mut dom,h,body,a,b,..}, {
    let records = crate::range::registered(&mut dom,span(h,2,body,2)).delete_contents(&mut dom);
    assert_eq!(dom.child_list_uncapped(h),[a,b]);
    assert!(records.is_empty());
});
shapes!(h8, Host{mut dom,h,body,a,b,..}, {
    let fragment = crate::range::registered(&mut dom,span(h,1,body,2)).extract_contents(&mut dom, &mut Vec::new()).unwrap();
    // Allow the partially contained host's clone to wrap b.
    assert_eq!(dom.find_tree_root(b),fragment);
    assert_ne!(dom.get_parent(b),Some(h));
    assert_eq!(dom.get_parent(a),Some(h));
    assert_ne!(dom.find_tree_root(a),fragment);
});
shapes!(d13, Host{mut dom,h,a,b,..}, {
    let r = span(h,1,h,2);
    assert_eq!(r.compare_point(h,1,&dom),Ok(0));
    assert_eq!(r.is_point_in_range(h,1,&dom),Ok(true));
    let records = crate::range::registered(&mut dom,r).delete_contents(&mut dom);
    assert_eq!(records.len(),1);
    assert_eq!(records[0].removed_nodes,[b]);
    assert_eq!(dom.child_list_uncapped(h),[a]);
});

#[test]
fn static_range_host_boundary_follows_first_light_child() {
    let Host { dom, h, a, .. } = host(0);
    assert!(!static_range_is_valid((h, 1), (a, 0), &dom));
}

#[test]
fn ps_shadow_deletion_stays_in_tree() {
    let Host {
        mut dom,
        h,
        sr,
        a,
        b,
        ..
    } = host(0);
    let [t1, t2] = ["1", "2"].map(|s| dom.create_text_ownerless_fixture(s));
    assert!(dom.insert_children_before(sr, &[t1, t2], None));
    let _ = crate::range::registered(&mut dom, span(t1, 0, sr, 2)).delete_contents(&mut dom);
    assert_eq!(dom.get_parent(t2), None);
    assert_eq!(dom.child_list_uncapped(h), [a, b]);
}

const N: usize = MAX_ANCESTOR_DEPTH + 2;

fn wide_tree(count: usize, shadow: bool) -> (EcsDom, Entity, Entity) {
    let (dom, parent, nodes) = wide_nodes(count, shadow);
    (dom, parent, *nodes.last().unwrap())
}

fn wide_nodes(count: usize, shadow: bool) -> (EcsDom, Entity, Vec<Entity>) {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("div", Attributes::default());
    if shadow {
        dom.attach_shadow(p, ShadowRootMode::Open).unwrap();
    }
    let z = dom.create_text_ownerless_fixture("Z");
    assert!(dom.append_child(p, z));
    // Prepend in one batch, keeping the stored shadow root ahead of it.
    let mut prefix: Vec<_> = (1..count)
        .map(|_| dom.create_text_ownerless_fixture("x"))
        .collect();
    assert!(dom.insert_children_before(p, &prefix, Some(z)));
    prefix.push(z);
    (dom, p, prefix)
}

#[test]
fn index_matches_every_exposed_position() {
    fn check(dom: &EcsDom, parent: Entity, children: &[Entity]) {
        assert_eq!(dom.children(parent), children);
        assert_eq!(node_length(parent, dom), children.len());
        for (position, &child) in children.iter().enumerate() {
            assert_eq!(super::child_index(child, dom), position);
        }
    }

    for slot in 0..=2 {
        let Host {
            dom, h, sr, a, b, ..
        } = host(slot);
        check(&dom, h, &[a, b]);
        assert_eq!(super::child_index(sr, &dom), 0);
    }
    let (dom, p, nodes) = wide_nodes(N, false);
    check(&dom, p, &nodes);
}

#[test]
fn w1_length() {
    let (dom, p, _) = wide_tree(N, false);
    assert_eq!(node_length(p, &dom), N);
}

#[test]
fn w2_points() {
    let (dom, p, _) = wide_tree(N, false);
    let r = Range::new(p);
    assert_eq!(
        (r.is_point_in_range(p, N, &dom), r.compare_point(p, N, &dom)),
        (Ok(false), Ok(1))
    );
}

#[test]
fn w3_contents() {
    let (mut dom, p, _) = wide_tree(N, false);
    let mut live = super::registered(&mut dom, Range::new(p));
    live.select_node_contents(p, &dom).unwrap();
    let r = live.read(&dom).unwrap();
    assert_eq!(points(&r), (p, 0, p, N));
}

#[test]
fn w4_relative_positions() {
    let (mut dom, p, z) = wide_tree(N, false);
    let mut live = super::registered(&mut dom, Range::new(p));
    live.set_start_after(z, &dom).unwrap();
    let r = live.read(&dom).unwrap();
    let start = (r.start_container, r.start_offset);
    live.set_end_before(z, &dom).unwrap();
    let r = live.read(&dom).unwrap();
    let end = (r.end_container, r.end_offset);
    live.select_node(z, &dom).unwrap();
    let r = live.read(&dom).unwrap();
    assert_eq!(
        (start, end, points(&r)),
        ((p, N), (p, N - 1), (p, N - 1, p, N))
    );
}

#[test]
fn w5_intersection() {
    let (dom, p, z) = wide_tree(N, false);
    assert!(span(p, N - 1, p, N).intersects_node(z, &dom));
}

#[test]
fn w6_comparison() {
    let (dom, p, z) = wide_tree(N, false);
    assert_eq!(span(p, N - 1, p, N).compare_point(z, 0, &dom), Ok(0));
}

#[test]
fn w7a_string() {
    let (dom, p, _) = wide_tree(N, false);
    assert_eq!(span(p, N - 1, p, N).to_string(&dom), "Z");
}

#[test]
fn w7a_delete() {
    let (mut dom, p, z) = wide_tree(N, false);
    let records =
        crate::range::registered(&mut dom, span(p, N - 1, p, N)).delete_contents(&mut dom);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].removed_nodes, [z]);
}

#[test]
fn w7a_extract() {
    let (mut dom, p, z) = wide_tree(N, false);
    let f = crate::range::registered(&mut dom, span(p, N - 1, p, N))
        .extract_contents(&mut dom, &mut Vec::new())
        .unwrap();
    assert_eq!(dom.child_list_uncapped(f), [z]);
}

// elidex-defined behavior for invalid raw offsets.
fn empty_span(start: usize, end: usize) {
    let (mut dom, p, children) = wide_nodes(3, false);
    let range = || span(p, start, p, end);
    assert_eq!(range().to_string(&dom), "");
    assert!(crate::range::registered(&mut dom, range())
        .delete_contents(&mut dom)
        .is_empty());
    let count = dom.world().len();
    let result = super::registered(&mut dom, range()).extract_contents(&mut dom, &mut Vec::new());
    if start > end {
        assert_eq!(
            result.unwrap_err().kind,
            elidex_script_session::DomApiErrorKind::InvalidStateError
        );
        assert_eq!(dom.world().len(), count);
    } else {
        assert!(dom.child_list_uncapped(result.unwrap()).is_empty());
    }
    assert_eq!(dom.child_list_uncapped(p), children);
}

#[test]
fn w8_stale() {
    empty_span(5, 7);
}
#[test]
fn w8b_reversed() {
    empty_span(2, 1);
}

fn check_insert(offset: usize) {
    let (mut dom, p, nodes) = wide_nodes(N, false);
    let before = nodes[offset];
    let z = nodes[N - 1];
    let x = dom.create_text_ownerless_fixture("x");
    let mut r = Range::new(p);
    if offset == MAX_ANCESTOR_DEPTH {
        assert!(offset <= node_length(p, &dom));
    }
    r.set_start(p, offset);
    r.collapse(true);
    super::registered(&mut dom, r)
        .insert_node(&mut dom, x)
        .unwrap();
    let children = dom.child_list_uncapped(p);
    assert_eq!(
        (children[offset], children[offset + 1], children[N]),
        (x, before, z)
    );
}

#[test]
fn w9_insert() {
    check_insert(N - 1);
}
#[test]
fn w9b_insert() {
    check_insert(MAX_ANCESTOR_DEPTH);
}

#[test]
fn w10_shadow_and_width() {
    let (mut dom, h, y) = wide_tree(MAX_ANCESTOR_DEPTH, true);
    let mut live = super::registered(&mut dom, Range::new(h));
    live.set_start_after(y, &dom).unwrap();
    let r = live.read(&dom).unwrap();
    assert_eq!(
        (node_length(h, &dom), r.start_container, r.start_offset),
        (MAX_ANCESTOR_DEPTH, h, MAX_ANCESTOR_DEPTH)
    );
}
