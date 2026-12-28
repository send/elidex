use super::run;

#[test]
fn assigned_slot_reads_live_open_assignment_for_element_and_text() {
    let result = run("
        function replay(mode) {
            var host = document.createElement('div');
            var root = host.attachShadow({mode:mode, slotAssignment:'manual'});
            var slot = document.createElement('slot');
            root.appendChild(slot);
            var element = document.createElement('span');
            var text = document.createTextNode('text');
            slot.assign(element, text);
            if (element.assignedSlot !== null || text.assignedSlot !== null) return 'detached';
            host.appendChild(element);
            host.appendChild(text);
            var expected = mode === 'open' ? slot : null;
            if (element.assignedSlot !== expected || text.assignedSlot !== expected ||
                slot.assignedNodes().length !== 0) return 'live';
            element.setAttribute('slot', 'publish');
            var stored = slot.assignedNodes();
            if (stored.length !== 2 || stored[0] !== element || stored[1] !== text ||
                element.assignedSlot !== expected || text.assignedSlot !== expected) return 'published';
            slot.assign();
            return element.assignedSlot === null && text.assignedSlot === null ? 'ok' : 'clear';
        }
        replay('open') + ',' + replay('closed')
    ");
    assert_eq!(result, "ok,ok");
}

#[test]
fn assigned_slot_getters_check_their_including_interface() {
    let result = run("
        var text = document.createTextNode('');
        var element = document.createElement('div');
        function check(proto, receiver, other) {
            var d = Object.getOwnPropertyDescriptor(proto, 'assignedSlot');
            if (!d || d.set !== undefined || !d.enumerable || !d.configurable ||
                d.get.call(receiver) !== null) return false;
            for (var value of [other, {}, document]) {
                try { d.get.call(value); return false; } catch (e) {
                    if (!(e instanceof TypeError)) return false;
                }
            }
            return true;
        }
        var proto = Object.getPrototypeOf(element);
        while (!Object.getOwnPropertyDescriptor(proto, 'attachShadow')) proto = Object.getPrototypeOf(proto);
        String(check(proto, element, text) &&
               check(Object.getPrototypeOf(text), text, element))
    ");
    assert_eq!(result, "true");
}

#[test]
fn assigned_slot_rejects_canvas_context_on_same_entity() {
    use super::{bind_vm, build_doc, EcsDom, JsValue, SessionCore, Vm};
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("
        var host = document.createElement('div');
        var slot = document.createElement('slot');
        host.attachShadow({mode:'open'}).appendChild(slot);
        var canvas = document.createElement('canvas');
        host.appendChild(canvas);
        var proto = Object.getPrototypeOf(canvas);
        while (!Object.getOwnPropertyDescriptor(proto, 'assignedSlot')) proto = Object.getPrototypeOf(proto);
        var get = Object.getOwnPropertyDescriptor(proto, 'assignedSlot').get;
        var context = canvas.getContext('2d');
        var offscreen = new OffscreenCanvas(2, 2);
        var offCtx = offscreen.getContext('2d');
        var text = document.createTextNode('');
        var textGet = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(text), 'assignedSlot').get;
        var option = document.createElement('option');
        var disabled = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(option), 'disabled').get;
        function rejects(getter, receiver) {
            try { getter.call(receiver); } catch (e) { return e instanceof TypeError; }
            return false;
        }
        globalThis.checkBoundOption = () => disabled.call(option) === false &&
            rejects(disabled, context) && rejects(disabled, offCtx);
        globalThis.checkUnbound = () => get.call(canvas) === null && textGet.call(text) === null &&
            rejects(get, context) && rejects(textGet, offCtx);
        globalThis.readCanvases = () => context.canvas === canvas && offCtx.canvas === offscreen;
        globalThis.rejectOffCtx = () => {
            try { offscreen.getContext.call(offCtx, '2d'); } catch (e) { return e instanceof TypeError; }
            return false;
        };
        globalThis.readRetained = function() {
            if (context === null || get.call(canvas) !== slot) return false;
            try { get.call(context); } catch (e) { return e instanceof TypeError; }
            return false;
        };
        globalThis.stillValid = () => {
            try { context.save(); offCtx.save(); return true; } catch (e) { return false; }
        };
        globalThis.reacquire = () => canvas.getContext('2d').canvas === canvas &&
            offscreen.getContext('2d').canvas === offscreen &&
            canvas.getContext('2d') === context && offscreen.getContext('2d') === offCtx;
        globalThis.rejectCrossContext = () => {
            try { context.save.call(offCtx); return false; } catch (e) { if (!(e instanceof TypeError)) return false; }
            try { offCtx.save.call(context); return false; } catch (e) { return e instanceof TypeError; }
        };
    ").unwrap();
    let check = "readRetained() && readCanvases() && rejectOffCtx() && rejectCrossContext()";
    assert_eq!(vm.eval(check).unwrap(), JsValue::Boolean(true));
    let bound_option = vm.eval("checkBoundOption()").unwrap();
    vm.unbind();
    let unbound = vm.eval("checkUnbound()").unwrap();
    assert_eq!(
        (bound_option, unbound),
        (JsValue::Boolean(true), JsValue::Boolean(true))
    );
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let rebound = "stillValid() && readRetained() && rejectOffCtx()";
    assert_eq!(vm.eval(rebound).unwrap(), JsValue::Boolean(true));
    assert_eq!(vm.eval("reacquire()").unwrap(), JsValue::Boolean(true));
    assert_eq!(vm.eval(rebound).unwrap(), JsValue::Boolean(true));
    vm.unbind();
}

#[test]
fn assigned_slot_reuses_one_projection_after_slot_free_insert() {
    use super::{bind_vm, build_doc, EcsDom, JsValue, SessionCore, Vm};
    use elidex_ecs::{Attributes, ShadowRootMode};

    for n in [64, 1_000] {
        let mut vm = Vm::new();
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = build_doc(&mut dom);
        let html = dom.get_first_child(doc).unwrap();
        let body = dom.get_first_child(html).unwrap();
        let host = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(body, host));
        for _ in 0..n {
            let text = dom.create_text_ownerless_fixture("x");
            assert!(dom.append_child(host, text));
        }
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
        assert!(dom.append_child(root, slot));
        let extra = dom.create_text_ownerless_fixture("y");
        assert!(dom.append_child(root, extra));
        let before = dom.slot_work_fixture()[0];
        let builds = dom.slot_projection_work_fixture()[0];
        // SAFETY: the world and session remain stationary and untouched until unbind.
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
        let result = vm
            .eval(
                r"
            var h = document.body.firstChild, slot = h.shadowRoot.firstChild;
            var matches = 0;
            for (var node = h.firstChild; node; node = node.nextSibling)
                if (node.assignedSlot === slot) matches++;
            String(matches)
        ",
            )
            .unwrap();
        vm.unbind();
        let JsValue::String(id) = result else {
            panic!("{result:?}")
        };
        assert_eq!(vm.inner.strings.get_utf8(id), n.to_string());
        let edges = dom.slot_work_fixture()[0] - before;
        assert!(edges <= 8 * n, "{edges} edges for {n} assignedSlot reads");
        assert!(dom.slot_projection_work_fixture()[0] - builds <= 1);
    }
}
