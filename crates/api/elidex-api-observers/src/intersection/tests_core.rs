use super::*;
use elidex_ecs::{Attributes, EcsDom};

fn elem(dom: &mut EcsDom, tag: &str) -> Entity {
    dom.create_element_ownerless_fixture(tag, Attributes::default())
}

#[test]
fn intersection_ratio_fully_visible() {
    let ratio = compute_intersection_ratio(
        Rect::new(10.0, 10.0, 100.0, 100.0), // target
        Rect::new(0.0, 0.0, 1024.0, 768.0),  // viewport
    );
    assert!((ratio - 1.0).abs() < 0.001);
}

#[test]
fn intersection_ratio_half_visible() {
    let ratio = compute_intersection_ratio(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Rect::new(50.0, 0.0, 1000.0, 1000.0), // viewport starts at x=50
    );
    assert!((ratio - 0.5).abs() < 0.001);
}

#[test]
fn intersection_ratio_not_visible() {
    let ratio = compute_intersection_ratio(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Rect::new(200.0, 200.0, 100.0, 100.0),
    );
    assert!((ratio - 0.0).abs() < 0.001);
}

#[test]
fn edge_adjacent_target_reports_is_intersecting() {
    // Intersection Observer §3.2.10 steps 11–12 count edge adjacency as
    // intersecting. This positive-area target has zero overlap area and ratio.
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");
    let mut reg = IntersectionObserverRegistry::new();
    let id = reg.register(IntersectionObserverInit::default()).unwrap();
    reg.observe(&mut dom, id, el);

    // Target right edge at x=100; root left edge at x=100 → 0-width overlap.
    let target = Rect::new(0.0, 0.0, 100.0, 50.0);
    let root = Rect::new(100.0, 0.0, 100.0, 50.0);
    let observations = reg.gather_observations(&mut dom, &|_, _| Some(target), root);

    assert_eq!(observations.len(), 1);
    let entry = &observations[0].1[0];
    assert!(
        entry.is_intersecting,
        "edge-adjacent target must report isIntersecting=true"
    );
    assert!(
        (entry.intersection_ratio - 0.0).abs() < 0.001,
        "edge-adjacent target ratio = 0 (zero-area overlap / positive-area target)"
    );
}

#[test]
fn zero_area_target_inside_root_reports_ratio_one() {
    // Intersection Observer §3.2.10 step 12 gives an intersecting zero-area target a ratio of one.
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");
    let mut reg = IntersectionObserverRegistry::new();
    let id = reg.register(IntersectionObserverInit::default()).unwrap();
    reg.observe(&mut dom, id, el);

    let target = Rect::new(50.0, 25.0, 0.0, 0.0); // zero-area point inside root
    let root = Rect::new(0.0, 0.0, 100.0, 50.0);
    let observations = reg.gather_observations(&mut dom, &|_, _| Some(target), root);

    assert_eq!(observations.len(), 1);
    let entry = &observations[0].1[0];
    assert!(
        entry.is_intersecting,
        "zero-area target inside root intersects"
    );
    assert!(
        (entry.intersection_ratio - 1.0).abs() < 0.001,
        "zero-area target inside root: ratio = 1.0 per spec"
    );
}

#[test]
fn zero_area_target_outside_root_reports_ratio_zero() {
    // Intersection Observer §3.2.10 step 12 gives a nonintersecting zero-area target a ratio of zero.
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");
    let mut reg = IntersectionObserverRegistry::new();
    let id = reg.register(IntersectionObserverInit::default()).unwrap();
    reg.observe(&mut dom, id, el);

    let target = Rect::new(200.0, 200.0, 0.0, 0.0); // zero-area point outside root
    let root = Rect::new(0.0, 0.0, 100.0, 50.0);
    let observations = reg.gather_observations(&mut dom, &|_, _| Some(target), root);

    // The first update always gives an entry. A disjoint zero-area target
    // reports `isIntersecting = false` in it.
    assert_eq!(observations.len(), 1);
    assert!(
        observations
            .iter()
            .all(|(_, entries)| entries.iter().all(|e| !e.is_intersecting)),
        "zero-area target outside root must not report intersecting"
    );
}

#[test]
fn apply_root_margin_clamps_oversized_negative_margin_to_empty() {
    // Intersection Observer §2.2 offsets the edges inward for negative margins.
    // The geometry helper clamps the resulting size at zero.
    let root = Rect::new(0.0, 0.0, 50.0, 50.0);
    let neg = MarginComponent::Px(-100.0);
    let margin = [neg, neg, neg, neg]; // top/right/bottom/left = -100px
    let out = apply_root_margin(root, &margin);
    assert_eq!(
        out.size.width, 0.0,
        "oversized negative rootMargin must clamp width to 0"
    );
    assert_eq!(
        out.size.height, 0.0,
        "oversized negative rootMargin must clamp height to 0"
    );
}

#[test]
fn clear_root_entities_scrubs_explicit_roots_only() {
    // Vm::unbind hook: retained `IntersectionObserverInit.root: Entity`
    // would alias an unrelated entity in the rebound DOM (worlds share
    // index space).  `clear_root_entities` reverts those to `None`
    // (implicit viewport) without touching the rest of the config.
    // (No bind reaches another DOM since `WorldBinding`; child C3 of
    // `#11-unbind-clears-held-object-state` removes this clear.)
    let mut dom = EcsDom::new();
    let explicit_root = elem(&mut dom, "div");

    let mut reg = IntersectionObserverRegistry::new();
    let explicit_id = reg
        .register(IntersectionObserverInit {
            root: Some(explicit_root),
            threshold: vec![0.5],
            ..Default::default()
        })
        .unwrap();
    let implicit_id = reg
        .register(IntersectionObserverInit {
            root: None,
            threshold: vec![0.5],
            ..Default::default()
        })
        .unwrap();

    reg.clear_root_entities();

    assert_eq!(
        reg.observers.get(&explicit_id).unwrap().init.root,
        None,
        "explicit root scrubbed to None"
    );
    assert_eq!(
        reg.observers.get(&implicit_id).unwrap().init.root,
        None,
        "implicit-None preserved"
    );
    // Threshold (non-Entity config) is left untouched.
    assert_eq!(
        reg.observers.get(&explicit_id).unwrap().init.threshold,
        vec![0.5]
    );
}

#[test]
fn threshold_index_is_the_first_threshold_above_the_ratio() {
    // Intersection Observer §3.2.10 step 13.
    let index = |ratio, thresholds: &[f64]| Crossing::new(ratio, true, thresholds).threshold_index;
    assert_eq!(index(0.0, &[0.0]), 1);
    assert_eq!(index(0.5, &[0.0]), 1);
    assert_eq!(index(0.4, &[0.5]), 0);
    assert_eq!(index(0.5, &[0.5]), 1);
    assert_eq!(index(0.6, &[0.0, 0.5, 1.0]), 2);
    assert_eq!(index(1.0, &[0.0, 0.5, 1.0]), 3);
}

/// One target under one observer. Each call of `update` puts the target at a
/// place and gives the `(ratio, isIntersecting)` of each entry.
struct OneTarget {
    dom: EcsDom,
    reg: IntersectionObserverRegistry,
}

impl OneTarget {
    fn new(threshold: Vec<f64>) -> Self {
        let mut dom = EcsDom::new();
        let el = elem(&mut dom, "div");
        let mut reg = IntersectionObserverRegistry::new();
        let id = reg
            .register(IntersectionObserverInit {
                threshold,
                ..Default::default()
            })
            .expect("the default rootMargin is valid");
        reg.observe(&mut dom, id, el);
        Self { dom, reg }
    }

    fn update(&mut self, target: Option<Rect>) -> Vec<(f64, bool)> {
        let root = Rect::new(0.0, 0.0, 100.0, 100.0);
        self.reg
            .gather_observations(&mut self.dom, &|_, _| target, root)
            .into_iter()
            .flat_map(|(_, entries)| entries)
            .map(|e| (e.intersection_ratio, e.is_intersecting))
            .collect()
    }
}

#[test]
fn first_update_queues_an_entry_below_every_threshold() {
    let apart = Some(Rect::new(200.0, 0.0, 10.0, 10.0));
    let mut one = OneTarget::new(vec![0.5]);
    assert_eq!(one.update(apart), [(0.0, false)]);
    assert!(one.update(apart).is_empty());

    let mut boxless = OneTarget::new(vec![0.5]);
    assert_eq!(boxless.update(None).len(), 1);
    assert!(boxless.update(None).is_empty());
}

#[test]
fn change_of_is_intersecting_queues_an_entry_at_the_same_ratio() {
    // Both places have the ratio 0. Edge contact counts as intersecting (§3.2.10 step 11).
    let apart = Some(Rect::new(200.0, 0.0, 10.0, 10.0));
    let touching = Some(Rect::new(100.0, 0.0, 10.0, 10.0));
    let mut one = OneTarget::new(vec![0.0]);
    assert_eq!(one.update(apart), [(0.0, false)]);
    assert_eq!(one.update(touching), [(0.0, true)]);
    assert!(one.update(touching).is_empty());
    assert_eq!(one.update(apart), [(0.0, false)]);
}

#[test]
fn change_of_ratio_between_the_same_thresholds_queues_nothing() {
    let shown = |width: f32| Some(Rect::new(100.0 - width, 0.0, 10.0, 10.0));
    let mut one = OneTarget::new(vec![0.0, 0.5]);
    assert_eq!(one.update(shown(1.0)).len(), 1);
    assert!(one.update(shown(2.0)).is_empty());
    assert_eq!(one.update(shown(6.0)).len(), 1);
}

#[test]
fn register_sorts_the_thresholds() {
    let shown = |width: f32| Some(Rect::new(100.0 - width, 0.0, 10.0, 10.0));
    let mut one = OneTarget::new(vec![0.8, 0.2]);
    assert_eq!(one.update(shown(1.0)).len(), 1);
    assert_eq!(one.update(shown(3.0)).len(), 1, "0.2 is crossed");
    assert!(one.update(shown(5.0)).is_empty());
    assert_eq!(one.update(shown(9.0)).len(), 1, "0.8 is crossed");
}

#[test]
fn a_repeated_threshold_changes_no_notification() {
    let notified = |threshold: Vec<f64>| {
        let mut one = OneTarget::new(threshold);
        [0.0, 1.0, 5.0, 6.0, 4.0, 0.0].map(|width: f32| {
            one.update(Some(Rect::new(100.0 - width, 0.0, 10.0, 10.0)))
                .len()
        })
    };
    assert_eq!(notified(vec![0.0, 0.5]), [1, 0, 1, 0, 1, 0]);
    assert_eq!(
        notified(vec![0.5, 0.0, 0.5]),
        notified(vec![0.0, 0.5]),
        "a repeated threshold"
    );
}

#[test]
fn gather_initial_observation() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");

    let init = IntersectionObserverInit {
        threshold: vec![0.0],
        ..Default::default()
    };
    let mut reg = IntersectionObserverRegistry::new();
    let id = reg.register(init).expect("test init has valid rootMargin");
    reg.observe(&mut dom, id, el);

    let viewport = Rect::new(0.0, 0.0, 1024.0, 768.0);
    // Element fully inside viewport.
    let observations = reg.gather_observations(
        &mut dom,
        &|_, e| {
            if e == el {
                Some(Rect::new(10.0, 10.0, 100.0, 100.0))
            } else {
                None
            }
        },
        viewport,
    );
    // The first update always gives an entry.
    assert_eq!(observations.len(), 1);
    assert!(observations[0].1[0].is_intersecting);
}

#[test]
fn no_crossing_no_observation() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");

    let init = IntersectionObserverInit {
        threshold: vec![0.5],
        ..Default::default()
    };
    let mut reg = IntersectionObserverRegistry::new();
    let id = reg.register(init).expect("test init has valid rootMargin");
    reg.observe(&mut dom, id, el);

    let viewport = Rect::new(0.0, 0.0, 1024.0, 768.0);

    // First: fully visible, ratio 1.0, index 1.
    reg.gather_observations(
        &mut dom,
        &|_, _| Some(Rect::new(10.0, 10.0, 100.0, 100.0)),
        viewport,
    );

    // Still fully visible: the same index.
    let observations = reg.gather_observations(
        &mut dom,
        &|_, _| Some(Rect::new(20.0, 20.0, 100.0, 100.0)),
        viewport,
    );
    assert!(observations.is_empty());
}

#[test]
fn despawn_clears_observation() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");

    let init = IntersectionObserverInit::default();
    let mut reg = IntersectionObserverRegistry::new();
    let id = reg.register(init).expect("test init has valid rootMargin");
    reg.observe(&mut dom, id, el);

    let viewport = Rect::new(0.0, 0.0, 1024.0, 768.0);
    reg.gather_observations(
        &mut dom,
        &|_, _| Some(Rect::new(10.0, 10.0, 100.0, 100.0)),
        viewport,
    );

    let _ = dom.destroy_entity(el);
    let observations = reg.gather_observations(
        &mut dom,
        &|_, _| Some(Rect::new(10.0, 10.0, 100.0, 100.0)),
        viewport,
    );
    assert!(observations.is_empty());
}

#[test]
fn observe_unregistered_id_is_noop() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");

    let mut reg = IntersectionObserverRegistry::new();
    // `ghost` has no init config (never register()'d) — observe must not
    // attach a component that gather would scan but never deliver.
    let ghost = IntersectionObserverId::from_raw(999);
    reg.observe(&mut dom, ghost, el);
    assert!(
        dom.world().get::<&IntersectionObservedBy>(el).is_err(),
        "observe on an unregistered id must not attach a component"
    );
}

#[test]
fn box_less_target_delivers_initial_observation() {
    // A target without a box gets the entry of the first update.
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");

    let mut reg = IntersectionObserverRegistry::new();
    let id = reg
        .register(IntersectionObserverInit {
            threshold: vec![0.0],
            ..Default::default()
        })
        .expect("test init has valid rootMargin");
    reg.observe(&mut dom, id, el);

    let viewport = Rect::new(0.0, 0.0, 1024.0, 768.0);
    let first = reg.gather_observations(&mut dom, &|_, _| None, viewport);
    assert_eq!(first.len(), 1, "box-less target must deliver once");
    let entry = &first[0].1[0];
    assert!(!entry.is_intersecting);
    assert_eq!(entry.intersection_ratio, 0.0);
    assert_eq!(entry.bounding_client_rect, Rect::default());
    assert_eq!(entry.intersection_rect, Rect::default());

    // Still box-less → no second delivery (nothing changed).
    let second = reg.gather_observations(&mut dom, &|_, _| None, viewport);
    assert!(second.is_empty(), "no re-delivery while still box-less");
}

#[test]
fn root_margin_expands_root_bounds() {
    // A target just outside the viewport becomes intersecting once a
    // positive rootMargin expands the root bounds to reach it.
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");

    let mut reg = IntersectionObserverRegistry::new();
    let id = reg
        .register(IntersectionObserverInit {
            root_margin: "100px".to_string(),
            threshold: vec![0.0],
            ..Default::default()
        })
        .expect("test init has valid rootMargin");
    reg.observe(&mut dom, id, el);

    let viewport = Rect::new(0.0, 0.0, 1000.0, 1000.0);
    // Target at y=1050 (50px below viewport bottom) — only reachable with
    // the 100px bottom margin.
    let obs = reg.gather_observations(
        &mut dom,
        &|_, _| Some(Rect::new(10.0, 1050.0, 100.0, 100.0)),
        viewport,
    );
    assert_eq!(obs.len(), 1);
    let entry = &obs[0].1[0];
    assert!(entry.is_intersecting, "rootMargin should pull target in");
    let rb = entry.root_bounds.expect("same-origin reports rootBounds");
    assert_eq!(rb.origin.y, -100.0, "top edge expanded by 100px");
    assert_eq!(rb.size.height, 1200.0, "height grown by top+bottom margin");
}

#[test]
fn parse_root_margin_shorthand() {
    // 2-value: vertical | horizontal.
    let m = parse_root_margin("10px 20%").expect("valid shorthand");
    let root = Rect::new(0.0, 0.0, 200.0, 100.0);
    let expanded = apply_root_margin(root, &m);
    // top/bottom = 10px, left/right = 20% of width(200) = 40px.
    assert_eq!(expanded.origin.x, -40.0);
    assert_eq!(expanded.origin.y, -10.0);
    assert_eq!(expanded.size.width, 200.0 + 80.0);
    assert_eq!(expanded.size.height, 100.0 + 20.0);
}

#[test]
fn parse_root_margin_rejects_invalid_units() {
    // Intersection Observer §2.2 rejects relative lengths, bare numbers and
    // more than four components. The constructor reports SyntaxError (§3.2.1).
    for bad in [
        "10em",                 // unsupported unit
        "10vh 5px",             // mixed: second token ok, first fails
        "10",                   // bare number, no unit
        "NaNpx",                // non-finite
        "10px 5%  3px 2px 1px", // 5-component shorthand
    ] {
        assert!(
            parse_root_margin(bad).is_err(),
            "expected SyntaxError for rootMargin '{bad}'"
        );
    }
    // Valid examples still parse.
    for good in ["", "10px", "10px 20%", "0% 0% 0% 0%", "-10px"] {
        assert!(
            parse_root_margin(good).is_ok(),
            "expected '{good}' to parse"
        );
    }
}

#[test]
fn register_rejects_invalid_root_margin() {
    let mut reg = IntersectionObserverRegistry::new();
    let err = reg
        .register(IntersectionObserverInit {
            root_margin: "10em".to_string(),
            threshold: vec![0.0],
            ..Default::default()
        })
        .expect_err("invalid unit must surface as a SyntaxError");
    assert!(err.to_string().contains("10em"));
}

#[test]
fn gather_observations_is_id_sorted() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");

    let mut reg = IntersectionObserverRegistry::new();
    for _ in 0..4 {
        let id = reg
            .register(IntersectionObserverInit {
                threshold: vec![0.0],
                ..Default::default()
            })
            .expect("test init has valid rootMargin");
        reg.observe(&mut dom, id, el);
    }

    let viewport = Rect::new(0.0, 0.0, 1024.0, 768.0);
    let result = reg.gather_observations(
        &mut dom,
        &|_, _| Some(Rect::new(10.0, 10.0, 100.0, 100.0)),
        viewport,
    );
    let got: Vec<u64> = result.iter().map(|(id, _)| id.raw()).collect();
    let mut sorted = got.clone();
    sorted.sort_unstable();
    assert_eq!(got.len(), 4);
    assert_eq!(got, sorted, "gather must deliver in id-sorted order");
}
