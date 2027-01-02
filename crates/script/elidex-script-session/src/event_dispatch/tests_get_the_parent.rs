//! DOM §2.7, §2.9, §4.4, §4.5 and §4.8.
use super::test_support::*;
use super::*;
use crate::engine::ScriptContext;
use crate::session::SessionCore;
use elidex_ecs::ShadowRootMode;

fn tree() -> (EcsDom, ActiveDocument, Entity, Entity, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let window = dom.create_window_root();
    let html = elem(&mut dom, "html");
    let body = elem(&mut dom, "body");
    let target = elem(&mut dom, "p");
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    assert!(dom.append_child(body, target));
    (
        dom,
        ActiveDocument {
            document: doc,
            window,
        },
        html,
        body,
        target,
    )
}

#[test]
fn only_the_active_document_has_a_window_parent_except_for_load() {
    let (mut dom, a, _, _, t) = tree();
    let other = dom.create_document_node();
    let e = DispatchEvent::new("click", t);
    assert_eq!(get_the_parent(&dom, a.window, &e, Some(a)), None);
    assert_eq!(
        get_the_parent(&dom, a.document, &e, Some(a)),
        Some(a.window)
    );
    assert_eq!(
        get_the_parent(&dom, a.document, &DispatchEvent::new("load", t), Some(a)),
        None
    );
    assert_eq!(get_the_parent(&dom, a.document, &e, None), None);
    assert_eq!(get_the_parent(&dom, other, &e, Some(a)), None);
}

#[test]
fn path_includes_the_window_at_the_root() {
    let (dom, a, html, body, t) = tree();
    let e = DispatchEvent::new("click", t);
    let path = invocation_targets(&dom, &e, Some(a));
    assert_eq!(path, [a.window, a.document, html, body, t]);
    let items = build_propagation_path(&dom, &e, Some(a), None);
    assert_eq!(
        items
            .iter()
            .filter(|item| item.at_target)
            .map(|item| item.invocation)
            .collect::<Vec<_>>(),
        [t]
    );
}

#[test]
fn no_active_document_stops_at_document() {
    let (dom, a, html, body, t) = tree();
    assert_eq!(
        invocation_targets(&dom, &DispatchEvent::new("click", t), None),
        [a.document, html, body, t]
    );
}

#[test]
fn shadow_parent_depends_on_composed() {
    let (dom, _, host, sr, t) = setup_shadow_dom(ShadowRootMode::Open);
    assert_eq!(
        get_the_parent(&dom, sr, &DispatchEvent::new("click", t), None),
        None
    );
    assert_eq!(
        get_the_parent(&dom, sr, &DispatchEvent::new_composed("click", t), None),
        Some(host)
    );
}

#[test]
fn shadow_target_retargets_for_window() {
    let (mut dom, _, host, _, t) = setup_shadow_dom(ShadowRootMode::Open);
    let w = dom.create_window_root();
    assert_eq!(retarget(&dom, t, w), host);
}

#[test]
fn window_listeners_surround_the_target() {
    let (mut dom, a, _, _, t) = tree();
    add_listener(&mut dom, a.window, "click", true);
    add_listener(&mut dom, t, "click", false);
    add_listener(&mut dom, a.window, "click", false);
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, a.document);
    let mut engine = RecordingEngine::default();
    let mut event = DispatchEvent::new("click", t);
    let _ = script_dispatch_event_core(&mut engine, &mut event, &mut ctx, Some(a));
    let phases: Vec<_> = engine.calls.iter().map(|c| (c.1, c.2)).collect();
    assert_eq!(
        phases,
        [
            (a.window, EventPhase::Capturing),
            (t, EventPhase::AtTarget),
            (a.window, EventPhase::Bubbling)
        ]
    );
}

#[test]
fn depth_cap_still_excludes_unreached_window() {
    let (mut dom, a, _, _, parent) = tree();
    let t = elem(&mut dom, "i");
    let mut chain = t;
    for _ in 4..MAX_ANCESTOR_DEPTH + 2 {
        let next = elem(&mut dom, "i");
        assert!(dom.append_child(next, chain));
        chain = next;
    }
    assert!(dom.append_child(parent, chain));
    let path = invocation_targets(&dom, &DispatchEvent::new("click", t), Some(a));
    assert_eq!(path.len(), MAX_ANCESTOR_DEPTH + 1);
    assert!(!path.contains(&a.window));
}

#[test]
fn shadow_root_precedes_the_tree_parent_rule() {
    let (dom, _, host, sr, t) = setup_shadow_dom(ShadowRootMode::Open);
    assert_eq!(dom.get_parent(sr), Some(host));
    let event = DispatchEvent::new("click", t);
    assert_eq!(get_the_parent(&dom, sr, &event, None), None);
}

#[test]
fn listener_observes_the_dispatch_plan_path() {
    let (mut dom, a, html, body, t) = tree();
    add_listener(&mut dom, t, "click", false);
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, a.document);
    for (active, want) in [
        (Some(a), vec![t, body, html, a.document, a.window]),
        (None, vec![t, body, html, a.document]),
    ] {
        let mut engine = RecordingEngine::default();
        let mut event = DispatchEvent::new("click", t);
        let _ = script_dispatch_event_core(&mut engine, &mut event, &mut ctx, active);
        assert_eq!(engine.calls[0].4, want);
    }
}

fn overridden(event_type: &str, target: Entity) -> DispatchEvent {
    let mut event = DispatchEvent::new(event_type, target);
    event.legacy_target_override = true;
    event
}

#[test]
fn legacy_target_override_makes_the_document_the_target_of_the_window_item() {
    let (dom, a, _, _, _) = tree();
    let items = build_propagation_path(&dom, &overridden("load", a.window), Some(a), None);
    assert_eq!(
        items,
        [EventPathItem {
            invocation: a.window,
            invocation_in_shadow: false,
            boundary: ClosedBoundary::None,
            at_target: true,
            target: a.document,
            related_target: None,
        }]
    );
}

#[test]
fn legacy_target_override_is_at_target_twice_and_the_routing_target_returns() {
    let (mut dom, a, _, _, _) = tree();
    add_listener(&mut dom, a.window, "load", true);
    add_listener(&mut dom, a.window, "load", false);
    let mut session = SessionCore::new();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, a.document);
    let mut engine = RecordingEngine::default();
    let mut event = overridden("load", a.window);
    let _ = script_dispatch_event_core(&mut engine, &mut event, &mut ctx, Some(a));
    let calls: Vec<_> = engine
        .calls
        .iter()
        .map(|c| (c.1, c.2, c.3, c.4.clone()))
        .collect();
    let call = (a.window, EventPhase::AtTarget, a.document, vec![a.window]);
    assert_eq!(calls, [call.clone(), call]);
    assert_eq!(event.target, a.window);
}

#[test]
fn legacy_target_override_applies_only_to_the_window_of_the_active_document() {
    let (dom, a, _, _, t) = tree();
    let items = |target, active| {
        build_propagation_path(&dom, &overridden("unload", target), active, None)
            .iter()
            .map(|item| (item.invocation, item.target, item.at_target))
            .collect::<Vec<_>>()
    };
    // The Document as the target, as before the first bind.
    assert_eq!(
        items(a.document, Some(a)),
        [
            (a.window, a.document, false),
            (a.document, a.document, true)
        ]
    );
    // An element of that document.
    let element_path = items(t, Some(a));
    assert_eq!(element_path.len(), 5);
    assert!(element_path.iter().all(|&(_, target, _)| target == t));
    // No active document.
    assert_eq!(items(a.window, None), [(a.window, a.window, true)]);
}

#[test]
fn ua_related_other_document_retargets_without_changing_the_window() {
    let (mut dom, active, _, _, target) = tree();
    let other = dom.create_document_node();
    let host = elem(&mut dom, "div");
    assert!(dom.append_child(other, host));
    let root = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
    let child = elem(&mut dom, "span");
    assert!(dom.append_child(root, child));
    let mut event = DispatchEvent::new_composed("mouseover", target);
    event.payload = EventPayload::Mouse(elidex_plugin::MouseEventInit::default());
    for related in [Some(host), Some(child), None] {
        event.related_target = related;
        let path = build_propagation_path(&dom, &event, Some(active), event.related_endpoint());
        assert_eq!(path[0].invocation, active.window);
        assert!(path
            .iter()
            .all(|item| item.related_target == related.map(|_| RelatedEndpoint::Node(host))));
    }
    event.target = host;
    event.related_target = Some(child);
    assert!(
        build_propagation_path(&dom, &event, Some(active), event.related_endpoint()).is_empty()
    );
    event.related_target = Some(host);
    assert_eq!(
        build_propagation_path(&dom, &event, Some(active), event.related_endpoint())[0].invocation,
        other
    );
}
