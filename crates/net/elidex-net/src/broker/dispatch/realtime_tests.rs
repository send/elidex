use super::*;
use crate::broker::realtime::{Completion, Feedback};
use crate::broker::{NetworkHandle, RetryTask};
use request_tests::registered_renderer;
use NetworkToRenderer::{EventSourceEvent, EventSourceRetry, WebSocketEvent};
use RendererToNetwork::{EventSourceClose, EventSourceOpen, WebSocketClose, WebSocketOpen};

pub(super) fn source(conn_id: u64) -> RendererToNetwork {
    EventSourceOpen {
        conn_id,
        url: url::Url::parse("https://example.org/events").unwrap(),
        last_event_id: None,
        origin: None,
        with_credentials: false,
    }
}

fn receive(state: &mut NetworkProcessState) -> (RendererToNetwork, Box<Completion>) {
    let Some(Turn::Ready(inbox)) = state.requests.next() else {
        panic!("expected ready inbox")
    };
    let (_, BrokerRequest::Open(request, end)) = inbox.receive() else {
        panic!("expected stream request")
    };
    (request, end)
}

pub(super) fn socket(
    state: &mut NetworkProcessState,
    renderer: &NetworkHandle,
    conn_id: u64,
) -> (
    crate::ws::WsCommandSender,
    crate::ws::WsCommandPort,
    Box<Completion>,
) {
    let (tx, commands) = crate::ws::ws_command_channel();
    assert!(renderer.send(WebSocketOpen {
        conn_id,
        url: url::Url::parse("ws://example.org/").unwrap(),
        commands,
        protocols: vec![],
        origin: "http://example.org".into()
    }));
    let (WebSocketOpen { commands, .. }, end) = receive(state) else {
        panic!("expected websocket")
    };
    (tx, commands, end)
}

fn empty(renderer: &NetworkHandle) {
    assert!(!renderer.has_events());
    assert!(renderer.pending.lock().rows.streams.is_empty());
}

#[test]
fn rejected_request_finishes_only_when_its_owner_drops() {
    for queued in [true, false] {
        let mut state = NetworkProcessState::new(1);
        let (renderer, _control) = registered_renderer(&mut state);
        let id = renderer.client_id();
        if queued {
            state.requests.disconnect_ready();
        } else {
            state.requests.remove(id);
        }
        assert!(!renderer.send(source(1)));
        if queued {
            assert!(renderer.drain_events().is_empty());
            state.requests.remove(id);
        }
        assert!(matches!(
            renderer.drain_events().as_slice(),
            [EventSourceEvent(1, SseEvent::FatalError(_))]
        ));
        assert!(!state.clients[&id].work.permits(Operation::EventSource(1)));
        empty(&renderer);
    }
}

#[test]
fn queued_close_prevents_start_and_rejected_urls_release_work() {
    let mut state = NetworkProcessState::new(1);
    let (renderer, _control) = registered_renderer(&mut state);
    let client = Arc::new(NetClient::default());
    for id in 0..8 {
        assert!(renderer.send(source(id)));
        assert!(renderer.send(EventSourceClose(id)));
        state.drain_requests(&client);
        assert!(state.sse_handles.is_empty());
        empty(&renderer);
        let (_, commands) = crate::ws::ws_command_channel();
        assert!(renderer.send(WebSocketOpen {
            conn_id: id,
            url: url::Url::parse("https://example.org/").unwrap(),
            commands,
            protocols: vec![],
            origin: String::new()
        }));
        state.drain_requests(&client);
        assert!(
            matches!(renderer.drain_events().as_slice(),[WebSocketEvent(n,WsEvent::Closed{code:1006,..})] if *n==id)
        );
        assert!(!state.clients[&renderer.client_id()]
            .work
            .permits(Operation::WebSocket(id)));
        empty(&renderer);
    }
}

#[test]
fn dropped_worker_recovers_after_poison_and_finishes_once() {
    let mut state = NetworkProcessState::new(1);
    let (renderer, _control) = registered_renderer(&mut state);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _lock = renderer.pending.lock();
        panic!("poison pending");
    }));
    for id in 0..3 {
        let (_, _, mut end) = socket(&mut state, &renderer, id);
        let ready = end.attach();
        let client = &state.clients[&renderer.client_id()];
        let op = Operation::WebSocket(id);
        if id == 0 {
            client.response_tx.advance(op, true);
            assert!(std::thread::spawn(move || {
                let _owner = end;
                panic!("runtime setup");
            })
            .join()
            .is_err());
        } else if id == 1 {
            drop(async move { drop(end) });
        } else {
            end.send(WsEvent::failure()).unwrap();
            assert!(end.send(WsEvent::failure()).is_err());
            drop(end);
        }
        assert_eq!(ready.try_iter().count(), 1);
        client.response_tx.advance(op, true);
        client.response_tx.advance(op, false);
        assert!(!client.work.permits(op));
        assert!(
            matches!(renderer.drain_events().as_slice(),[WebSocketEvent(n,WsEvent::Closed{failed:true,..})] if *n==id)
        );
        empty(&renderer);
    }
}

#[test]
fn retirement_keeps_byte_accounting_before_the_single_terminal() {
    let mut state = NetworkProcessState::new(1);
    let (renderer, _control) = registered_renderer(&mut state);
    let (_, _, mut end) = socket(&mut state, &renderer, 1);
    let _ready = end.attach();
    end.send(WsEvent::Connected {
        protocol: String::new(),
        extensions: String::new(),
    })
    .unwrap();
    let output = &state.clients[&renderer.client_id()].response_tx;
    output.advance(Operation::WebSocket(1), false);
    assert!(matches!(
        renderer.drain_events().as_slice(),
        [WebSocketEvent(1, WsEvent::Connected { .. })]
    ));
    end.send(WsEvent::TextMessage("discard".into())).unwrap();
    end.send(WsEvent::BytesSent(3)).unwrap();
    renderer.scope.end();
    output.advance(Operation::WebSocket(1), true);
    drop(end);
    assert!(matches!(
        renderer.drain_events().as_slice(),
        [
            WebSocketEvent(1, WsEvent::BytesSent(3)),
            WebSocketEvent(1, WsEvent::Closed { .. })
        ]
    ));
    empty(&renderer);
}

#[test]
fn nested_drain_counts_abandoned_positions_in_the_same_prefix() {
    let mut state = NetworkProcessState::new(1);
    let (renderer, _control) = registered_renderer(&mut state);
    let (_, _, a) = socket(&mut state, &renderer, 1);
    let (_, _, b) = socket(&mut state, &renderer, 2);
    a.send(WsEvent::BytesSent(1)).unwrap();
    a.send(WsEvent::BytesSent(2)).unwrap();
    b.send(WsEvent::BytesSent(3)).unwrap();
    let outer = renderer.visit_fetches(|_, _| true);
    assert!(matches!(
        outer.pop_front(),
        Some(WebSocketEvent(1, WsEvent::BytesSent(1)))
    ));
    assert!(renderer.send(WebSocketClose(1)));
    let inner = renderer.visit_fetches(|_, _| true);
    assert!(matches!(
        inner.pop_front(),
        Some(WebSocketEvent(2, WsEvent::BytesSent(3)))
    ));
    b.send(WsEvent::BytesSent(4)).unwrap();
    assert!(!renderer.has_pending_event_for_conn(2));
    assert!(outer.pop_front().is_none());
    assert!(matches!(
        renderer.drain_events().as_slice(),
        [WebSocketEvent(2, WsEvent::BytesSent(4))]
    ));
    drop((a, b));
    assert!(matches!(
        renderer.drain_events().as_slice(),
        [WebSocketEvent(2, WsEvent::Closed { .. })]
    ));
    empty(&renderer);
}

#[tokio::test]
async fn retry_requires_two_tasks_and_stops_on_close() {
    for close in [None, Some(false), Some(true)] {
        let mut state = NetworkProcessState::new(1);
        let (renderer, _control) = registered_renderer(&mut state);
        let (_, end) = sse(&mut state, &renderer, 1);
        let (_tx, commands) = crossbeam_channel::unbounded();
        let retry = crate::sse::retry(&end, String::new(), &commands, 1, &end.cancel);
        let tasks = async {
            while !renderer.has_pending_event_for_conn(1) {
                tokio::task::yield_now().await;
            }
            let mut batch = renderer.drain_events();
            let Some(EventSourceRetry(1, RetryTask::Error, error)) = batch.pop() else {
                panic!("expected error")
            };
            assert!(batch.is_empty());
            tokio::time::sleep(Duration::from_millis(3)).await;
            assert!(!renderer.has_events());
            if close == Some(false) {
                assert!(renderer.send(EventSourceClose(1)));
                return;
            }
            error.send(()).unwrap();
            while !renderer.has_pending_event_for_conn(1) {
                tokio::task::yield_now().await;
            }
            let Some(EventSourceRetry(1, RetryTask::Resume, permit)) =
                renderer.drain_events().pop()
            else {
                panic!("expected resume")
            };
            if close == Some(true) {
                assert!(renderer.send(EventSourceClose(1)));
                return;
            }
            permit.send(()).unwrap();
        };
        let (allowed, ()) =
            tokio::time::timeout(Duration::from_secs(3), async { tokio::join!(retry, tasks) })
                .await
                .unwrap();
        assert_eq!(allowed, close.is_none());
        drop(end);
        assert_eq!(renderer.drain_events().len(), usize::from(allowed));
        empty(&renderer);
    }
}

pub(super) fn sse(
    state: &mut NetworkProcessState,
    renderer: &NetworkHandle,
    id: u64,
) -> (Operation, Box<Completion>) {
    assert!(renderer.send(source(id)));
    let (EventSourceOpen { conn_id, .. }, end) = receive(state) else {
        panic!("expected event source")
    };
    assert_eq!(conn_id, id);
    (Operation::EventSource(conn_id), end)
}

pub(crate) struct Reader(NetworkHandle, Operation);

impl Reader {
    pub(crate) fn recv(
        &self,
        rx: &crossbeam_channel::Receiver<()>,
        timeout: Duration,
    ) -> Result<NetworkToRenderer, crossbeam_channel::RecvTimeoutError> {
        rx.recv_timeout(timeout)?;
        self.0.local_output.as_ref().unwrap().advance(self.1, false);
        self.0.recv_test(timeout)
    }
}

pub(crate) fn fixture(ws: bool) -> (Reader, Box<Completion>) {
    let mut state = NetworkProcessState::new(1);
    let (renderer, _control) = registered_renderer(&mut state);
    let (op, end) = if ws {
        (Operation::WebSocket(1), socket(&mut state, &renderer, 1).2)
    } else {
        sse(&mut state, &renderer, 1)
    };
    (Reader(renderer, op), end)
}

#[test]
fn spawn_failure_releases_both_kinds_of_operation() {
    use crate::broker::realtime::FAIL_SPAWN;
    let mut state = NetworkProcessState::new(1);
    let (renderer, _control) = registered_renderer(&mut state);
    let cid = renderer.client_id();
    for id in 0..3 {
        let (_, commands) = crate::ws::ws_command_channel();
        for (op, msg) in [
            (
                Operation::WebSocket(id),
                WebSocketOpen {
                    conn_id: id,
                    url: url::Url::parse("ws://example.org/").unwrap(),
                    commands,
                    protocols: vec![],
                    origin: String::new(),
                },
            ),
            (Operation::EventSource(id), source(id)),
        ] {
            assert!(renderer.send(msg));
            FAIL_SPAWN.set(true);
            state.drain_requests(&Arc::new(NetClient::default()));
            assert!(!FAIL_SPAWN.get());
            state.forward_events();
            assert!(!state.clients[&cid].work.permits(op));
            let events = renderer.drain_events();
            assert!(matches!(
                (op, events.as_slice()),
                (Operation::WebSocket(_), [WebSocketEvent(n, WsEvent::Closed { code: 1006, .. })])
                    | (Operation::EventSource(_), [EventSourceEvent(n, SseEvent::FatalError(_))])
                    if *n == id
            ));
            empty(&renderer);
        }
    }
    let (_, _, end) = socket(&mut state, &renderer, 4);
    end.send(WsEvent::BytesSent(2)).unwrap();
    assert!(matches!(
        renderer.drain_events().as_slice(),
        [WebSocketEvent(4, WsEvent::BytesSent(2))]
    ));
}

#[test]
fn retired_source_counts_only_the_terminal_until_consumption() {
    let mut state = NetworkProcessState::new(1);
    let (renderer, _control) = registered_renderer(&mut state);
    let (_, mut end) = sse(&mut state, &renderer, 1);
    let _ready = end.attach();
    end.send(SseEvent::Error("retry".into())).unwrap();
    assert!(renderer.has_pending_event_for_conn(1));
    renderer.scope.end();
    assert!(!renderer.has_pending_event_for_conn(1));
    drop(end);
    assert!(renderer.has_pending_event_for_conn(1));
    assert!(matches!(
        renderer.drain_events().as_slice(),
        [EventSourceEvent(1, SseEvent::FatalError(_))]
    ));
    assert!(!renderer.has_pending_event_for_conn(1));
    empty(&renderer);
}
