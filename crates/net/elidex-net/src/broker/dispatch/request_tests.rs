use super::*;
use crate::broker::issuer::test_client_id;
use crate::broker::requests::RequestSender;

pub(super) fn register(
    state: &mut NetworkProcessState,
    client_id: u64,
) -> (
    RequestSender,
    crossbeam_channel::Receiver<NetworkToRenderer>,
) {
    register_with_work(state, client_id, Arc::new(ClientWork::new(client_id)))
}

pub(super) fn register_with_work(
    state: &mut NetworkProcessState,
    client_id: u64,
    work: Arc<ClientWork>,
) -> (
    RequestSender,
    crossbeam_channel::Receiver<NetworkToRenderer>,
) {
    let (response_tx, replies) = crossbeam_channel::unbounded();
    let (ack_tx, ack) = crossbeam_channel::bounded(1);
    assert!(
        state.handle_control(NetworkProcessControl::RegisterRenderer {
            client_id,
            work,
            response_tx: response_tx.into(),
            ack_tx
        })
    );
    (ack.try_recv().unwrap(), replies)
}

fn fetch(sender: &RequestSender) -> FetchId {
    let id = FetchId::next();
    sender
        .send(BrokerRequest::Fetch(id, Request::default()))
        .unwrap();
    id
}

#[test]
fn full_capacity_keeps_all_requests_for_client_turns() {
    let (first_id, second_id) = (test_client_id(), test_client_id());
    let mut state = NetworkProcessState::new(2);
    // Occupy the workers without starting I/O, so all requests wait.
    state.active_workers = 2;
    let (a, replies_a) = register(&mut state, first_id);
    let (b, replies_b) = register(&mut state, second_id);
    let first = fetch(&a);
    let last = fetch(&a);
    let second = fetch(&b);
    state.drain_requests(&Arc::new(NetClient::default()));
    let order: Vec<_> = std::iter::from_fn(|| state.waiting.pop())
        .map(|p| (p.client, p.id))
        .collect();
    assert_eq!(
        order,
        [(first_id, first), (second_id, second), (first_id, last)]
    );
    assert!(replies_a.is_empty());
    assert!(replies_b.is_empty());
}

#[test]
fn connection_close_retires_only_its_own_receiver() {
    let (first_id, second_id) = (test_client_id(), test_client_id());
    let mut state = NetworkProcessState::new(1);
    state.active_workers = 1;
    let (a, replies) = register(&mut state, first_id);
    let (b, _live) = register(&mut state, second_id);
    drop(a);
    let id = fetch(&b);
    state.drain_requests(&Arc::new(NetClient::default()));
    assert!(matches!(
        replies.try_recv(),
        Ok(NetworkToRenderer::RendererUnregistered)
    ));
    assert!(!state.clients.contains_key(&first_id));
    assert_eq!(state.waiting.ids(second_id).next(), Some(id));
}

#[test]
fn connection_turn_budget_is_shared_and_includes_retired_requests() {
    let (first_id, second_id) = (test_client_id(), test_client_id());
    let mut state = NetworkProcessState::new(1);
    state.active_workers = 1;
    let (a, _old) = register(&mut state, first_id);
    let (b, _live) = register(&mut state, second_id);
    for _ in 0..32 {
        fetch(&a);
        b.send(BrokerRequest::Message(RendererToNetwork::WebSocketClose(0)))
            .unwrap();
    }
    let id = fetch(&b);
    state.handle_control(NetworkProcessControl::UnregisterRenderer {
        client_id: first_id,
    });
    let client = Arc::new(NetClient::default());
    state.drain_requests(&client);
    assert!(state.waiting.is_empty());
    state.drain_requests(&client);
    assert_eq!(state.waiting.ids(second_id).next(), Some(id));
}

#[test]
fn retirement_removes_waiting_and_pending_requests_in_order() {
    let (first_id, second_id) = (test_client_id(), test_client_id());
    let mut state = NetworkProcessState::new(4);
    state.active_workers = 4;
    let client = Arc::new(NetClient::default());
    let work = Arc::new(ClientWork::default());
    let (a, _ra) = register_with_work(&mut state, first_id, work.clone());
    let (b, _rb) = register_with_work(&mut state, second_id, work.clone());
    let other_id = test_client_id();
    let (other, _rc) = register(&mut state, other_id);
    fetch(&a);
    fetch(&b);
    state.drain_requests(&client);
    assert_eq!(state.waiting.len(), 2);
    let first = fetch(&other);
    for _ in 0..64 {
        fetch(&a);
        fetch(&b);
    }
    let second = fetch(&other);
    drop(work.detach());
    for client_id in [first_id, second_id] {
        state.handle_control(NetworkProcessControl::UnregisterRenderer { client_id });
    }
    state.handle_control(NetworkProcessControl::PruneRetired);
    assert!(state.waiting.is_empty());
    for sender in [a, b] {
        assert!(sender
            .send(BrokerRequest::Message(RendererToNetwork::Shutdown))
            .is_err());
    }
    let third = fetch(&other);
    state.drain_requests(&client);
    let order: Vec<_> = state.waiting.ids(other_id).collect();
    assert_eq!(order, [first, second, third]);
    assert!(state.requests.next().is_none());
}

#[test]
fn retired_client_declines_registration_without_a_receiver() {
    let mut state = NetworkProcessState::new(1);
    let work = Arc::new(ClientWork::default());
    drop(work.detach());

    let (response_tx, _responses) = crossbeam_channel::unbounded();
    let (ack_tx, ack) = crossbeam_channel::bounded(1);
    state.handle_control(NetworkProcessControl::RegisterRenderer {
        client_id: 2,
        work,
        response_tx: response_tx.into(),
        ack_tx,
    });
    assert!(matches!(ack.try_recv(), Err(TryRecvError::Disconnected)));
    assert!(!state.clients.contains_key(&2));
    assert!(state.requests.next().is_none());
}

#[test]
fn unregister_publishes_marker_before_retiring_inbox() {
    let cid = test_client_id();
    let mut state = NetworkProcessState::new(1);
    let (sender, _) = register(&mut state, cid);
    // Wait for the real unregister path to offer the marker. A zero-capacity
    // channel keeps send blocked until recv, and ready does not consume it.
    let (tx, rx) = crossbeam_channel::bounded(0);
    state.clients.get_mut(&cid).unwrap().response_tx = tx.into();
    let broker = std::thread::spawn(move || state.unregister_client(cid));
    let mut select = crossbeam_channel::Select::new();
    select.recv(&rx);
    select.ready_timeout(Duration::from_secs(5)).unwrap();
    let request = || BrokerRequest::Fetch(FetchId::next(), Request::default());
    let during = sender.send(request());
    assert!(matches!(
        rx.recv().unwrap(),
        NetworkToRenderer::RendererUnregistered
    ));
    broker.join().unwrap();
    assert!(during.is_ok());
    assert!(sender.send(request()).is_err());
}

#[test]
fn simultaneous_release_and_start_deadline_expire_exactly_once() {
    let cid = test_client_id();
    let mut state = NetworkProcessState::new(1);
    let (_sender, ordinary) = register(&mut state, cid);
    let (tx, rx) = crate::broker::delivery::channel();
    state.subscribers.insert(cid, Arc::new(tx));
    let id = FetchId::next();
    rx.reserve(id);
    let now = Instant::now();
    state.waiting.push(Pending {
        blocking: None,
        image: None,
        charge: None,
        client: cid,
        id,
        request: Request::default(),
        deadline: Some(now),
    });
    assert_eq!(state.waiting.delay(now), Duration::ZERO);
    assert_eq!(state.parents, 0);
    state.expire_waiting(now);
    state.start_waiting_fetches(&Arc::new(NetClient::default()));
    state.handle_cancel_fetch(cid, id);
    assert_eq!(state.active_workers, 0);
    assert!(matches!(rx.try_recv(),Ok(FetchEvent::NotStarted(actual)) if actual==id));
    assert!(rx.try_recv().is_err() && ordinary.is_empty());
}

#[test]
fn cancellation_and_retirement_drop_all_deadline_entries() {
    let mut queue = Waiting::default();
    let start = Instant::now();
    let deadline = start + Duration::from_millis(75);
    let mut ids = Vec::new();
    for i in 0..4096 {
        let id = FetchId::next();
        let cid = i % 2;
        queue.push(Pending {
            blocking: None,
            image: None,
            charge: None,
            client: cid,
            id,
            request: Request::default(),
            deadline: Some(deadline),
        });
        if cid == 0 {
            ids.push(id);
        }
    }
    assert_eq!(queue.delay(start), Duration::from_millis(75));
    for id in ids.into_iter().rev() {
        assert_eq!(queue.remove(0, id).unwrap().id, id);
    }
    queue.discard(1);
    assert!(queue.is_empty());
    assert_eq!(queue.delay(start), Duration::from_secs(1));
    assert!(queue.expired(deadline).is_none());
    assert!(queue.pop().is_none());
}

#[test]
fn only_the_matching_root_can_enter_and_reuse_a_full_queue() {
    use crate::broker::{issuer::Scope, registry::ClientRegistry};
    let owner = Scope::new(ClientRegistry::default());
    let root = owner.child();
    let other = owner.child();
    let navigation = root.standalone_navigation(&owner).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut state = NetworkProcessState::with_runtime(1, runtime.handle());
    state.broker_limit = 1;
    state.starts = Starts::new(crate::runtime::starts::Pool::new(1));
    state.active_workers = 1;
    let client = Arc::new(NetClient::default());
    let authority = other.standalone_navigation(&owner).unwrap();
    let holder = test_client_id();
    let _holder = register_with_work(
        &mut state,
        holder,
        Arc::new(ClientWork::new(authority.tree_for_test())),
    );
    let id = test_client_id();
    let (_sender, replies) = register_with_work(
        &mut state,
        id,
        Arc::new(ClientWork::new(navigation.tree_for_test())),
    );
    let pending = || Pending {
        blocking: None,
        image: None,
        charge: None,
        client: id,
        id: FetchId::next(),
        request: Request::default(),
        deadline: None,
    };
    for _ in 0..1024 {
        state
            .waiting
            .enqueue(navigation.tree_for_test(), false, pending());
    }
    for key in [None, other.standalone_navigation(&owner)] {
        let item = pending();
        let fetch = item.id;
        state.enqueue(item, key, &client);
        assert!(
            matches!(replies.try_recv(), Ok(NetworkToRenderer::FetchResponse(k, Err(_))) if k == fetch)
        );
    }
    assert_eq!(state.parents, 0);
    assert_eq!(state.starts.registrations(), 0);
    state.handle_request(
        holder,
        BrokerRequest::Scheduled(
            FetchId::next(),
            Request::default(),
            None,
            None,
            None,
            Some(authority),
        ),
        &client,
    );
    assert_eq!(state.parents, 1);
    assert_eq!(state.clients[&holder].started, 0);
    for _ in 0..2 {
        let item = pending();
        let fetch = item.id;
        state.enqueue(item, Some(navigation), &client);
        assert!(state.waiting.contains(id, fetch));
        assert_eq!(state.waiting.len(), 1025);
        state.handle_cancel_fetch(id, fetch);
        assert_eq!(state.waiting.len(), 1024);
    }
}

#[test]
fn waiting_limits_are_per_client_and_release_on_removal() {
    let mut state = NetworkProcessState::new(1);
    state.active_workers = 1;
    let (first, second) = (test_client_id(), test_client_id());
    let (_a, ordinary) = register(&mut state, first);
    let (_b, _) = register(&mut state, second);
    let (tx, rx) = crate::broker::delivery::channel();
    state.subscribers.insert(second, Arc::new(tx));
    let client = Arc::new(NetClient::default());
    let pending = |cid, body| Pending {
        blocking: None,
        image: None,
        charge: None,
        client: cid,
        id: FetchId::next(),
        request: Request {
            body,
            ..Default::default()
        },
        deadline: None,
    };
    for _ in 0..1024 {
        state.enqueue(pending(first, bytes::Bytes::new()), None, &client);
    }
    let mut late = pending(first, bytes::Bytes::new());
    late.deadline = Some(Instant::now());
    state.enqueue(late, None, &client);
    assert!(ordinary.is_empty());
    let excess = pending(first, bytes::Bytes::new());
    let count_id = excess.id;
    state.enqueue(excess, None, &client);
    let big = pending(second, bytes::Bytes::from(vec![0; 64 * 1024 * 1024 + 1]));
    let big_id = big.id;
    state.enqueue(big, None, &client);
    let mut late = pending(second, bytes::Bytes::new());
    let late_id = late.id;
    rx.reserve(late_id);
    late.deadline = Some(Instant::now());
    state.enqueue(late, None, &client);
    assert!(matches!(rx.try_recv(),Ok(FetchEvent::NotStarted(id)) if id == late_id));
    let excess = pending(second, bytes::Bytes::new());
    let body_id = excess.id;
    rx.reserve(body_id);
    state.enqueue(excess, None, &client);
    assert!(
        matches!(ordinary.try_recv(),Ok(NetworkToRenderer::FetchResponse(id,Err(e))) if id==count_id && e == crate::broker::FetchFailure::Network("too many concurrent fetches".into()))
    );
    assert!(
        matches!(rx.try_recv(),Ok(FetchEvent::Response(id,Err(e))) if id==body_id && e == crate::broker::FetchFailure::Network("too many concurrent fetches".into()))
    );
    state.waiting.remove(second, big_id).unwrap();
    state.waiting.pop().unwrap();
    for cid in [first, second] {
        state.enqueue(pending(cid, bytes::Bytes::new()), None, &client);
    }
    assert_eq!(state.waiting.len(), 1025);
    assert!(ordinary.is_empty() && rx.try_recv().is_err());
}

#[test]
fn blocking_deadline_and_cancel_follow_broker_order() {
    let id = FetchId::next();
    for cancel_first in [false, true] {
        let cid = test_client_id();
        let mut state = NetworkProcessState::new(1);
        let (_sender, replies) = register(&mut state, cid);
        let (tx, rx) = crossbeam_channel::bounded(1);
        state.active_workers = 1;
        state.waiting.push(Pending {
            blocking: Some(tx),
            image: None,
            charge: None,
            client: cid,
            id,
            request: Request {
                method: "POST".into(),
                ..Default::default()
            },
            deadline: Some(Instant::now()),
        });
        if cancel_first {
            state.handle_cancel_fetch(cid, id);
        }
        state.active_workers = 0;
        state.start_waiting_fetches(&Arc::new(NetClient::default()));
        state.handle_cancel_fetch(cid, id);
        assert_eq!(state.active_workers, 0);
        assert!(state.waiting.is_empty());
        let expected = if cancel_first {
            "aborted"
        } else {
            "fetch timeout (30s)"
        };
        assert_eq!(rx.try_recv().unwrap().unwrap_err(), expected);
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
        assert!(replies.is_empty());
    }
}

#[test]
fn first_broker_action_settles_a_waiting_subscription() {
    let unread = FetchId::next();
    let id = FetchId::next();
    for retire in [false, true] {
        for cancel_first in [false, true] {
            let cid = test_client_id();
            let mut state = NetworkProcessState::new(1);
            let (_sender, _ordinary) = register(&mut state, cid);
            let (tx, rx) = crate::broker::delivery::channel();
            state.subscribers.insert(cid, Arc::new(tx));
            // The smaller ID would arrive first if retirement relied
            // entirely on the disconnected receiver's ordered fallback.
            if retire {
                rx.reserve(unread);
            }
            rx.reserve(id);
            let now = Instant::now();
            state.waiting.push(Pending {
                blocking: None,
                image: None,
                charge: None,
                client: cid,
                id,
                request: Request::default(),
                deadline: Some(now),
            });
            if cancel_first {
                state.handle_cancel_fetch(cid, id);
            }
            if retire {
                state.unregister_client(cid);
            } else {
                state.expire_waiting(now);
            }
            state.handle_cancel_fetch(cid, id);
            if cancel_first || retire {
                assert!(
                    matches!(rx.try_recv(), Ok(FetchEvent::Response(actual, Err(e))) if actual == id && e == if cancel_first { crate::broker::FetchFailure::Cancelled } else { crate::broker::FetchFailure::Retired })
                );
            } else {
                assert!(
                    matches!(rx.try_recv(), Ok(FetchEvent::NotStarted(actual)) if actual == id)
                );
            }
            if retire {
                // This raw receiver has no registry. Its unsubmitted row
                // observes FIFO disconnection before the client-side check.
                assert!(
                    matches!(rx.try_recv(),Ok(FetchEvent::Response(actual,Err(e))) if actual==unread && e == crate::broker::FetchFailure::Network("aborted".into()))
                );
                assert!(matches!(
                    rx.try_recv(),
                    Err(crossbeam_channel::TryRecvError::Disconnected)
                ));
            }
            assert!(rx.try_recv().is_err() && state.waiting.is_empty());
        }
    }
}

/// Install a real registration but let the test choose the next broker turn.
pub(super) fn registered_renderer(
    state: &mut NetworkProcessState,
) -> (
    crate::broker::NetworkHandle,
    crossbeam_channel::Receiver<NetworkProcessControl>,
) {
    let (tx, rx) = crossbeam_channel::unbounded();
    let timeout = Duration::from_secs(3);
    let registration =
        std::thread::spawn(move || {
            crate::broker::issuer::Scope::new(crate::broker::registry::ClientRegistry::default())
                .issue(&Arc::new(tx), None, "test", timeout)
        });
    state.handle_control(rx.recv_timeout(timeout).unwrap());
    let (renderer, result) = registration.join().unwrap();
    result.unwrap();
    (renderer, rx)
}

#[test]
fn retirement_prevents_assignment_before_the_next_control_turn() {
    let mut state = NetworkProcessState::new(1);
    let (root, _control) = registered_renderer(&mut state);
    let client = Arc::new(NetClient::default());
    state.active_workers = 1;
    let queued = root.fetch_async(Request::default());
    state.drain_requests(&client);
    root.scope.end();
    // No control turn has run, so no unregister marker can have arrived.
    assert_eq!(
        root.fetch_blocking(Request::default()).unwrap_err(),
        "renderer unregistered"
    );
    let late = root.fetch_async(Request::default());
    state.active_workers = 0;
    state.start_waiting_fetches(&client);
    state.drain_requests(&client);
    assert_eq!(state.active_workers, 0);
    assert!(state.waiting.is_empty());
    let replies = root.drain_fetch_responses_only();
    assert!(matches!(replies.as_slice(), [(a,Err(_)),(b,Err(_))] if *a==queued && *b==late));
}

#[test]
fn retirement_rejects_queued_opens_before_the_unregister_turn() {
    let mut state = NetworkProcessState::new(1);
    let (root, control) = registered_renderer(&mut state);
    let (_, port) = crate::ws::ws_command_channel();
    for open in [
        RendererToNetwork::WebSocketOpen {
            conn_id: 1,
            url: "ws://example.org/".parse().unwrap(),
            commands: port,
            protocols: vec![],
            origin: "http://example.org".into(),
        },
        RendererToNetwork::EventSourceOpen {
            conn_id: 2,
            url: "https://example.org/".parse().unwrap(),
            last_event_id: None,
            origin: None,
            with_credentials: false,
        },
    ] {
        assert!(root.send(open));
    }
    root.scope.end();
    state.drain_requests(&Arc::new(NetClient::default()));
    assert!(state.ws_handles.is_empty() && state.sse_handles.is_empty());
    state.handle_control(control.recv_timeout(Duration::from_secs(3)).unwrap());
    assert!(!state.clients.contains_key(&root.client_id()));
    assert!(matches!(
        root.drain_events().as_slice(),
        [
            NetworkToRenderer::WebSocketEvent(1, _),
            NetworkToRenderer::EventSourceEvent(2, SseEvent::FatalError(_))
        ]
    ));
}

#[test]
fn two_releases_restore_one_turn_and_no_stale_index() {
    let mut state = NetworkProcessState::with_runtime(2, crate::runtime::broker().unwrap());
    let cid = test_client_id();
    let (_sender, _rx) = register(&mut state, cid);
    let client = Arc::new(NetClient::default());
    state.clients.get_mut(&cid).unwrap().started = 2;
    state.active_workers = 2;
    let ids = [FetchId::next(), FetchId::next(), FetchId::next()];
    for id in ids {
        state.handle_fetch(cid, id, Request::default(), &client);
    }
    state.release_start(cid);
    state.release_start(cid);
    state.start_waiting_fetches(&client);
    assert_eq!(state.clients[&cid].started, 2);
    assert_eq!(state.waiting.ids(cid).collect::<Vec<_>>(), [ids[2]]);
    state.handle_cancel_fetch(cid, ids[2]);
    assert!(state.waiting.is_empty());
    assert!(state.waiting.pop().is_none());
}

#[test]
fn full_broker_resumes_in_client_order_after_retirement() {
    let mut state = NetworkProcessState::with_runtime(
        MAX_CONCURRENT_FETCHES,
        crate::runtime::broker().unwrap(),
    );
    let client = Arc::new(NetClient::default());
    let ids: [u64; 6] = std::array::from_fn(|_| test_client_id());
    let _handles = ids.map(|id| register(&mut state, id));
    for &id in &ids[..4] {
        for _ in 0..64 {
            state.handle_fetch(id, FetchId::next(), Request::default(), &client);
        }
        assert_eq!(state.clients[&id].started, 64);
    }
    assert_eq!(state.active_workers, 256);
    let (tx, rx) = crate::broker::delivery::channel();
    state.subscribers.insert(ids[4], Arc::new(tx));
    let expired = FetchId::next();
    rx.reserve(expired);
    let deadline = Instant::now() + Duration::from_secs(60);
    state.enqueue(
        Pending {
            blocking: None,
            image: None,
            charge: None,
            client: ids[4],
            id: expired,
            request: Request::default(),
            deadline: Some(deadline),
        },
        None,
        &client,
    );
    assert!(state.waiting.contains(ids[4], expired));
    state.expire_waiting(deadline);
    assert!(matches!(rx.try_recv(),Ok(FetchEvent::NotStarted(id)) if id==expired));
    state.unregister_client(ids[0]);
    for &id in &ids[4..] {
        let fetch = FetchId::next();
        if id == ids[4] {
            rx.reserve(fetch);
        }
        state.handle_fetch(id, fetch, Request::default(), &client);
    }
    assert_eq!(state.waiting.len(), 2);
    for &id in &ids[4..] {
        state.release_start(ids[0]);
        state.start_waiting_fetches(&client);
        assert_eq!(state.clients[&id].started, 1);
        assert_eq!(state.active_workers, 256);
    }
    assert!(matches!(rx.try_recv(),Ok(FetchEvent::Started(id,_)) if id!=expired));
    assert!(std::iter::from_fn(|| rx.try_recv().ok())
        .all(|e| matches!(e,FetchEvent::Response(id,_) if id!=expired)));
}

#[test]
fn retirement_aborts_an_unread_blocking_request() {
    let mut state = NetworkProcessState::new(1);
    let (handle, _control) = registered_renderer(&mut state);
    let (tx, answer) = crossbeam_channel::bounded(1);
    let id = FetchId::next();
    handle
        .scope
        .registry()
        .with_client(handle.client_id(), |dest| {
            dest.blocking.insert(id, tx.clone());
            handle
                .request_tx
                .send(BrokerRequest::Scheduled(
                    id,
                    Request::default(),
                    None,
                    Some(tx),
                    None,
                    None,
                ))
                .unwrap();
        })
        .unwrap();
    handle.scope.end();
    assert_eq!(
        handle
            .wait_for_fetch(id, Instant::now() + Duration::from_secs(5), answer)
            .unwrap_err(),
        "aborted"
    );
    assert!(handle.drain_events().is_empty());
}
