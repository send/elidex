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
    let (_, mut sse) = realtime_tests::sse(state, renderer, id);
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
        image: None,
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
    state
        .released_tx
        .send((test_client_id(), Class::Ordinary))
        .unwrap();
    for _ in 0..65 {
        tx.send(NetworkProcessControl::UnregisterRenderer {
            client_id: test_client_id(),
        })
        .unwrap();
    }
    assert!(state.turn(&control, &client));
    assert!(
        matches!(replies.try_recv(),Ok(FetchEvent::Response(id,Err(e))) if id==cancel && e == crate::broker::FetchFailure::Cancelled)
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
    use crate::broker::renderer::Notice;
    let mut state = NetworkProcessState::new(1);
    let (renderer, _ctl) = request_tests::registered_renderer(&mut state);
    let busy = renderer.client_id();
    let other = test_client_id();

    let (sender, _ordinary) = register(&mut state, other);
    let (tx, control) = crossbeam_channel::unbounded();
    let (sub, replies) = crate::broker::delivery::channel();
    sockets(&mut state, &renderer, 0, 200);
    let ws = state.ws_handles[&(busy, 0)].event_rx.clone();
    let sse = state.sse_handles[&(busy, 0)].event_rx.clone();
    let client = Arc::new(NetClient::default());
    // Submit between turns. The renderer outbox uses nonblocking sends.
    assert!(state.turn(&control, &client));
    assert_eq!(renderer.response_rx.len(), TURN_LIMIT);
    let id = FetchId::next();
    replies.reserve(id);
    sender.send(BrokerRequest::Subscribe(sub)).unwrap();
    sender
        .send(BrokerRequest::Fetch(id, Request::default()))
        .unwrap();
    assert!(state.turn(&control, &client));
    assert_eq!(renderer.response_rx.len(), 2 * TURN_LIMIT);
    assert!(matches!(replies.try_recv(),Ok(FetchEvent::Started(key,_)) if key==id));
    tx.send(NetworkProcessControl::Shutdown).unwrap();
    let (done, stopped) = crossbeam_channel::bounded(1);
    let thread = std::thread::spawn(move || {
        run_broker(&mut state, &control, &client);
        done.send(()).unwrap();
    });
    stopped.recv_timeout(Duration::from_secs(5)).unwrap();
    thread.join().unwrap();
    assert!(matches!(
        renderer.response_rx.try_iter().last(),
        Some(Notice::Event(NetworkToRenderer::RendererUnregistered))
    ));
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

#[test]
fn replenished_vetoes_return_to_control_and_socket_events_each_turn() {
    use crate::broker::admission::ImageStart;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut state = NetworkProcessState::with_runtime(1, runtime.handle());
    state.broker_limit = 1;
    let client = Arc::new(NetClient::default());
    let (renderer, _control) = request_tests::registered_renderer(&mut state);
    sockets(&mut state, &renderer, 0, 512);
    let source = test_client_id();
    let other = test_client_id();
    let (sender, _replies) = register(&mut state, source);
    let _other = register(&mut state, other);
    let (publisher, events) = crate::broker::delivery::channel();
    state.subscribers.insert(source, Arc::new(publisher));
    let image = || {
        let id = FetchId::next();
        events.reserve(id);
        BrokerRequest::Scheduled(
            id,
            Request::default(),
            None,
            None,
            Some(ImageStart::expired_fixture()),
            None,
        )
    };
    state.starts_left = 0;
    for _ in 0..128 {
        state.handle_request(source, image(), &client);
    }
    state.handle_fetch(other, FetchId::next(), Request::default(), &client);
    state.starts_left = TURN_LIMIT;
    state.start_waiting_fetches(&client);
    assert_eq!(state.starts_left, TURN_LIMIT - 2);
    assert!(matches!(events.try_recv(), Ok(FetchEvent::NotStarted(_))));
    assert!(events.try_recv().is_err());
    assert_eq!(state.clients[&other].started, 1);
    drop(runtime);
    let (tx, control) = crossbeam_channel::unbounded();
    for _ in 0..4 {
        for _ in 0..TURN_LIMIT {
            sender.send(image()).unwrap();
        }
        let retiring = test_client_id();
        let _registered = register(&mut state, retiring);
        tx.send(NetworkProcessControl::UnregisterRenderer {
            client_id: retiring,
        })
        .unwrap();
        assert!(state.turn(&control, &client));
        assert!(!state.clients.contains_key(&retiring));
        assert!(!renderer.drain_events().is_empty());
        assert_eq!(state.starts_left, 0);
        for _ in 0..TURN_LIMIT {
            assert!(matches!(events.try_recv(), Ok(FetchEvent::NotStarted(_))));
        }
        assert!(events.try_recv().is_err());
    }
}

#[test]
fn a_root_starts_before_new_input_after_two_full_slices() {
    use crate::broker::{admission::ImageStart, issuer::Scope, registry::ClientRegistry};
    use crate::runtime::starts::{Candidate, Pool};
    let owner = Scope::new(ClientRegistry::default());
    let root = owner.child().standalone_navigation(&owner).unwrap();
    let tree = root.tree_for_test();
    let pool = Pool::new(1);
    let mut holder = Starts::new(pool.clone());
    let _occupied = holder
        .acquire(Candidate {
            tree,
            class: Class::Ordinary,
        })
        .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut state = NetworkProcessState::with_runtime(1, runtime.handle());
    state.starts = Starts::new(pool.clone());
    state.broker_limit = 1;
    let client = Arc::new(NetClient::default());
    let source = test_client_id();
    let document = test_client_id();
    let (sender, _replies) = register(&mut state, source);
    let (document_tx, _document_replies) =
        request_tests::register_with_work(&mut state, document, Arc::new(ClientWork::new(tree)));
    let image = || {
        BrokerRequest::Scheduled(
            FetchId::next(),
            Request::default(),
            None,
            None,
            Some(ImageStart::expired_fixture()),
            None,
        )
    };
    state.starts_left = 0;
    for _ in 0..2 * TURN_LIMIT {
        state.handle_request(source, image(), &client);
    }
    let reload = FetchId::next();
    state.handle_request(
        document,
        BrokerRequest::Scheduled(reload, Request::default(), None, None, None, Some(root)),
        &client,
    );
    let (_tx, control) = crossbeam_channel::unbounded();
    // Reading this before the resumed start would remove the waiting root.
    document_tx
        .send(BrokerRequest::Message(RendererToNetwork::CancelFetch(
            reload,
        )))
        .unwrap();
    for remaining in [TURN_LIMIT + 1, 1] {
        for _ in 0..TURN_LIMIT {
            sender.send(image()).unwrap();
        }
        assert!(state.turn(&control, &client));
        assert_eq!(state.waiting.len(), remaining);
        assert!(state.waiting.contains(document, reload));
        assert_eq!(state.parents, 0);
    }
    assert!(state.turn(&control, &client));
    assert!(!state.waiting.contains(document, reload));
    assert_eq!(pool.counts(None), (1, 0, 0));
    assert_eq!(state.active_workers, 0);
    drop(runtime);
    assert_eq!(
        state.released_rx.try_recv().unwrap(),
        (document, Class::Navigation)
    );
}
