use super::test_support::*;
use super::*;
use crate::engine::ScriptContext;
use crate::session::SessionCore;

#[test]
fn propagation_path_single_node() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    let path = invocation_targets(&dom, &DispatchEvent::new_composed("click", e), None);
    assert_eq!(path, vec![e]);
}

#[test]
fn propagation_path_deep() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let child = elem(&mut dom, "p");
    let grandchild = elem(&mut dom, "span");
    let _ = dom.append_child(root, child);
    let _ = dom.append_child(child, grandchild);

    let path = invocation_targets(
        &dom,
        &DispatchEvent::new_composed("click", grandchild),
        None,
    );
    assert_eq!(path, vec![root, child, grandchild]);
}

#[test]
fn propagation_path_detached() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    // Detached node — should just return itself.
    let path = invocation_targets(&dom, &DispatchEvent::new_composed("click", e), None);
    assert_eq!(path, vec![e]);
}

#[test]
fn dispatch_capture_phase() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let target = elem(&mut dom, "span");
    let _ = dom.append_child(root, target);

    let lid = add_listener(&mut dom, root, "click", true);

    let mut event = DispatchEvent::new_composed("click", target);
    let mut invoked = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |id, entity, _ev: &mut DispatchEvent| {
        invoked.push((id, entity));
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    assert_eq!(invoked.len(), 1);
    assert_eq!(invoked[0], (lid, root));
}

#[test]
fn dispatch_bubble_phase() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let target = elem(&mut dom, "span");
    let _ = dom.append_child(root, target);

    let lid = add_listener(&mut dom, root, "click", false);

    let mut event = DispatchEvent::new_composed("click", target);
    let mut invoked = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |id, entity, _ev: &mut DispatchEvent| {
        invoked.push((id, entity));
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    assert_eq!(invoked.len(), 1);
    assert_eq!(invoked[0], (lid, root));
}

#[test]
fn dispatch_no_bubble() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let target = elem(&mut dom, "span");
    let _ = dom.append_child(root, target);

    add_listener(&mut dom, root, "focus", false);

    let mut event = DispatchEvent::new("focus", target);
    event.bubbles = false;

    let mut invoked = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |id, entity, _ev: &mut DispatchEvent| {
        invoked.push((id, entity));
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Bubble listener should NOT fire for non-bubbling event.
    assert!(invoked.is_empty());
}

#[test]
fn dispatch_stop_propagation() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let mid = elem(&mut dom, "p");
    let target = elem(&mut dom, "span");
    let _ = dom.append_child(root, mid);
    let _ = dom.append_child(mid, target);

    add_listener(&mut dom, root, "click", true);
    add_listener(&mut dom, mid, "click", true);

    let mut event = DispatchEvent::new_composed("click", target);
    let mut count = 0;
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |_id, _entity, ev: &mut DispatchEvent| {
        count += 1;
        ev.flags.propagation_stopped = true;
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    assert_eq!(count, 1);
}

#[test]
fn dispatch_stop_immediate_propagation() {
    let mut dom = EcsDom::new();
    let target = elem(&mut dom, "span");

    // Two listeners on target.
    add_listener(&mut dom, target, "click", false);
    add_listener(&mut dom, target, "click", false);

    let mut event = DispatchEvent::new_composed("click", target);
    let mut count = 0;
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, target);
    let mut on_call = |_id, _entity, ev: &mut DispatchEvent| {
        count += 1;
        ev.flags.immediate_propagation_stopped = true;
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Only the first listener should fire.
    assert_eq!(count, 1);
}

#[test]
fn dispatch_prevent_default() {
    let mut dom = EcsDom::new();
    let target = elem(&mut dom, "span");

    add_listener(&mut dom, target, "click", false);

    let mut event = DispatchEvent::new_composed("click", target);
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, target);
    let mut on_call = |_id, _entity, ev: &mut DispatchEvent| {
        ev.flags.default_prevented = true;
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    let prevented = script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    assert!(prevented);
}

#[test]
fn dispatch_at_target_fires_both_capture_and_bubble() {
    let mut dom = EcsDom::new();
    let target = elem(&mut dom, "span");

    let cap_id = add_listener(&mut dom, target, "click", true);
    let bub_id = add_listener(&mut dom, target, "click", false);

    let mut event = DispatchEvent::new_composed("click", target);
    let mut invoked = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, target);
    let mut on_call = |id, _entity, _ev: &mut DispatchEvent| {
        invoked.push(id);
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Both should fire at target.
    assert_eq!(invoked, vec![cap_id, bub_id]);
}

#[test]
fn dispatch_full_lifecycle() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let target = elem(&mut dom, "span");
    let _ = dom.append_child(root, target);

    let cap_id = add_listener(&mut dom, root, "click", true);
    let bub_id = add_listener(&mut dom, root, "click", false);
    let tgt_id = add_listener(&mut dom, target, "click", false);

    let mut event = DispatchEvent::new_composed("click", target);
    let mut phases = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |id, entity, ev: &mut DispatchEvent| {
        phases.push((id, entity, ev.phase));
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Capture on root, at-target on target, bubble on root.
    assert_eq!(phases.len(), 3);
    assert_eq!(phases[0], (cap_id, root, EventPhase::Capturing));
    assert_eq!(phases[1], (tgt_id, target, EventPhase::AtTarget));
    assert_eq!(phases[2], (bub_id, root, EventPhase::Bubbling));
}

// --- Shadow DOM event dispatch tests ---

#[test]
fn shadow_retarget_to_host() {
    let (mut dom, root, host, _sr, shadow_child) =
        setup_shadow_dom(elidex_ecs::ShadowRootMode::Open);

    add_listener(&mut dom, root, "click", false);

    let mut event = DispatchEvent::new_composed("click", shadow_child);
    let mut seen_targets = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |_id, _entity, ev: &mut DispatchEvent| {
        seen_targets.push(ev.target);
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Root listener should see the host as target (retargeted).
    assert!(!seen_targets.is_empty());
    assert_eq!(seen_targets[0], host);
}

#[test]
#[allow(unused_must_use)] // Test setup calls dom.append_child() etc. without checking return values
fn slotted_element_not_retargeted() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let host = elem(&mut dom, "div");
    dom.append_child(root, host);

    let light = elem(&mut dom, "span");
    dom.append_child(host, light);

    let sr = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let slot = elem(&mut dom, "slot");
    dom.append_child(sr, slot);

    assert_eq!(dom.assigned_nodes(slot, false), vec![light]);

    add_listener(&mut dom, root, "click", false);

    let mut event = DispatchEvent::new_composed("click", light);
    let mut seen_targets = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |_id, _entity, ev: &mut DispatchEvent| {
        seen_targets.push(ev.target);
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Slotted elements are not retargeted — target should be light.
    assert!(!seen_targets.is_empty());
    assert_eq!(seen_targets[0], light);
}

#[test]
fn non_composed_stops_at_shadow_boundary() {
    let (mut dom, root, _host, _sr, shadow_child) =
        setup_shadow_dom(elidex_ecs::ShadowRootMode::Open);

    add_listener(&mut dom, root, "click", false);

    let mut event = DispatchEvent::new("click", shadow_child);
    // composed defaults to false for custom events.

    let mut count = 0;
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |_id, _entity, _ev: &mut DispatchEvent| {
        count += 1;
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Non-composed event should not reach root listener.
    assert_eq!(count, 0);
}

#[test]
#[allow(unused_must_use)] // Test setup calls dom.append_child() etc. without checking return values
fn nested_shadow_dom_retarget() {
    // Nested shadow: root > host1 > [shadow1] > host2 > [shadow2] > target
    // Listener on root should see host1 as target (retarget through both boundaries).
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let host1 = elem(&mut dom, "div");
    dom.append_child(root, host1);

    let sr1 = dom
        .attach_shadow(host1, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let host2 = elem(&mut dom, "div");
    dom.append_child(sr1, host2);

    let sr2 = dom
        .attach_shadow(host2, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let deep_target = elem(&mut dom, "span");
    dom.append_child(sr2, deep_target);

    add_listener(&mut dom, root, "click", false);
    add_listener(&mut dom, host2, "click", false);

    let mut event = DispatchEvent::new_composed("click", deep_target);
    let mut seen: Vec<(Entity, Entity)> = Vec::new(); // (listener_entity, seen_target)
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |_id, entity, ev: &mut DispatchEvent| {
        seen.push((entity, ev.target));
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // host2 listener (inside shadow1) sees host2 as target (retargeted from shadow2).
    let host2_entry = seen.iter().find(|(e, _)| *e == host2);
    assert!(host2_entry.is_some());
    assert_eq!(host2_entry.unwrap().1, host2);

    // root listener (outside all shadows) sees host1 as target (retargeted through both).
    let root_entry = seen.iter().find(|(e, _)| *e == root);
    assert!(root_entry.is_some());
    assert_eq!(root_entry.unwrap().1, host1);
}

#[test]
#[allow(unused_must_use)] // Test setup calls dom.append_child() etc. without checking return values
fn composed_path_populated() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let child = elem(&mut dom, "p");
    let target = elem(&mut dom, "span");
    dom.append_child(root, child);
    dom.append_child(child, target);

    add_listener(&mut dom, target, "click", false);

    let mut event = DispatchEvent::new_composed("click", target);
    let mut seen_path = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |_id, _entity, ev: &mut DispatchEvent| {
        seen_path = ev.composed_path.iter().map(|item| item.0).collect();
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    assert_eq!(seen_path, vec![target, child, root]);
}

#[test]
fn composed_path_non_composed_stops_at_shadow() {
    let (mut dom, root, host, sr, shadow_child) =
        setup_shadow_dom(elidex_ecs::ShadowRootMode::Open);

    add_listener(&mut dom, shadow_child, "custom", false);

    let mut event = DispatchEvent::new("custom", shadow_child);
    event.composed = false;

    let mut seen_path = Vec::new();
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |_id, _entity, ev: &mut DispatchEvent| {
        seen_path = ev.composed_path.iter().map(|item| item.0).collect();
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Non-composed path should stop at shadow root.
    assert!(seen_path.contains(&shadow_child));
    assert!(seen_path.contains(&sr));
    assert!(!seen_path.contains(&host));
    assert!(!seen_path.contains(&root));
}

#[test]
fn composed_event_crosses_shadow_boundary() {
    let (mut dom, root, _host, _sr, shadow_child) =
        setup_shadow_dom(elidex_ecs::ShadowRootMode::Open);

    add_listener(&mut dom, root, "click", false);

    let mut event = DispatchEvent::new_composed("click", shadow_child);
    // composed defaults to true.

    let mut count = 0;
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, root);
    let mut on_call = |_id, _entity, _ev: &mut DispatchEvent| {
        count += 1;
    };
    let mut engine = RecordingEngine::with_callback(&mut on_call);
    script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);

    // Composed event should reach root listener exactly once.
    assert_eq!(count, 1);
}

#[test]
fn custom_event_defaults_composed_false() {
    let target = elem(&mut EcsDom::new(), "div");
    let event = DispatchEvent::new("test", target);
    assert!(
        !event.composed,
        "custom events should default to composed=false"
    );

    let composed = DispatchEvent::new_composed("click", target);
    assert!(composed.composed, "UA events should be composed=true");
}

#[test]
fn cleared_assignment_preserves_existing_event_history_input() {
    let (mut dom, outer, outer_host, shadow, _) =
        setup_shadow_dom(elidex_ecs::ShadowRootMode::Open);
    let host = elem(&mut dom, "section");
    assert!(dom.append_child(shadow, host));
    let sr = dom
        .attach_shadow_with_init(
            host,
            elidex_ecs::ShadowInit {
                slot_assignment: elidex_ecs::SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let slot = elem(&mut dom, "slot");
    let x = elem(&mut dom, "span");
    assert!(dom.append_child(sr, slot));
    assert!(dom.append_child(host, x));
    dom.slot_assign(slot, vec![x]).unwrap();
    dom.slot_assign(slot, vec![]).unwrap();
    assert_eq!(dom.current_assigned_slot(x, false), None);
    let path = build_propagation_path(&dom, &DispatchEvent::new_composed("x", x), None, None);
    assert_eq!(
        path.iter().map(|i| i.invocation).collect::<Vec<_>>(),
        [outer, outer_host, shadow, host, sr, slot, x]
    );
    assert_eq!(path[0].target, outer_host);
    assert_eq!(path[2].target, x);
}

#[test]
fn assigned_text_returns_through_the_host_without_retargeting() {
    use elidex_ecs::ShadowRootMode::{Closed, Open};
    for mode in [Open, Closed] {
        let (mut dom, outer, host, root, button) = setup_shadow_dom(mode);
        let slot = elem(&mut dom, "slot");
        let text = dom.create_text_ownerless_fixture("a");
        assert!(dom.append_child(button, slot));
        assert!(dom.append_child(host, text));
        add_listener(&mut dom, button, "check", false);
        for node in [outer, host, root, slot, text] {
            add_listener(&mut dom, node, "check", false);
        }
        for composed in [false, true] {
            for bubbles in [false, true] {
                let mut event = DispatchEvent::new("check", text);
                event.composed = composed;
                event.bubbles = bubbles;
                assert_eq!(get_the_parent(&dom, text, &event, None), Some(slot));
                let path =
                    build_propagation_path(&dom, &event, None, Some(RelatedEndpoint::Node(button)));
                for item in &path {
                    let inside = [slot, button, root].contains(&item.invocation);
                    assert_eq!(item.invocation_in_shadow, inside);
                    assert_eq!(item.target, text);
                    assert_eq!(item.at_target, item.invocation == text);
                    assert_eq!(
                        item.related_target,
                        Some(RelatedEndpoint::Node(if inside { button } else { host }))
                    );
                }
                assert!(!final_targets(&dom, &path, bubbles).unwrap().clear_targets);
                let mut session = SessionCore::new();
                let mut ctx = ScriptContext::new(&mut session, &mut dom, outer);
                let mut engine = RecordingEngine::default();
                script_dispatch_event_core(&mut engine, &mut event, &mut ctx, None);
                let calls = engine.calls.iter().map(|c| c.1).collect::<Vec<_>>();
                let expected = [text, slot, button, root, host, outer];
                assert_eq!(calls, &expected[..if bubbles { 6 } else { 1 }]);
            }
        }
    }
}

#[test]
fn fallback_and_slot_itself_do_not_enter_by_assignment() {
    let (mut dom, _, host, root, inner) = setup_shadow_dom(elidex_ecs::ShadowRootMode::Closed);
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(slot, inner));
    for (start, expected) in [(inner, vec![root, slot, inner]), (slot, vec![root, slot])] {
        let event = DispatchEvent::new_composed("check", start);
        let path = build_propagation_path(&dom, &event, None, Some(RelatedEndpoint::Node(host)));
        assert_eq!(
            path.iter().map(|item| item.invocation).collect::<Vec<_>>(),
            expected
        );
        assert_eq!(path[0].boundary, ClosedBoundary::Root);
        assert!(path[1..].iter().all(|i| i.boundary == ClosedBoundary::None));
        assert!(final_targets(&dom, &path, true).unwrap().clear_targets);
    }
}

#[test]
fn a_reused_slot_index_does_not_receive_the_event() {
    let (mut dom, outer, host, root, _) = setup_shadow_dom(elidex_ecs::ShadowRootMode::Closed);
    let slot = elem(&mut dom, "slot");
    let light = elem(&mut dom, "span");
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(host, light));
    let event = DispatchEvent::new("check", light);
    add_listener(&mut dom, slot, "check", false);
    assert!(has_listener_on_path(&dom, &event, None));
    assert!(dom.remove_child(host, light));
    assert!(dom.despawn_subtree(slot));
    let other = elem(&mut dom, "slot");
    assert_eq!(other.id(), slot.id());
    assert!(dom.append_child(outer, light));
    add_listener(&mut dom, other, "check", false);
    assert!(!has_listener_on_path(&dom, &event, None));
    assert_eq!(invocation_targets(&dom, &event, None), [outer, light]);
}

#[test]
fn ua_related_focus_probe_stops_at_the_shared_host() {
    let (mut dom, outer, _, root, a) = setup_shadow_dom(elidex_ecs::ShadowRootMode::Closed);
    let b = elem(&mut dom, "button");
    assert!(dom.append_child(root, b));
    add_listener(&mut dom, outer, "focusout", true);
    let mut event = DispatchEvent::new_composed("focusout", a);
    event.payload = EventPayload::Focus;
    event.related_target = Some(b);
    assert!(!has_listener_on_path(&dom, &event, None));
    add_listener(&mut dom, b, "focusout", false);
    assert!(!has_listener_on_path(&dom, &event, None));
    add_listener(&mut dom, root, "focusout", true);
    assert!(has_listener_on_path(&dom, &event, None));
}
