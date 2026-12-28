//! `readyState` transitions via `dispatch_realtime_event`.

use elidex_net::broker::NetworkToRenderer::WebSocketEvent;
use elidex_net::ws::WsEvent;

use crate::vm::tests::{assert_eval_number, assert_eval_string};

use super::{inject_ws_event_and_tick, with_ws_vm};

// ---------------------------------------------------------------------------
// readyState transitions via dispatch_realtime_event
// ---------------------------------------------------------------------------

#[test]
fn ready_state_transitions_connecting_to_open_via_connected_event() {
    with_ws_vm(false, |vm| {
        vm.eval("globalThis.s = new WebSocket('ws://example.com/socket', 'chat');")
            .unwrap();
        inject_ws_event_and_tick(
            vm,
            0,
            WsEvent::Connected {
                protocol: "chat".to_string(),
                extensions: "permessage-deflate".to_string(),
            },
        );
        assert_eval_number(vm, "s.readyState", 1.0);
        assert_eval_string(vm, "s.protocol", "chat");
        assert_eval_string(vm, "s.extensions", "permessage-deflate");
    });
}

#[test]
fn ready_state_transitions_open_to_closed_via_closed_event() {
    with_ws_vm(false, |vm| {
        vm.eval("globalThis.s = new WebSocket('ws://example.com/socket');")
            .unwrap();
        inject_ws_event_and_tick(
            vm,
            0,
            WsEvent::Connected {
                protocol: String::new(),
                extensions: String::new(),
            },
        );
        inject_ws_event_and_tick(
            vm,
            0,
            WsEvent::Closed {
                code: 1000,
                reason: "normal".to_string(),
                was_clean: true,
                failed: false,
            },
        );
        assert_eval_number(vm, "s.readyState", 3.0);
    });
}

#[test]
fn queued_established_task_sets_open_after_local_close() {
    with_ws_vm(false, |vm| {
        vm.eval(
            "globalThis.s = new WebSocket('ws://example.com/socket', 'chat'); \
             globalThis.seen = ''; \
             s.onopen = () => { Promise.resolve().then(() => { seen = s.readyState + ':' + s.protocol; }); };",
        )
        .unwrap();
        let handle = vm.inner.network_handle.as_ref().unwrap();
        handle.rebuffer_events(vec![WebSocketEvent(
            0,
            WsEvent::Connected {
                protocol: "chat".into(),
                extensions: String::new(),
            },
        )]);
        vm.eval("s.close()").unwrap();
        assert_eval_number(vm, "s.readyState", 2.0);
        // Deliver both tasks in a single tick, preserving the worker's FIFO.
        let handle = vm.inner.network_handle.as_ref().unwrap();
        let established = handle
            .visit_fetches(|_, _| unreachable!())
            .pop_front()
            .unwrap();
        handle.rebuffer_events(vec![
            established,
            WebSocketEvent(0, WsEvent::ClosingHandshakeStarted),
        ]);
        vm.tick_network();
        assert_eval_string(vm, "seen", "1:chat");
        assert_eval_number(vm, "s.readyState", 2.0);
    });
}

#[test]
fn feedback_order_error_and_close_observe_closed() {
    for close_during_upgrade in [false, true] {
        with_ws_vm(false, |vm| {
            vm.eval("globalThis.s = new WebSocket('ws://example.com/socket');")
                .unwrap();
            if close_during_upgrade {
                vm.eval("s.close(1000)").unwrap();
            } else {
                super::establish_ws(vm);
            }
            vm.eval(
                "globalThis.trace = []; \
             s.onopen = () => trace.push('open'); \
             s.onerror = () => trace.push('error' + s.readyState); \
             s.onclose = e => trace.push('close' + s.readyState + '/' + e.code);",
            )
            .unwrap();
            inject_ws_event_and_tick(
                vm,
                0,
                WsEvent::Closed {
                    code: 1006,
                    reason: String::new(),
                    was_clean: false,
                    failed: true,
                },
            );
            assert_eval_string(vm, "trace.join(',')", "error3,close3/1006");
        });
    }
}

#[test]
fn error_listener_reaction_can_register_close_listener_in_same_terminal_task() {
    with_ws_vm(false, |vm| {
        super::open_ws(vm);
        vm.eval(
            r#"
            globalThis.trace = [];
            s.addEventListener("error", () => {
                trace.push("error" + s.readyState);
                Promise.resolve().then(() => {
                    trace.push("reaction");
                    s.addEventListener("close", () => trace.push("close" + s.readyState));
                });
            });
        "#,
        )
        .unwrap();
        inject_ws_event_and_tick(
            vm,
            0,
            WsEvent::Closed {
                code: 1006,
                reason: String::new(),
                was_clean: false,
                failed: true,
            },
        );
        assert_eval_string(vm, "trace.join(',')", "error3,reaction,close3");
    });
}
