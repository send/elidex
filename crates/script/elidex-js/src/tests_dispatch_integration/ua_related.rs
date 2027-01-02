//! DOM §2.9. UA dispatch freezes both endpoints before invoking listeners.
use super::*;

fn mouse_out(from: Entity, to: Entity) -> DispatchEvent {
    let mut event = DispatchEvent::new_composed("mouseout", from);
    event.payload = EventPayload::Mouse(MouseEventInit::default());
    event.related_target = Some(to);
    event
}

#[test]
fn ua_related_mouse_stays_inside_the_host() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, host));
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Closed)
        .unwrap();
    let [a, b] = ["input", "button"].map(|tag| {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(root, node));
        node
    });
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        for (name, node) in [("a", a), ("b", b), ("host", host)] {
            let wrapper = engine.vm().inner.create_element_wrapper(node);
            engine.vm().set_global(name, JsValue::Object(wrapper));
        }
        engine
            .vm()
            .eval(
                r"
            globalThis.outside = false;
            host.addEventListener('mouseout', () => { globalThis.outside = true; }, true);
            a.addEventListener('mouseout', e => {
                globalThis.saved = e;
                globalThis.inside = e.target === a && e.relatedTarget === b;
            });
        ",
            )
            .unwrap();
        let mut event = mouse_out(a, b);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);
        assert!(!get_bool(engine, "outside"));
        assert!(get_bool(engine, "inside"));
        engine
            .vm()
            .eval("globalThis.cleared = saved.target === null && saved.relatedTarget === null;")
            .unwrap();
        assert!(get_bool(engine, "cleared"));
        assert_eq!(event.target, a);
        assert_eq!(event.related_target, None);
    });
}

#[test]
fn ua_related_mouse_keeps_the_frozen_slot_path() {
    for stop in ["none", "outer", "inner"] {
        let (mut engine, mut session, mut dom, doc) = fresh_unbound();
        let [host, slot, a, b] = ["div", "slot", "span", "button"]
            .map(|tag| dom.create_element_ownerless_fixture(tag, Attributes::default()));
        assert!(dom.append_child(doc, host));
        let root = dom
            .attach_shadow(host, elidex_ecs::ShadowRootMode::Closed)
            .unwrap();
        assert!(dom.append_child(root, slot));
        assert!(dom.append_child(root, b));
        assert!(dom.append_child(host, a));
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
            for (name, node) in [("a", a), ("b", b), ("host", host), ("slotNode", slot)] {
                let wrapper = engine.vm().inner.create_element_wrapper(node);
                engine.vm().set_global(name, JsValue::Object(wrapper));
            }
            let gc = engine
                .vm()
                .inner
                .create_native_function("collectNow", |ctx, _, _| {
                    ctx.vm.collect_garbage();
                    Ok(JsValue::Undefined)
                });
            engine.vm().set_global("collectNow", JsValue::Object(gc));
            engine
                .vm()
                .eval(&format!("globalThis.stopAt = '{stop}';"))
                .unwrap();
            engine.vm().eval(r"
                globalThis.calls = '';
                host.addEventListener('mouseout', e => {
                    globalThis.saved = e;
                    if (e.target === a && e.relatedTarget === host) calls += 'H';
                    b.remove();
                    collectNow();
                    if (stopAt === 'outer') e.stopPropagation();
                }, true);
                slotNode.addEventListener('mouseout', e => {
                    if (e === saved && e.target === a && e.relatedTarget === b && b.parentNode === null) calls += 'S';
                    if (stopAt === 'inner') e.stopPropagation();
                }, true);
                a.addEventListener('mouseout', e => {
                    if (e === saved && e.target === a && e.relatedTarget === host) calls += 'A';
                });
            ").unwrap();
            let mut event = mouse_out(a, b);
            let active = engine.active_document();
            script_dispatch_event(engine, &mut event, ctx, active);
            engine.vm().eval(r"
                globalThis.first = calls.startsWith('H');
                globalThis.sequence = calls === (stopAt === 'outer' ? 'H' : stopAt === 'inner' ? 'HS' : 'HSA');
                globalThis.after = saved.target === a && saved.relatedTarget === host;
            ").unwrap();
            assert!(get_bool(engine, "first"), "{stop}");
            assert!(get_bool(engine, "sequence"), "{stop}");
            assert!(get_bool(engine, "after"), "{stop}");
            assert_eq!(event.related_target, Some(host));
        });
    }
}
