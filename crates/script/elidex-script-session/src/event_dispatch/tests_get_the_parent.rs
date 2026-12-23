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
fn path_and_plan_include_the_window_at_the_root() {
    let (dom, a, html, body, t) = tree();
    let e = DispatchEvent::new("click", t);
    let path = build_propagation_path(&dom, &e, Some(a));
    assert_eq!(path, [a.window, a.document, html, body, t]);
    let plan = build_dispatch_plan(&dom, &e, Some(a));
    assert_eq!(plan.path, path);
    assert_eq!(plan.capture.first().unwrap().0, a.window);
    assert_eq!(plan.bubble.last().unwrap().0, a.window);
}

#[test]
fn no_active_document_stops_at_document() {
    let (dom, a, html, body, t) = tree();
    assert_eq!(
        build_propagation_path(&dom, &DispatchEvent::new("click", t), None),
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
    let mut e = DispatchEvent::new_composed("click", t);
    apply_retarget(&mut e, w, t, &dom);
    assert_eq!(e.target, host);
    assert_eq!(e.original_target, Some(t));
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
    let path = build_propagation_path(&dom, &DispatchEvent::new("click", t), Some(a));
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
        (Some(a), vec![a.window, a.document, html, body, t]),
        (None, vec![a.document, html, body, t]),
    ] {
        let mut engine = RecordingEngine::default();
        let mut event = DispatchEvent::new("click", t);
        let _ = script_dispatch_event_core(&mut engine, &mut event, &mut ctx, active);
        assert_eq!(engine.calls[0].4, want);
    }
}
