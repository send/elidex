//! Check scheduling before polling any worker, independently of I/O timing.
use super::request_tests::register_with_work;
use super::*;
use crate::broker::{
    issuer::{test_client_id, Scope},
    registry::ClientRegistry,
};

#[test]
fn tree_start_capacity_crosses_brokers() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let client = Arc::new(NetClient::default());
    let tree = test_client_id();
    let mut x = NetworkProcessState::with_runtime(MAX_CONCURRENT_FETCHES, runtime.handle());
    let mut y = NetworkProcessState::with_runtime(MAX_CONCURRENT_FETCHES, runtime.handle());
    let mut handles = Vec::new();
    for _ in 0..4 {
        let id = test_client_id();
        handles.push(register_with_work(
            &mut x,
            id,
            Arc::new(ClientWork::new(tree)),
        ));
        assert_eq!(x.clients[&id].work.tree, tree);
        for _ in 0..64 {
            x.handle_fetch(id, FetchId::next(), Request::default(), &client);
        }
    }
    assert_eq!(x.active_workers, 256);
    let id = test_client_id();
    handles.push(register_with_work(
        &mut y,
        id,
        Arc::new(ClientWork::new(tree)),
    ));
    assert_eq!(y.clients[&id].work.tree, tree);
    let (tx, rx) = crate::broker::delivery::channel();
    y.subscribers.insert(id, Arc::new(tx));
    let key = FetchId::next();
    rx.reserve(key);
    y.handle_fetch(id, key, Request::default(), &client);
    assert!(y.waiting.contains(id, key));
    assert!(rx.try_recv().is_err());
    let other = test_client_id();
    handles.push(register_with_work(
        &mut y,
        other,
        Arc::new(ClientWork::new(other)),
    ));
    y.handle_fetch(other, FetchId::next(), Request::default(), &client);
    assert_eq!(y.clients[&other].started, 1);
}

#[test]
fn root_start_outside_local_limits() {
    let client = Arc::new(NetClient::with_config(crate::NetClientConfig {
        transport: crate::TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    }));
    let timeout = Duration::from_secs(5);
    for client_full in [true, false] {
        let owner = Scope::new(ClientRegistry::default());
        let root = owner.child();
        let key = root.standalone_navigation(&owner).unwrap();
        let mut state = NetworkProcessState::new(1);
        let (tx, control) = crossbeam_channel::unbounded();
        let registration =
            std::thread::spawn(move || root.issue(&Arc::new(tx), None, "test", timeout));
        state.handle_control(control.recv_timeout(timeout).unwrap());
        let (handle, result) = registration.join().unwrap();
        result.unwrap();
        let id = handle.client_id();
        assert_eq!(state.clients[&id].work.tree, key.tree_for_test());
        state.starts = Starts::new(crate::runtime::starts::Pool::new(2));
        state.broker_limit = if client_full { 2 } else { 1 };
        state.active_workers = 1;
        state.clients.get_mut(&id).unwrap().started = usize::from(client_full);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let request = Request {
            method: "GET".into(),
            url: format!("http://{}/", listener.local_addr().unwrap())
                .parse()
                .unwrap(),
            ..Request::default()
        };
        let fetch = FetchId::next();
        let caller =
            std::thread::spawn(move || handle.submit_blocking(fetch, request, timeout, Some(key)));
        {
            let mut sel = crossbeam_channel::Select::new();
            state.requests.listen(&mut sel);
            sel.ready_timeout(timeout).unwrap();
        }
        state.drain_requests(&client);
        assert_eq!(state.parents, 1);
        assert!(!state.waiting.contains(id, fetch));
        let (sent, received) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write};
            let (mut socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&socket);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(line.starts_with("GET / "));
            while line != "\r\n" {
                line.clear();
                assert!(reader.read_line(&mut line).unwrap() > 0);
            }
            sent.send(()).unwrap();
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .unwrap();
        });
        received.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(caller.join().unwrap().unwrap().status, 200);
        state
            .released_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
    }
}

fn veto(state: &mut NetworkProcessState, id: u64, client: &Arc<NetClient>) -> FetchId {
    let key = FetchId::next();
    state.handle_request(
        id,
        BrokerRequest::Scheduled(
            key,
            Request::default(),
            None,
            None,
            Some(crate::broker::admission::ImageStart::expired_fixture()),
            None,
        ),
        client,
    );
    key
}

#[test]
fn a_veto_consumes_one_client_and_tree_turn() {
    for same_tree in [true, false] {
        let mut state = NetworkProcessState::new(1);
        state.active_workers = 1;
        let a = test_client_id();
        let b = test_client_id();
        let _first = request_tests::register(&mut state, a);
        let _second = register_with_work(
            &mut state,
            b,
            Arc::new(ClientWork::new(if same_tree { a } else { b })),
        );
        let client = Arc::new(NetClient::default());
        let (tx, rx) = crate::broker::delivery::channel();
        state.subscribers.insert(a, Arc::new(tx));
        let key = veto(&mut state, a, &client);
        rx.reserve(key);
        if !same_tree {
            for _ in 1..128 {
                veto(&mut state, a, &client);
            }
        }
        let last = FetchId::next();
        state.handle_fetch(a, last, Request::default(), &client);
        state.handle_fetch(b, FetchId::next(), Request::default(), &client);
        state.active_workers = 0;
        state.starts_left = TURN_LIMIT;
        state.start_waiting_fetches(&client);
        assert!(matches!(rx.try_recv(),Ok(FetchEvent::NotStarted(id)) if id==key));
        assert_eq!(state.clients[&b].started, 1);
        assert_eq!(state.starts_left, TURN_LIMIT - 2);
        assert!(state.waiting.contains(a, last));
        if !same_tree {
            for _ in 0..TURN_LIMIT {
                veto(&mut state, a, &client);
            }
        }
        let (released, class) = state
            .released_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert_eq!((released, class), (b, Class::Ordinary));
        state.release_start(released);
        let (_tx, control) = crossbeam_channel::unbounded();
        let before = state.waiting.len();
        assert!(state.turn(&control, &client));
        if same_tree {
            assert_eq!(state.clients[&a].started, 1);
        } else {
            assert_eq!(before - state.waiting.len(), TURN_LIMIT);
            assert_eq!(state.starts_left, 0);
        }
    }
}

#[test]
fn a_full_veto_slice_resumes_before_admission_but_after_shutdown_control() {
    for during_enqueue in [false, true] {
        for shutdown in [false, true] {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap();
            let mut state = NetworkProcessState::with_runtime(1, runtime.handle());
            state.broker_limit = 1;
            state.active_workers = 1;
            let client = Arc::new(NetClient::default());
            let a = test_client_id();
            let (sender, replies) = request_tests::register(&mut state, a);
            state.clients.get_mut(&a).unwrap().started = 1;
            for _ in 0..TURN_LIMIT {
                veto(&mut state, a, &client);
            }
            let big = FetchId::next();
            state.handle_fetch(
                a,
                big,
                Request {
                    body: bytes::Bytes::from(vec![0; 64 * 1024 * 1024]),
                    ..Request::default()
                },
                &client,
            );
            assert!(state.waiting.full(a));
            let (tx, control) = crossbeam_channel::unbounded();
            state.release_start(a);
            let b = test_client_id();
            let (other, _rx2) = request_tests::register(&mut state, b);
            let get = FetchId::next();
            let send_get = || {
                sender
                    .send(BrokerRequest::Fetch(
                        get,
                        Request {
                            method: "GET".into(),
                            ..Request::default()
                        },
                    ))
                    .unwrap();
            };
            if during_enqueue {
                state.clients.get_mut(&b).unwrap().started = 1;
                other
                    .send(BrokerRequest::Fetch(FetchId::next(), Request::default()))
                    .unwrap();
                send_get();
            }
            assert!(state.turn(&control, &client));
            assert_eq!(state.starts_left, 0);
            assert!(state.waiting.contains(a, big));
            assert!(replies.is_empty());
            assert!(!state.waiting.contains(a, get));
            if !during_enqueue {
                send_get();
            }
            if shutdown {
                tx.send(NetworkProcessControl::Shutdown).unwrap();
            }
            assert_eq!(state.turn(&control, &client), !shutdown);
            assert_eq!(state.parents, usize::from(!shutdown));
            assert!(!state.waiting.contains(a, big));
            assert_eq!(state.waiting.contains(a, get), !shutdown);
        }
    }
}

#[test]
fn a_blocked_tree_is_queried_once_per_scan_and_rejoins_after_local_release() {
    use crate::runtime::starts::{Candidate, Pool};
    let pool = Pool::new(1);
    let mut owner = Starts::new(pool.clone());
    let mut runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut state = NetworkProcessState::with_runtime(1, runtime.handle());
    state.starts = Starts::new(pool.clone());
    state.broker_limit = 1;
    let client = Arc::new(NetClient::default());
    let a = test_client_id();
    let b = test_client_id();
    let _a = request_tests::register(&mut state, a);
    let _b = request_tests::register(&mut state, b);
    let key = Candidate {
        tree: b,
        class: Class::Ordinary,
    };
    let mut held = Some(owner.acquire(key).unwrap());
    state.starts_left = 0;
    let first = FetchId::next();
    let second = FetchId::next();
    for id in [first, second] {
        state.handle_fetch(b, id, Request::default(), &client);
    }
    for _ in 0..TURN_LIMIT - 1 {
        veto(&mut state, a, &client);
    }
    state.handle_fetch(a, FetchId::next(), Request::default(), &client);
    state.starts_left = TURN_LIMIT;
    let mut calls = 0;
    state.start_waiting_with(&client, || {
        calls += 1;
        if calls == TURN_LIMIT + 1 {
            assert_eq!(pool.counts(Some(b)), (1, 0, 1));
            drop(held.take());
            assert_eq!(pool.counts(Some(b)), (1, 1, 0));
        }
        Instant::now()
    });
    assert_eq!(state.starts.queries[&b], 1);
    assert_eq!(state.clients[&a].started, 1);
    assert_eq!(pool.counts(Some(b)), (0, 0, 0));
    let again = owner.acquire(key).unwrap();
    drop(runtime);
    let (id, class) = state
        .released_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    assert_eq!((id, class), (a, Class::Ordinary));
    state.release_start(id);
    runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    state.runtime = runtime.handle().clone();
    state.starts_left = TURN_LIMIT;
    state.start_waiting_fetches(&client);
    assert_eq!(state.starts.queries[&b], 2);
    state.handle_cancel_fetch(b, first);
    assert_eq!(pool.counts(Some(b)), (1, 0, 1));
    drop(again);
    assert!(state.starts.has_grant());
    state.start_waiting_fetches(&client);
    assert!(!state.waiting.contains(b, second));
    assert_eq!(state.clients[&b].started, 1);
    drop(runtime);
    assert_eq!(pool.counts(Some(b)), (0, 0, 0));
}

#[test]
fn a_broker_with_both_grants_starts_the_ordinary_head() {
    use crate::runtime::starts::{Candidate, Pool};
    let owner = Scope::new(ClientRegistry::default());
    let navigation = owner.child().standalone_navigation(&owner).unwrap();
    let tree = navigation.tree_for_test();
    let pool = Pool::new(1);
    let mut holder = Starts::new(pool.clone());
    let normal = holder
        .acquire(Candidate {
            tree,
            class: Class::Ordinary,
        })
        .unwrap();
    let extra = holder
        .acquire(Candidate {
            tree,
            class: Class::Navigation,
        })
        .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut state = NetworkProcessState::with_runtime(1, runtime.handle());
    state.broker_limit = 1;
    state.starts = Starts::new(pool.clone());
    let id = test_client_id();
    let _registration = register_with_work(&mut state, id, Arc::new(ClientWork::new(tree)));
    let client = Arc::new(NetClient::default());
    let head = FetchId::next();
    let root = FetchId::next();
    state.handle_fetch(id, head, Request::default(), &client);
    state.handle_request(
        id,
        BrokerRequest::Scheduled(root, Request::default(), None, None, None, Some(navigation)),
        &client,
    );
    assert_eq!(state.starts.registrations(), 2);
    state.waiting.before_root = Some((normal, extra));
    state.starts_left = 1;
    state.start_waiting_fetches(&client);
    assert_eq!(state.clients[&id].started, 1);
    assert_eq!(pool.counts(None), (0, 0, 0));
    assert!(state.waiting.contains(id, root));
    assert!(!state.waiting.contains(id, head));
    drop(runtime);
    assert_eq!(pool.counts(Some(tree)), (0, 0, 0));
}

#[test]
fn only_failures_after_selection_advance_the_client_turn() {
    enum Removal {
        Sweep,
        Cancel,
        Expire,
        Conflict,
    }
    for removal in [
        Removal::Sweep,
        Removal::Cancel,
        Removal::Expire,
        Removal::Conflict,
    ] {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut state = NetworkProcessState::with_runtime(1, runtime.handle());
        state.broker_limit = 1;
        let pool = crate::runtime::starts::Pool::new(1);
        state.starts = Starts::new(pool.clone());
        let client = Arc::new(NetClient::default());
        let first = test_client_id();
        let peer = test_client_id();
        let _first = request_tests::register(&mut state, first);
        let _peer = register_with_work(&mut state, peer, Arc::new(ClientWork::new(first)));
        let (publisher, events) = crate::broker::delivery::channel();
        state.subscribers.insert(first, Arc::new(publisher));
        let lost = FetchId::next();
        let next = FetchId::next();
        let other = FetchId::next();
        events.reserve(lost);
        events.reserve(next);
        let now = Instant::now();
        let deadline = now + Duration::from_secs(60);
        state.starts_left = 0;
        state.handle_request(
            first,
            BrokerRequest::Scheduled(lost, Request::default(), Some(deadline), None, None, None),
            &client,
        );
        state.handle_fetch(first, next, Request::default(), &client);
        state.handle_fetch(peer, other, Request::default(), &client);
        match removal {
            Removal::Cancel => state.handle_cancel_fetch(first, lost),
            Removal::Conflict => {
                state.clients[&first]
                    .work
                    .start(Operation::Fetch(lost))
                    .unwrap();
            }
            _ => {}
        }
        state.starts_left = TURN_LIMIT;
        let mut tick = 0;
        state.start_waiting_with(&client, || {
            tick += 1;
            if matches!(removal, Removal::Sweep)
                || (matches!(removal, Removal::Expire) && tick >= 2)
            {
                deadline
            } else {
                now
            }
        });
        match removal {
            Removal::Cancel | Removal::Conflict => {
                assert!(
                    matches!(events.try_recv(),Ok(FetchEvent::Response(id,Err(_))) if id==lost)
                );
            }
            _ => assert!(matches!(events.try_recv(),Ok(FetchEvent::NotStarted(id)) if id==lost)),
        }
        let consumed = matches!(removal, Removal::Expire | Removal::Conflict);
        let (early, late) = if consumed {
            (peer, first)
        } else {
            (first, peer)
        };
        assert_eq!(state.starts_left, TURN_LIMIT - 1 - usize::from(consumed));
        assert_eq!(state.clients[&early].started, 1);
        assert_eq!(pool.counts(Some(first)), (1, 0, 0));
        drop(runtime);
        assert_eq!(
            state.released_rx.try_recv().unwrap(),
            (early, Class::Ordinary)
        );
        state.release_start(early);
        let second = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        state.runtime = second.handle().clone();
        state.start_waiting_fetches(&client);
        assert_eq!(state.clients[&late].started, 1);
        assert!(state.waiting.is_empty());
        drop(second);
        assert_eq!(pool.counts(Some(first)), (0, 0, 0));
    }
}
