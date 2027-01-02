//! Drive the broker's actual idle select without periodic cleanup.
use super::*;
use crate::broker::{delivery, issuer::test_client_id, requests::RequestSender};
use crate::runtime::{budget::PROCESS, starts::Pool, Probe};
use crossbeam_channel::{unbounded, Receiver, Sender};

const WAIT: Duration = Duration::from_secs(5);

struct Peer {
    id: u64,
    sender: RequestSender,
    events: delivery::Deliveries,
    control: Sender<NetworkProcessControl>,
    idle: Receiver<(usize, usize, usize)>,
    probes: Receiver<Probe>,
    done: Receiver<()>,
}

impl Peer {
    fn new(pool: &Arc<Pool>, tree: u64) -> Self {
        let mut state = NetworkProcessState::new(1);
        state.starts = Starts::new(pool.clone());
        let id = test_client_id();
        let (sender, replies) =
            request_tests::register_with_work(&mut state, id, Arc::new(ClientWork::new(tree)));
        let (tx, events) = delivery::channel();
        state.subscribers.insert(id, Arc::new(tx));
        let (control, rx) = unbounded();
        let (tx, idle) = unbounded();
        state.idle = Some(tx);
        let (tx, probes) = unbounded();
        state.probe = Some(tx);
        let (end, done) = unbounded();
        let client = Arc::new(NetClient::with_config(crate::NetClientConfig {
            transport: crate::TransportConfig {
                allow_private_ips: true,
                ..Default::default()
            },
            ..Default::default()
        }));
        std::thread::spawn(move || {
            run_broker(&mut state, &rx, &client);
            drop((state, replies));
            let _ = end.send(());
        });
        Self {
            id,
            sender,
            events,
            control,
            idle,
            probes,
            done,
        }
    }

    fn submit(&self, request: Request) -> FetchId {
        let id = FetchId::next();
        self.events.reserve(id);
        self.sender.send(BrokerRequest::Fetch(id, request)).unwrap();
        id
    }

    fn parked(&self, expected: (usize, usize, usize)) {
        let until = Instant::now() + WAIT;
        while self.idle.recv_deadline(until).unwrap() != expected {}
    }

    fn stop(self) {
        self.control.send(NetworkProcessControl::Shutdown).unwrap();
        self.done.recv_timeout(WAIT).unwrap();
    }
}

#[test]
fn final_lookup_release_wakes_the_first_live_broker() {
    for withdraw in [false, true] {
        let pool = Pool::new(1);
        let tree = test_client_id();
        let x = Peer::new(&pool, tree);
        let owner = x.id;
        let fetch = x.submit(Request {
            method: "POST".into(),
            url: "http://localhost:1/".parse().unwrap(),
            body: bytes::Bytes::from_static(b"abc"),
            ..Default::default()
        });
        let Probe::Lookup(release) = x.probes.recv_timeout(WAIT).unwrap() else {
            panic!("expected lookup")
        };
        assert!(matches!(x.events.try_recv(),Ok(FetchEvent::Started(id,_)) if id==fetch));
        let (count, bytes, metadata) = PROCESS.client_usage(owner);
        assert_eq!((count, bytes), (1, 3));
        assert!(metadata > 0);
        let gone = withdraw.then(|| {
            let peer = Peer::new(&pool, tree);
            peer.submit(Request::default());
            peer.parked((0, 0, 1));
            peer
        });
        let y = Peer::new(&pool, tree);
        let next = y.submit(Request::default());
        y.parked((0, 0, 1));
        assert_eq!(pool.counts(Some(tree)), (1, 0, 1 + usize::from(withdraw)));
        x.sender
            .send(BrokerRequest::Message(RendererToNetwork::CancelFetch(
                fetch,
            )))
            .unwrap();
        assert!(
            matches!(x.events.recv_timeout(WAIT),Ok(FetchEvent::Response(id,Err(_))) if id==fetch)
        );
        x.parked((0, 1, 0));
        assert_eq!(PROCESS.client_usage(owner), (1, 0, 0));
        x.stop();
        if let Some(peer) = gone {
            peer.stop();
        }
        assert_eq!(pool.counts(Some(tree)), (1, 0, 1));
        assert_eq!(PROCESS.client_usage(owner), (1, 0, 0));
        assert!(y.events.try_recv().is_err());
        release.send(()).unwrap();
        assert!(matches!(y.events.recv_timeout(WAIT),Ok(FetchEvent::Started(id,_)) if id==next));
        assert_eq!(PROCESS.client_usage(owner), (0, 0, 0));
        assert!(matches!(y.events.recv_timeout(WAIT),Ok(FetchEvent::Response(id,_)) if id==next));
        y.parked((0, 0, 0));
        assert!(y.events.try_recv().is_err());
        assert_eq!(PROCESS.client_usage(y.id), (0, 0, 0));
        assert_eq!(pool.counts(Some(tree)), (0, 0, 0));
        y.stop();
    }
}

fn parked_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
}

fn finish(
    state: &mut NetworkProcessState,
    runtime: &mut tokio::runtime::Runtime,
    id: u64,
    client: &Arc<NetClient>,
) {
    drop(std::mem::replace(runtime, parked_runtime()));
    state.runtime = runtime.handle().clone();
    assert_eq!(
        state.released_rx.recv_timeout(WAIT).unwrap(),
        (id, Class::Ordinary)
    );
    state.release_start(id);
    state.start_waiting_fetches(client);
}

#[test]
fn alternating_full_brokers_progress_when_either_source_stops() {
    use crate::broker::{issuer::Scope, registry::ClientRegistry};
    for stop_a in [true, false] {
        let owner = Scope::new(ClientRegistry::default());
        let root = owner.child().standalone_navigation(&owner).unwrap();
        let tree = root.tree_for_test();
        let pool = Pool::new(1);
        let client = Arc::new(NetClient::default());
        let mut left = parked_runtime();
        let mut right = parked_runtime();
        let mut local = NetworkProcessState::with_runtime(1, left.handle());
        let mut remote = NetworkProcessState::with_runtime(1, right.handle());
        let (source, sibling, producer) = (test_client_id(), test_client_id(), test_client_id());
        let _a = request_tests::register(&mut local, source);
        for state in [&mut local, &mut remote] {
            state.broker_limit = 1;
            state.starts = Starts::new(pool.clone());
        }
        let _b =
            request_tests::register_with_work(&mut local, sibling, Arc::new(ClientWork::new(tree)));
        let _c = request_tests::register_with_work(
            &mut remote,
            producer,
            Arc::new(ClientWork::new(tree)),
        );
        let (tx, events) = delivery::channel();
        local.subscribers.insert(sibling, Arc::new(tx));
        local.handle_fetch(source, FetchId::next(), Request::default(), &client);
        remote.handle_fetch(producer, FetchId::next(), Request::default(), &client);
        let waiting = FetchId::next();
        events.reserve(waiting);
        local.handle_fetch(sibling, waiting, Request::default(), &client);
        for _ in 0..4 {
            let next = FetchId::next();
            let peer = FetchId::next();
            local.handle_fetch(source, next, Request::default(), &client);
            remote.handle_fetch(producer, peer, Request::default(), &client);
            assert!(
                local.waiting.contains(source, next) && remote.waiting.contains(producer, peer)
            );
            let id = FetchId::next();
            events.reserve(id);
            local.runtime = crate::runtime::broker().unwrap().clone();
            local.handle_request(
                sibling,
                BrokerRequest::Scheduled(id, Request::default(), None, None, None, Some(root)),
                &client,
            );
            assert!(matches!(events.recv_timeout(WAIT),Ok(FetchEvent::Started(k,_)) if k==id));
            assert!(matches!(events.recv_timeout(WAIT),Ok(FetchEvent::Response(k,_)) if k==id));
            assert_eq!(
                local.released_rx.recv_timeout(WAIT).unwrap(),
                (sibling, Class::Navigation)
            );
            assert_eq!(pool.counts(None), (0, 0, 0));
            finish(&mut local, &mut left, source, &client);
            assert_eq!(local.starts.registrations(), 0);
            assert_eq!(local.clients[&source].started, 1);
            assert!(!local.waiting.contains(source, next));
            finish(&mut remote, &mut right, producer, &client);
            assert!(!remote.waiting.contains(producer, peer));
            assert_eq!(remote.clients[&producer].started, 1);
            assert_eq!(pool.counts(Some(tree)), (1, 0, 0));
        }
        if stop_a {
            finish(&mut local, &mut left, source, &client);
            assert_eq!(pool.counts(Some(tree)), (1, 0, 1));
            finish(&mut remote, &mut right, producer, &client);
            assert!(local.starts.has_grant());
            local.start_waiting_fetches(&client);
        } else {
            finish(&mut remote, &mut right, producer, &client);
            finish(&mut local, &mut left, source, &client);
        }
        assert!(matches!(events.try_recv(),Ok(FetchEvent::Started(k,_)) if k==waiting));
        finish(&mut local, &mut left, sibling, &client);
        assert_eq!(pool.counts(Some(tree)), (0, 0, 0));
        assert_eq!(pool.counts(Some(source)), (0, 0, 0));
    }
}

#[test]
fn a_parked_queue_only_bypasses_ordinary_work_for_its_own_root() {
    use crate::broker::{admission::ImageStart, issuer::Scope, registry::ClientRegistry};
    use crate::runtime::starts::Candidate;
    let owner = Scope::new(ClientRegistry::default());
    let root = owner.child().standalone_navigation(&owner).unwrap();
    let foreign = owner.child().standalone_navigation(&owner).unwrap();
    let tree = root.tree_for_test();
    let pool = Pool::new(1);
    let mut holder = Starts::new(pool.clone());
    let held = holder
        .acquire(Candidate {
            tree,
            class: Class::Ordinary,
        })
        .unwrap();
    let peer = Peer::new(&pool, tree);
    let mut order = Vec::new();
    for (path, image, authority) in [
        ("image", Some(ImageStart::live_fixture()), None),
        ("script", None, None),
        ("frame1", None, None),
        ("frame2", None, Some(foreign)),
        ("reload", None, Some(root)),
    ] {
        let id = FetchId::next();
        peer.events.reserve(id);
        let request = Request {
            url: format!("data:text/plain,{path}").parse().unwrap(),
            method: "GET".into(),
            ..Default::default()
        };
        peer.sender
            .send(BrokerRequest::Scheduled(
                id, request, None, None, image, authority,
            ))
            .unwrap();
        order.push(id);
        if path == "image" {
            peer.parked((0, 0, 1));
        }
    }
    let check = |expected| {
        assert!(
            matches!(peer.events.recv_timeout(WAIT),Ok(FetchEvent::Started(k,_)) if k==expected)
        );
        assert!(
            matches!(peer.events.recv_timeout(WAIT),Ok(FetchEvent::Response(k,_)) if k==expected)
        );
    };
    check(order.pop().unwrap());
    assert_eq!(pool.counts(Some(tree)), (1, 0, 1));
    drop(held);
    for id in order {
        check(id);
    }
    peer.stop();
    assert_eq!(pool.counts(Some(tree)), (0, 0, 0));
    assert_eq!(pool.counts(None), (0, 0, 0));
}

#[test]
fn independent_renderers_use_their_own_ordinary_slots() {
    let runtime = parked_runtime();
    let mut state = NetworkProcessState::with_runtime(1, runtime.handle());
    let pool = Pool::new(1);
    state.starts = Starts::new(pool.clone());
    let (tab, _tab_control) = request_tests::registered_renderer(&mut state);
    let (worker, _worker_control) = request_tests::registered_renderer(&mut state);
    let tab_tree = state.clients[&tab.client_id()].work.tree;
    let worker_tree = state.clients[&worker.client_id()].work.tree;
    assert_ne!(tab_tree, worker_tree);
    let client = Arc::new(NetClient::default());
    let _tab_request = tab.fetch_async(Request::default());
    let _worker_request = worker.fetch_async(Request::default());
    state.drain_requests(&client);
    for tree in [tab_tree, worker_tree] {
        assert_eq!(pool.counts(Some(tree)), (1, 0, 0));
    }
    assert_eq!(pool.counts(None), (0, 0, 0));
    assert_eq!(state.parents, 2);
    drop(runtime);
    for tree in [tab_tree, worker_tree] {
        assert_eq!(pool.counts(Some(tree)), (0, 0, 0));
    }
}

#[test]
fn discarded_request_bodies_can_reenter_registration_and_accounting() {
    struct Owner {
        scope: crate::broker::issuer::Scope,
        id: u64,
        observed: Sender<(usize, u64, u64)>,
    }
    impl AsRef<[u8]> for Owner {
        fn as_ref(&self) -> &[u8] {
            b"body"
        }
    }
    impl Drop for Owner {
        fn drop(&mut self) {
            let _ = self.scope.registry().live(self.id);
            let _ = self.observed.send(PROCESS.client_usage(self.id));
        }
    }
    for lost_notice in [false, true] {
        let (observed, rx) = unbounded();
        let task = std::thread::spawn(move || {
            let mut state = NetworkProcessState::new(1);
            let (handle, _control) = request_tests::registered_renderer(&mut state);
            let id = handle.client_id();
            if lost_notice {
                state.requests.disconnect_ready();
            }
            let body = bytes::Bytes::from_owner(Owner {
                scope: handle.scope.clone(),
                id,
                observed,
            });
            let _fetch = handle.fetch_async(Request {
                body,
                ..Default::default()
            });
            assert_eq!(PROCESS.client_usage(id), (0, 0, 0));
            state.unregister_client(id);
        });
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), (0, 0, 0));
        task.join().unwrap();
    }
}
