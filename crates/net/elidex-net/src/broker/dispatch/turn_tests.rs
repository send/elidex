use super::request_tests::register;
use super::*;
use crate::broker::issuer::test_client_id;

fn sockets(
    state: &mut NetworkProcessState,
    renderer: &crate::broker::NetworkHandle,
    id: u64,
    count: u64,
) {
    use crate::broker::realtime::Feedback;
    let cid = renderer.client_id();
    let (_, _, mut ws) = realtime_tests::socket(state, renderer, id);
    let mut sse = realtime_tests::sse(state, renderer, id);
    let event_rx = ws.attach();
    let events = sse.attach();
    for n in 0..count {
        ws.send(WsEvent::BytesSent(n)).unwrap();
        sse.send(SseEvent::Error(n.to_string())).unwrap();
    }
    state.add_ws(
        (cid, id),
        WsHandle {
            id: crate::ws::WsId(id),
            command_tx: tokio::sync::mpsc::unbounded_channel().0,
            event_rx,
            thread: None,
            cancel: crate::CancelHandle::new(),
        },
    );
    state.add_sse(
        (cid, id),
        SseHandle {
            id: crate::sse::SseId(id),
            command_tx: crossbeam_channel::unbounded().0,
            event_rx: events,
            thread: None,
            cancel: crate::CancelHandle::new(),
        },
    );
    // Drop both producers with their entire FIFO still waiting.
}

#[test]
fn turns_rotate_and_drain_before_disconnect() {
    let mut state = NetworkProcessState::new(1);
    let client = Arc::new(NetClient::default());
    let (renderer, _ctl) = request_tests::registered_renderer(&mut state);
    let (_tx, control) = crossbeam_channel::unbounded();
    for id in 0..40 {
        sockets(&mut state, &renderer, id, 3);
    }
    let mut counts = HashMap::new();
    for _ in 0..8 {
        assert!(state.turn(&control, &client));
        let events = renderer.drain_events();
        assert!(events.len() <= 64);
        for event in events {
            let (key, n) = match event {
                NetworkToRenderer::WebSocketEvent(id, WsEvent::BytesSent(n)) => ((id, false), n),
                NetworkToRenderer::EventSourceEvent(id, SseEvent::Error(n)) => {
                    ((id, true), n.parse().unwrap())
                }
                NetworkToRenderer::WebSocketEvent(_, WsEvent::Closed { .. })
                | NetworkToRenderer::EventSourceEvent(_, SseEvent::FatalError(_)) => continue,
                _ => panic!("unexpected event"),
            };
            if n != 0 {
                assert_eq!(counts.len(), 80);
            }
            let next = counts.entry(key).or_insert(0);
            assert_eq!(n, *next);
            *next += 1;
        }
    }
    assert_eq!(counts.len(), 80);
    assert!(counts.values().all(|&n| n == 3));
    assert!(state.ws_handles.is_empty() && state.sse_handles.is_empty());
}

#[test]
fn turns_advance_fetch_with_ready_sockets() {
    let mut state = NetworkProcessState::new(1);
    let client = Arc::new(NetClient::default());
    let (renderer, _ctl) = request_tests::registered_renderer(&mut state);
    let busy = renderer.client_id();
    let cid = test_client_id();
    let events = &renderer.response_rx;
    let (sender, _ordinary) = register(&mut state, cid);
    let (tx, control) = crossbeam_channel::unbounded();
    let (sub, replies) = crate::broker::delivery::channel();
    sockets(&mut state, &renderer, 0, 129);
    sender.send(BrokerRequest::Subscribe(sub)).unwrap();
    // More than both turns can consume. Neither source can run dry.

    state.active_workers = 1;
    let cancel = FetchId::next();
    let start = FetchId::next();
    for id in [cancel, start] {
        replies.reserve(id);
        sender
            .send(BrokerRequest::Fetch(id, Request::default()))
            .unwrap();
    }
    assert!(state.turn(&control, &client));
    assert!(state.waiting.contains(cid, cancel));
    let expire = FetchId::next();
    replies.reserve(expire);
    state.waiting.push(Pending {
        blocking: None,
        charge: None,
        client: cid,
        id: expire,
        request: Request::default(),
        deadline: Some(Instant::now()),
    });
    sender
        .send(BrokerRequest::Message(RendererToNetwork::CancelFetch(
            cancel,
        )))
        .unwrap();
    state.released_tx.send(test_client_id()).unwrap();
    for _ in 0..65 {
        tx.send(NetworkProcessControl::UnregisterRenderer {
            client_id: test_client_id(),
        })
        .unwrap();
    }
    assert!(state.turn(&control, &client));
    assert!(
        matches!(replies.try_recv(),Ok(FetchEvent::Response(id,Err(e))) if id==cancel && e=="aborted")
    );
    assert!(matches!(replies.try_recv(),Ok(FetchEvent::NotStarted(id)) if id==expire));
    assert!(matches!(replies.try_recv(),Ok(FetchEvent::Started(id,_)) if id==start));
    assert!(!events.is_empty() && events.len() <= 128);
    assert_eq!(control.len(), 1);
    assert!(!state.ws_handles[&(busy, 0)].event_rx.is_empty());
    assert!(!state.sse_handles[&(busy, 0)].event_rx.is_empty());
    state.handle_control(NetworkProcessControl::Shutdown);
}

#[test]
fn turns_allow_start_and_shutdown_while_both_sources_stay_ready() {
    use crate::broker::renderer::{Notice, Output};
    let mut state = NetworkProcessState::new(1);
    let (renderer, _ctl) = request_tests::registered_renderer(&mut state);
    let busy = renderer.client_id();
    let other = test_client_id();

    let (sender, _ordinary) = register(&mut state, other);
    let (tx, control) = crossbeam_channel::unbounded();
    let (sub, replies) = crate::broker::delivery::channel();
    let (gate, events) = crossbeam_channel::bounded(0);
    sockets(&mut state, &renderer, 0, 200);
    let Output::Renderer { tx: output, .. } =
        &mut state.clients.get_mut(&busy).unwrap().response_tx
    else {
        panic!()
    };
    *output = gate;
    let ws = state.ws_handles[&(busy, 0)].event_rx.clone();
    let sse = state.sse_handles[&(busy, 0)].event_rx.clone();
    let (done, stopped) = crossbeam_channel::bounded(1);
    let thread = std::thread::spawn(move || {
        run_broker(&mut state, &control, &Arc::new(NetClient::default()));
        done.send(()).unwrap();
    });
    // The rendezvous pins the broker inside forwarding while we submit.
    let next = || events.recv_timeout(Duration::from_secs(5)).unwrap();
    next();
    let id = FetchId::next();
    replies.reserve(id);
    sender.send(BrokerRequest::Subscribe(sub)).unwrap();
    sender
        .send(BrokerRequest::Fetch(id, Request::default()))
        .unwrap();
    for _ in 0..64 {
        next();
    }
    tx.send(NetworkProcessControl::Shutdown).unwrap();
    assert!(matches!(replies.try_recv(),Ok(FetchEvent::Started(key,_)) if key==id));
    assert!((0..=402).any(|_| matches!(
        next(),
        Notice::Event(NetworkToRenderer::RendererUnregistered)
    )));
    stopped.recv_timeout(Duration::from_secs(5)).unwrap();
    thread.join().unwrap();
    assert!(!ws.is_empty() && !sse.is_empty());
}

#[test]
fn retirement_counts_branch_replies_map_scans_and_queue_filtering_separately() {
    use super::super::visits::{take, Visits};

    for (target, backlog, other_pairs) in [(1, 1, 1), (128, 1, 1), (1, 128, 1), (1, 1, 64)] {
        let mut state = NetworkProcessState::new(1);
        let (root, control) = super::request_tests::registered_renderer(&mut state);
        let (other, _ctl) = request_tests::registered_renderer(&mut state);
        let sender = &other.request_tx;
        sockets(&mut state, &root, 1, 0);
        for id in 0..other_pairs {
            sockets(&mut state, &other, id, 0);
        }
        take();
        for _ in 0..target {
            root.fetch_async(Request::default());
        }
        for _ in 0..backlog {
            sender
                .send(BrokerRequest::Message(RendererToNetwork::WebSocketClose(0)))
                .unwrap();
        }
        assert_eq!(take(), Visits::default());
        root.scope.end();
        assert_eq!(
            take(),
            Visits {
                rows: 2,
                replies: target,
                ..Visits::default()
            }
        );
        let timeout = Duration::from_secs(3);
        state.handle_control(control.recv_timeout(timeout).unwrap());
        let foreign = 2 * usize::try_from(other_pairs).unwrap();
        assert_eq!(
            take(),
            Visits {
                keys: 2 + foreign,
                foreign,
                ..Visits::default()
            }
        );
        state.handle_control(control.recv_timeout(timeout).unwrap());
        assert_eq!(
            take(),
            Visits {
                notices: target + backlog,
                retained: backlog,
                ..Visits::default()
            }
        );
        assert_eq!(root.drain_fetch_responses_only().len(), target);
        assert_eq!(take(), Visits::default());
    }
}
