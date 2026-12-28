use super::*;
use crate::vm::value::JsValue;

const OPEN: &str = "globalThis.ws = new WebSocket('ws://example.com/socket');
                    globalThis.es = new EventSource('http://example.com/events');";

fn terminals() -> Vec<NetworkToRenderer> {
    vec![
        NetworkToRenderer::WebSocketEvent(
            0,
            WsEvent::Closed {
                code: 1000,
                reason: String::new(),
                was_clean: true,
                failed: false,
            },
        ),
        NetworkToRenderer::EventSourceEvent(0, SseEvent::FatalError("done".into())),
    ]
}

fn assert_open(vm: &mut Vm, id: u64) {
    inject_ws(vm, id, ws_connected());
    inject_sse(vm, id, sse_connected());
    assert_eval_number(vm, "ws.readyState * 10 + es.readyState", 11.0);
}

#[test]
fn document_teardown_keeps_the_client_sequence() {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let mut vm = Vm::new();
    let net = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    vm.install_network_handle(net.clone());
    for id in [0, 1] {
        let doc = build_min_doc(&mut dom);
        vm.inner.navigation.current_url = url::Url::parse("http://example.com/").unwrap();
        // SAFETY: session and DOM remain live and exclusively bound until teardown.
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
        vm.eval(OPEN).unwrap();
        assert_open(&mut vm, id);
        if id == 1 {
            net.rebuffer_events(terminals());
            vm.tick_network();
            assert_eval_number(&mut vm, "ws.readyState * 10 + es.readyState", 11.0);
        }
        vm.teardown_document();
    }
}

#[test]
fn collection_only_stops_the_current_route_owner() {
    with_realtime_vm(false, |vm, first| {
        vm.eval(OPEN).unwrap();
        assert_open(vm, 0);
        first.rebuffer_events(terminals());
        vm.tick_network();
        vm.eval("globalThis.oldWs = ws; globalThis.oldEs = es;")
            .unwrap();
        let second = Rc::new(NetworkHandle::mock_with_responses(vec![]));
        vm.install_network_handle(second.clone());
        let host = vm.inner.host_data.as_deref().unwrap();
        assert!(host.ws_conn_to_object.is_empty() && host.sse_conn_to_object.is_empty());
        assert_eval_number(vm, "oldWs.readyState * 10 + oldEs.readyState", 32.0);
        vm.eval(OPEN).unwrap();
        let _ = second.drain_recorded_outgoing();
        vm.eval("oldWs = oldEs = null;").unwrap();
        second.rebuffer_events(vec![NetworkToRenderer::EventSourceEvent(
            0,
            sse_connected(),
        )]);
        vm.inner.collect_garbage();
        assert_eq!((ws_state_count(vm), es_state_count(vm)), (1, 1));
        assert!(second.drain_recorded_outgoing().is_empty());
        inject_ws(vm, 0, ws_connected());
        assert_eval_number(vm, "ws.readyState * 10 + es.readyState", 11.0);
    });
}

#[test]
fn constructors_without_a_broker_keep_running_script() {
    with_realtime_vm(false, |vm, _| {
        vm.inner.network_handle = None;
        vm.eval(OPEN).unwrap();
        vm.eval("globalThis.standalone = es; globalThis.firstSocket = ws;")
            .unwrap();
        vm.eval(OPEN).unwrap();
        assert_eval_number(vm, "ws.readyState + es.readyState", 0.0);
        let host = vm.inner.host_data.as_deref().unwrap();
        assert_eq!(host.ws_conn_to_object.len(), 2);
        assert_eq!(host.sse_conn_to_object.len(), 2);
        assert!(vm.inner.network_handle.is_none());

        let client = Rc::new(NetworkHandle::mock_with_responses(vec![]));
        vm.install_network_handle(client.clone());
        vm.eval(OPEN).unwrap();
        let _ = client.drain_recorded_outgoing();
        vm.eval("standalone.close()").unwrap();
        assert!(client.drain_recorded_outgoing().is_empty());
        assert_open(vm, 0);
    });
}

#[test]
fn old_tick_stops_after_replacement_in_a_listener() {
    with_realtime_vm(false, |vm, first| {
        let replace = vm
            .inner
            .create_native_function("replaceClient", |ctx, _, _| {
                ctx.vm.network_handle = Some(Rc::new(NetworkHandle::mock_with_responses(vec![])));
                Ok(JsValue::Undefined)
            });
        vm.set_global("replaceClient", JsValue::Object(replace));
        vm.eval(
            "globalThis.es = new EventSource('/a');
                 es.onopen = function () {
                     es.close();
                     replaceClient();
                     globalThis.es = new EventSource('/b');
                 };",
        )
        .unwrap();
        first.rebuffer_events(vec![
            NetworkToRenderer::EventSourceEvent(0, sse_connected()),
            NetworkToRenderer::EventSourceEvent(0, SseEvent::FatalError("done".into())),
        ]);
        vm.tick_network();
        assert!(!Rc::ptr_eq(
            first,
            vm.inner.network_handle.as_ref().unwrap()
        ));
        assert_eval_number(vm, "es.readyState", 0.0);
        inject_sse(vm, 0, sse_connected());
        assert_eval_number(vm, "es.readyState", 1.0);
    });
}
