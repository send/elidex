use super::*;
use crate::dom::tree::StructuralStop::*;

fn append(dom: &mut EcsDom, parent: Entity) -> Entity {
    let child = elem(dom, "span");
    assert!(dom.append_child(parent, child));
    child
}

#[test]
fn ordinary_and_selected_fallback_protect_owner_at_first_and_later_edges() {
    for tag in ["div", "slot"] {
        for after_first in [false, true] {
            let mut dom = EcsDom::new();
            let owner = elem(&mut dom, tag);
            assert_eq!(dom.checked_composed_children(owner), (vec![], Ok(())));
            let first = append(&mut dom, owner);
            let tail = append(&mut dom, owner);
            assert_eq!(
                dom.checked_composed_children(owner),
                (vec![first, tail], Ok(()))
            );
            let prior = after_first.then_some(first);
            if after_first {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(first)
                        .unwrap()
                        .set_fixture_next_sibling(Some(owner));
                });
            } else {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(owner)
                        .unwrap()
                        .set_fixture_first_child(Some(owner));
                });
            }
            dom.topology_fixture(|world| {
                let mut rel = world.get::<&mut TreeRelation>(owner).unwrap();
                rel.set_fixture_parent(Some(owner));
                rel.set_fixture_prev_sibling(prior);
            });
            // The already-selected physical branch rejects the forged incoming
            // edge. A fresh slot lookup must first prove its ancestry.
            let physical = (prior.into_iter().collect(), Err(InconsistentLink(owner)));
            assert_eq!(dom.checked_structural_children(owner), physical);
            if tag == "slot" {
                assert_eq!(
                    dom.checked_composed_children(owner),
                    (vec![], Err(Repeated(owner)))
                );
            } else {
                assert_eq!(dom.checked_composed_children(owner), physical);
            }
        }
    }
}

#[test]
fn missing_relations_stop_at_the_first_unverified_entity() {
    for offset in 0..3 {
        let mut dom = EcsDom::new();
        let p = elem(&mut dom, "div");
        let a = append(&mut dom, p);
        let b = append(&mut dom, p);
        append(&mut dom, p); // Keep a healthy tail beyond the missing relation.
        let missing = [p, a, b][offset];
        dom.topology_fixture(|world| world.remove_one::<TreeRelation>(missing).unwrap());
        let prefix = if offset == 2 { vec![a] } else { vec![] };
        assert_eq!(
            dom.checked_composed_children(p),
            (prefix, Err(MissingRelation(missing)))
        );
    }
}

#[test]
fn broken_backlinks_never_admit_the_candidate() {
    for first in [true, false] {
        for parent in [true, false] {
            let mut dom = EcsDom::new();
            let p = elem(&mut dom, "div");
            let a = append(&mut dom, p);
            let b = append(&mut dom, p);
            let c = append(&mut dom, p);
            let candidate = if first { a } else { b };
            dom.topology_fixture(|world| {
                let mut rel = world.get::<&mut TreeRelation>(candidate).unwrap();
                if parent {
                    rel.set_fixture_parent(Some(c));
                } else {
                    rel.set_fixture_prev_sibling(Some(c));
                }
            });
            let prefix = if first { vec![] } else { vec![a] };
            assert_eq!(
                dom.checked_composed_children(p),
                (prefix, Err(InconsistentLink(candidate)))
            );
        }
    }
}

#[test]
fn endpoints_and_repeat_preserve_precise_prefix() {
    for case in 0..5 {
        let mut dom = EcsDom::new();
        let p = elem(&mut dom, "div");
        let a = append(&mut dom, p);
        let b = append(&mut dom, p);
        let c = append(&mut dom, p);
        let expected = match case {
            0 => {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(p)
                        .unwrap()
                        .set_fixture_first_child(None);
                });
                (vec![], InconsistentLink(c))
            }
            1 => {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(p)
                        .unwrap()
                        .set_fixture_last_child(None);
                });
                (vec![], InconsistentLink(a))
            }
            2 => {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(a)
                        .unwrap()
                        .set_fixture_next_sibling(None);
                });
                (vec![a], InconsistentLink(c))
            }
            3 => {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(p)
                        .unwrap()
                        .set_fixture_last_child(Some(a));
                });
                (vec![a], InconsistentLink(b))
            }
            _ => {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(b)
                        .unwrap()
                        .set_fixture_next_sibling(Some(a));
                });
                (vec![a, b], Repeated(a))
            }
        };
        assert_eq!(
            dom.checked_composed_children(p),
            (expected.0, Err(expected.1))
        );
    }
}

#[test]
fn open_and_closed_redirects_keep_light_and_shadow_lists_distinct() {
    for mode in [ShadowRootMode::Open, ShadowRootMode::Closed] {
        let mut dom = EcsDom::new();
        let h = elem(&mut dom, "div");
        let r = dom.attach_shadow(h, mode).unwrap();
        let light = append(&mut dom, h);
        assert_eq!(dom.children(h), vec![light]);
        assert_eq!(dom.checked_composed_children(h), (vec![], Ok(())));
        assert_eq!(dom.checked_shadow_host(r), Ok(Some(h)));
        let a = append(&mut dom, r);
        let b = append(&mut dom, r);
        assert_eq!(dom.checked_composed_children(h), (vec![a, b], Ok(())));
    }
}

#[test]
fn redirect_rejects_either_protected_identity() {
    for use_host in [false, true] {
        for later in [false, true] {
            let mut dom = EcsDom::new();
            let h = elem(&mut dom, "div");
            let r = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
            let a = append(&mut dom, r);
            append(&mut dom, r);
            let target = if use_host { h } else { r };
            if later {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(a)
                        .unwrap()
                        .set_fixture_next_sibling(Some(target));
                });
            } else {
                dom.topology_fixture(|world| {
                    world
                        .get::<&mut TreeRelation>(r)
                        .unwrap()
                        .set_fixture_first_child(Some(target));
                });
            }
            if use_host {
                // Satisfy the incoming edge checks so only requester exclusion rejects H.
                dom.topology_fixture(|world| {
                    let mut incoming = world.get::<&mut TreeRelation>(h).unwrap();
                    incoming.set_fixture_parent(Some(r));
                    incoming.set_fixture_prev_sibling(later.then_some(a));
                });
            }
            assert_eq!(
                dom.checked_composed_children(h),
                (
                    if later { vec![a] } else { vec![] },
                    Err(InconsistentLink(target))
                )
            );
        }
    }
}

#[test]
fn malformed_redirect_rejected_before_descent() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let h = elem(&mut dom, "div");
    let r = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    let other = dom.attach_shadow(p, ShadowRootMode::Open).unwrap();
    assert!(dom.append_child(other, h));
    for (target, public_children, inverse) in [
        (p, vec![], None),
        (h, vec![], None),
        (other, vec![h], Some(p)),
    ] {
        dom.topology_fixture(|world| {
            world
                .get::<&mut ShadowHost>(h)
                .unwrap()
                .set_fixture_shadow_root(target);
        });
        assert_eq!(dom.composed_children(h), public_children);
        assert_eq!(dom.checked_shadow_host(target), Ok(inverse));
        assert_eq!(
            dom.checked_composed_children(h),
            (vec![], Err(InvalidRedirect(target)))
        );
        assert_eq!(dom.checked_shadow_host(r), Err(InvalidRedirect(r)));
    }
    dom.topology_fixture(|world| {
        world
            .get::<&mut ShadowHost>(h)
            .unwrap()
            .set_fixture_shadow_root(r);
    });
    // Reciprocal pointers and forged parent still agree; neither endpoint reaches R.
    dom.topology_fixture(|world| {
        let mut links = world.get::<&mut TreeRelation>(h).unwrap();
        links.set_fixture_first_child(None);
        links.set_fixture_last_child(None);
    });
    assert_eq!(dom.checked_shadow_host(r), Err(InvalidRedirect(r)));
    assert_eq!(
        dom.checked_composed_children(h),
        (vec![], Err(InvalidRedirect(r)))
    );
}

#[test]
fn physically_attached_root_must_name_its_requesting_host() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let other_host = elem(&mut dom, "section");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let child = append(&mut dom, root);
    assert_eq!(dom.checked_composed_children(host), (vec![child], Ok(())));
    dom.topology_fixture(|world| world.get::<&mut ShadowRoot>(root).unwrap().host = other_host);
    assert_eq!(dom.composed_children(host), vec![child]);
    assert_eq!(
        dom.checked_composed_children(host),
        (vec![], Err(InvalidRedirect(root)))
    );
    assert_eq!(dom.checked_shadow_host(root), Err(InvalidRedirect(root)));
}

#[test]
fn absent_and_present_stale_redirects() {
    let mut dom = EcsDom::new();
    let h = elem(&mut dom, "div");
    let light = append(&mut dom, h);
    let r = dom.attach_shadow(h, ShadowRootMode::Open).unwrap();
    dom.destroy_entity(r);
    assert!(dom.world.get::<&ShadowHost>(h).is_err());
    assert_eq!(dom.checked_composed_children(h), (vec![light], Ok(())));
    assert_eq!(dom.composed_children(h), vec![light]);
    let replacement = elem(&mut dom, "div");
    assert_eq!(replacement.id(), r.id());
    assert_ne!(replacement, r);
    dom.topology_fixture(|world| world.insert_one(h, ShadowHost::fixture(r)).unwrap());
    assert_eq!(dom.world.get::<&ShadowHost>(h).unwrap().shadow_root(), r);
    assert_eq!(dom.composed_children(h), vec![light]);
    assert_eq!(
        dom.checked_composed_children(h),
        (vec![], Err(InvalidRedirect(r)))
    );
}

#[test]
fn filtered_internal_node_is_counted_for_order_and_cycle_detection() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let light = append(&mut dom, host);
    // Exercise the physical-list projection, including its internal first entry.
    dom.topology_fixture(|world| world.remove_one::<ShadowHost>(host).unwrap());
    assert_eq!(dom.checked_composed_children(host), (vec![light], Ok(())));
    dom.topology_fixture(|world| {
        world
            .get::<&mut TreeRelation>(root)
            .unwrap()
            .set_fixture_next_sibling(Some(root));
    });
    assert_eq!(
        dom.checked_composed_children(host),
        (vec![], Err(Repeated(root)))
    );
}

// Insert before the first visible child to keep fixture setup linear even when
// DOM insertion computes a sibling index for mutation observers.
fn wide_children(dom: &mut EcsDom, parent: Entity, width: usize) -> Vec<Entity> {
    let mut first = append(dom, parent);
    let mut children = vec![first];
    for _ in 1..width {
        let child = elem(dom, "span");
        assert!(dom.insert_before(parent, child, first));
        children.push(child);
        first = child;
    }
    children.reverse();
    children
}

#[test]
fn wide_lists_have_one_step_per_physical_edge() {
    use crate::dom::tree::STRUCTURAL_EDGE_STEPS;
    for width in [MAX_ANCESTOR_DEPTH + 1, 2 * (MAX_ANCESTOR_DEPTH + 1)] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let lights = wide_children(&mut dom, host, width);
        assert_eq!(dom.children(host), lights);
        let (verified, completion) = dom.checked_composed_children(host);
        assert_eq!(verified, lights);
        assert_eq!(completion, Ok(()));
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let nested = dom.attach_shadow(lights[0], ShadowRootMode::Open).unwrap();
        let first = append(&mut dom, root);
        STRUCTURAL_EDGE_STEPS.with(|count| count.set(0));
        assert_eq!(dom.checked_composed_children(host), (vec![first], Ok(())));
        assert_eq!(STRUCTURAL_EDGE_STEPS.with(std::cell::Cell::get), width + 2);
        // The internal root is hidden even when its host marker is missing.
        let owner = lights[0];
        dom.topology_fixture(|world| world.remove_one::<ShadowHost>(owner).unwrap());
        assert_eq!(dom.get_parent(nested), Some(owner));
        let visible = wide_children(&mut dom, owner, width);
        STRUCTURAL_EDGE_STEPS.with(|count| count.set(0));
        assert_eq!(dom.children(owner), visible);
        assert_eq!(dom.checked_composed_children(owner), (visible, Ok(())));
        assert_eq!(STRUCTURAL_EDGE_STEPS.with(std::cell::Cell::get), width + 1);
    }
}
