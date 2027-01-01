//! One real worker held at an async gate makes admission order observable.
use super::*;
use crate::broker::handle::spawn_network_process_with_limit;
use crossbeam_channel::{RecvTimeoutError, TryRecvError};
use std::time::Instant;
const WAIT: Duration = Duration::from_secs(5);

fn blocked() -> (
    NetworkProcessHandle,
    crate::broker::NetworkRoot,
    NetworkHandle,
    FetchSubscription,
    FetchId,
    tokio::sync::oneshot::Sender<()>,
) {
    let (entered_tx, entered) = std::sync::mpsc::channel();
    let (release, release_rx) = tokio::sync::oneshot::channel();
    let mut client = test_client();
    client.add_middleware(Box::new(PanicMiddleware));
    *client.assignment_gate.get_mut().unwrap() = Some((entered_tx, release_rx));
    let broker = spawn_network_process_with_limit(client, 1).unwrap();
    let (owner, root) = broker.create_root();
    let sub = root.subscribe_fetches(WAIT).unwrap();
    let gate = sub
        .submit(
            Request {
                method: "GET".into(),
                url: "http://127.0.0.1:1/gate".parse().unwrap(),
                ..Default::default()
            },
            None,
        )
        .unwrap();
    entered.recv_timeout(WAIT).unwrap();
    assert!(matches!(sub.try_recv(),Ok(FetchEvent::Started(id,_)) if id==gate));
    (broker, owner, root, sub, gate, release)
}

#[test]
fn full_worker_expires_cancels_and_retires_without_another_wakeup() {
    let (broker, owner, root, sub, gate, release) = blocked();
    let other = root.subscribe_fetches(WAIT).unwrap();
    assert!(matches!(other.try_recv(), Err(TryRecvError::Empty)));
    let mut select = crossbeam_channel::Select::new();
    let index = sub.register(&mut select);
    let deadline = Instant::now() + Duration::from_millis(60);
    let waiting = sub.submit(Request::default(), None).unwrap();
    let expired = sub.submit(Request::default(), Some(deadline)).unwrap();
    assert_eq!(select.ready_timeout(WAIT).unwrap(), index);
    assert!(matches!(sub.try_recv(),Ok(FetchEvent::NotStarted(id)) if id==expired));
    assert!(Instant::now() >= deadline);
    assert!(sub.cancel(expired));
    assert!(sub.cancel(waiting));
    assert!(sub.cancel(waiting));
    assert!(
        matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Response(id,Err(reason))) if id==waiting && reason==crate::broker::FetchFailure::Cancelled)
    );
    assert!(sub.cancel(gate));
    assert!(
        matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Response(id,Err(reason))) if id==gate && reason==crate::broker::FetchFailure::Cancelled)
    );
    sub.submit(Request::default(), Some(Instant::now() + WAIT))
        .unwrap();
    owner.end();
    assert!(matches!(
        other.recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected)
    ));
    assert!(matches!(
        other.submit(Request::default(), None),
        Err(SendFailed(_))
    ));
    assert!(matches!(other.try_recv(), Err(TryRecvError::Disconnected)));
    assert!(matches!(
        root.subscribe_fetches(WAIT),
        Err(RegistrationError::Disconnected)
    ));
    drop(release);
    broker.shutdown();
}

#[test]
fn more_than_sixty_five_requests_rotate_before_backlog_drains() {
    use std::io::{Read, Write};
    let (broker, _owner, root, sub, gate, release) = blocked();
    let other = root.subscribe_fetches(WAIT).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let request = Request {
        method: "GET".into(),
        url: format!("http://{}/", listener.local_addr().unwrap())
            .parse()
            .unwrap(),
        ..Default::default()
    };
    let server = std::thread::spawn(move || {
        for _ in 0..72 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0; 1024];
            assert!(stream.read(&mut buf).unwrap() > 0);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .unwrap();
        }
    });
    let ids: Vec<_> = (0..70)
        .map(|_| sub.submit(request.clone(), None).unwrap())
        .collect();
    let one = other.submit(request.clone(), None).unwrap();
    let ordinary = root.fetch_async(request);
    let consume = |stream: &FetchSubscription, id| {
        let FetchEvent::Started(actual, at) = stream.recv_timeout(WAIT).unwrap() else {
            panic!("expected assignment")
        };
        assert_eq!(actual, id);
        assert!(
            matches!(stream.recv_timeout(WAIT),Ok(FetchEvent::Response(actual,Ok(response))) if actual==id && response.body.as_ref()==b"ok")
        );
        at
    };
    let next = consume(&other, one);
    assert!(
        matches!(root.recv_test(WAIT),Ok(NetworkToRenderer::FetchResponse(id,Ok(_))) if id==ordinary)
    );
    assert!(matches!(
        sub.try_recv(),
        Err(crossbeam_channel::TryRecvError::Empty)
    ));
    assert!(sub.cancel(gate));
    assert!(matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Response(id,Err(_))) if id==gate));
    drop(release);
    assert!(next <= consume(&sub, ids[0]));
    consume(&sub, ids[1]);
    for id in ids.into_iter().skip(2) {
        consume(&sub, id);
    }
    server.join().unwrap();
    broker.shutdown();
    assert!(matches!(
        sub.recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected)
    ));
}

#[test]
fn buffered_start_then_immediate_response_precede_disconnect() {
    let broker = spawn_network_process(test_client());
    let root = broker.create_renderer_handle();
    let sub = root.subscribe_fetches(WAIT).unwrap();
    let id = sub
        .submit(Request::default(), Some(Instant::now() + WAIT))
        .unwrap();
    let mut select = crossbeam_channel::Select::new();
    let index = sub.register(&mut select);
    assert_eq!(select.ready_timeout(WAIT).unwrap(), index);
    let mut select = crossbeam_channel::Select::new();
    let index = sub.register(&mut select);
    assert_eq!(select.ready_timeout(WAIT).unwrap(), index);
    assert!(matches!(sub.try_recv(),Ok(FetchEvent::Started(actual,_)) if actual==id));
    assert_eq!(select.ready_timeout(WAIT).unwrap(), index);
    broker.shutdown();
    assert!(matches!(sub.try_recv(),Ok(FetchEvent::Response(actual,Err(_))) if actual==id));
    assert!(matches!(
        sub.recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected)
    ));
}

#[test]
fn panic_after_assignment_finishes_once_and_releases_the_only_slot() {
    let (broker, _owner, root, sub, gate, release) = blocked();
    assert!(sub.cancel(gate));
    release.send(()).unwrap();
    assert!(matches!(sub.recv_timeout(WAIT), Ok(FetchEvent::Response(id, Err(_))) if id == gate));
    let request = Request {
        method: "GET".into(),
        url: "http://127.0.0.1:1/panic".parse().unwrap(),
        ..Default::default()
    };
    let id = sub.submit(request.clone(), None).unwrap();
    assert!(matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Started(actual,_)) if actual==id));
    assert!(
        matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Response(actual,Err(reason))) if actual==id && reason == crate::broker::FetchFailure::Network("fetch worker stopped".into()))
    );
    assert!(sub.cancel(id));
    let ordinary = root.fetch_async(request);
    assert!(
        matches!(root.recv_test(WAIT),Ok(NetworkToRenderer::FetchResponse(actual,Err(reason))) if actual==ordinary && reason == crate::broker::FetchFailure::Network("fetch worker stopped".into()))
    );
    assert!(root.cancel_fetch(ordinary));
    let barrier = root.fetch_async(Request::default());
    assert!(
        matches!(root.recv_test(WAIT),Ok(NetworkToRenderer::FetchResponse(actual,_)) if actual==barrier)
    );
    broker.shutdown();
    assert!(matches!(
        sub.recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected)
    ));
}

#[test]
fn blocking_timeout_withdraws_a_queued_post() {
    let (entered_tx, entered) = std::sync::mpsc::channel();
    let (release, release_rx) = tokio::sync::oneshot::channel();
    let mut client = test_client();
    *client.assignment_gate.get_mut().unwrap() = Some((entered_tx, release_rx));
    let broker = spawn_network_process_with_limit(client, 1).unwrap();
    let root = broker.create_renderer_handle();
    let gate = root.fetch_async(Request {
        method: "GET".into(),
        url: "http://127.0.0.1:1/gate".parse().unwrap(),
        ..Default::default()
    });
    entered.recv_timeout(WAIT).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let request = Request {
        method: "POST".into(),
        url: format!("http://{}/post", listener.local_addr().unwrap())
            .parse()
            .unwrap(),
        ..Default::default()
    };
    let id = FetchId::next();
    assert!(root
        .submit_blocking(id, request, Duration::from_millis(100), None)
        .unwrap_err()
        .contains("timeout"));
    assert!(root.cancel_fetch(gate));
    // Only the asynchronous gate can post to the renderer FIFO.
    let mut gate_ready = crossbeam_channel::Select::new();
    gate_ready.recv(&root.response_rx);
    gate_ready.ready_timeout(WAIT).unwrap();
    assert!(
        matches!(root.drain_fetch_responses_only().as_slice(),[(actual, Err(e))] if *actual==gate && *e==crate::broker::FetchFailure::Cancelled)
    );
    let barrier = root.fetch_async(Request::default());
    release.send(()).unwrap();
    let mut select = crossbeam_channel::Select::new();
    select.recv(&root.response_rx);
    select.ready_timeout(WAIT).unwrap();
    let replies = root.drain_fetch_responses_only();
    assert!(matches!(replies.as_slice(), [(actual,_)] if *actual == barrier));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[cfg(feature = "test-hooks")]
#[test]
fn subscribed_mock_shares_the_response_and_request_log() {
    assert!(matches!(
        NetworkHandle::disconnected().subscribe_fetches(WAIT),
        Err(RegistrationError::Disconnected)
    ));
    let request = Request::default();
    let root =
        NetworkHandle::mock_with_responses(vec![(request.url.clone(), Err("shared".into()))]);
    let sub = root.subscribe_fetches(WAIT).unwrap();
    let expired = sub.submit(request.clone(), Some(Instant::now())).unwrap();
    let live = sub.submit(request.clone(), None).unwrap();
    let missing = sub.submit(request.clone(), None).unwrap();
    assert!(matches!(sub.try_recv(),Ok(FetchEvent::NotStarted(id)) if id==expired));
    for (wanted, message) in [
        (live, "shared".to_owned()),
        (missing, format!("mock: no response for {}", request.url)),
    ] {
        assert!(matches!(sub.try_recv(),Ok(FetchEvent::Started(id,_)) if id==wanted));
        assert!(
            matches!(sub.try_recv(),Ok(FetchEvent::Response(id,Err(reason))) if id==wanted && reason == crate::broker::FetchFailure::Network(message))
        );
    }
    assert_eq!(root.drain_recorded_requests().len(), 2);
    assert!(matches!(
        sub.try_recv(),
        Err(crossbeam_channel::TryRecvError::Empty)
    ));
}

#[test]
fn running_timeout_has_no_second_terminal_event() {
    let (entered_tx, entered) = std::sync::mpsc::channel();
    let (release, release_rx) = tokio::sync::oneshot::channel();
    let mut client = test_client();
    client.add_middleware(Box::new(PanicMiddleware));
    *client.assignment_gate.get_mut().unwrap() = Some((entered_tx, release_rx));
    let broker = spawn_network_process_with_limit(client, 1).unwrap();
    let root = broker.create_renderer_handle();
    let request = Request {
        method: "POST".into(),
        url: "http://127.0.0.1:1/gate".parse().unwrap(),
        ..Default::default()
    };
    let id = FetchId::next();
    let (tx, rx) = crossbeam_channel::bounded(1);
    root.request_tx
        .send(crate::broker::BrokerRequest::Scheduled(
            id,
            request,
            None,
            Some(tx),
            None,
            None,
        ))
        .unwrap();
    entered.recv_timeout(WAIT).unwrap();
    assert!(root
        .wait_for_fetch(id, Instant::now(), rx)
        .unwrap_err()
        .contains("timeout"));
    let barrier = root.fetch_async(Request::default());
    release.send(()).unwrap();
    let event = root.response_rx.recv_timeout(WAIT).unwrap();
    root.process_response(event);
    let replies = root.drain_events();
    assert!(
        matches!(replies.as_slice(), [NetworkToRenderer::FetchResponse(actual,_)] if *actual==barrier)
    );
    broker.shutdown();
    assert!(root.drain_events().is_empty());
}

struct RuntimeProbe(crossbeam_channel::Sender<(tokio::runtime::Id, std::thread::ThreadId)>);
impl elidex_plugin::NetworkMiddleware for RuntimeProbe {
    fn name(&self) -> &'static str {
        "runtime probe"
    }
    fn on_request(
        &self,
        _: &mut elidex_plugin::HttpRequest,
    ) -> Result<(), elidex_plugin::NetworkError> {
        self.0
            .send((
                tokio::runtime::Handle::current().id(),
                std::thread::current().id(),
            ))
            .unwrap();
        Ok(())
    }
    fn on_response(
        &self,
        _: &mut elidex_plugin::HttpResponse,
    ) -> Result<(), elidex_plugin::NetworkError> {
        Ok(())
    }
}

#[test]
fn fetches_share_the_network_runtime() {
    use std::collections::HashSet;
    let (tx, rx) = crossbeam_channel::unbounded();
    let make_client = || {
        let mut client = test_client();
        client.add_middleware(Box::new(RuntimeProbe(tx.clone())));
        client
    };
    let a = spawn_network_process(make_client());
    let b = spawn_network_process(make_client());
    let one = a.create_renderer_handle();
    let two = b.create_renderer_handle();
    let peer = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let request = Request {
        method: "GET".into(),
        url: format!("http://{}/", peer.local_addr().unwrap())
            .parse()
            .unwrap(),
        ..Default::default()
    };
    for _ in 0..6 {
        one.fetch_async(request.clone());
        two.fetch_async(request.clone());
    }
    let mut runtimes = HashSet::new();
    let mut threads = HashSet::new();
    for _ in 0..12 {
        let (id, thread) = rx.recv_timeout(WAIT).unwrap();
        runtimes.insert(id);
        threads.insert(thread);
    }
    a.shutdown();
    b.shutdown();
    drop(peer);
    let direct = crate::fetch_handle::FetchHandle::new(make_client());
    let _ = direct.send_blocking(request);
    let (id, _) = rx.recv_timeout(WAIT).unwrap();
    runtimes.insert(id);
    assert!(threads.len() <= crate::runtime::broker().unwrap().metrics().num_workers());
    assert_eq!(runtimes.len(), 1);
}

use crate::runtime::Probe;

#[test]
fn shutdown_waits_for_parent_after_disconnect() {
    let (probe, events) = crossbeam_channel::bounded(0);
    let (entered, running) = std::sync::mpsc::channel();
    let (release, wait) = tokio::sync::oneshot::channel();
    let mut client = test_client();
    client.probe = Some(probe);
    *client.assignment_gate.get_mut().unwrap() = Some((entered, wait));
    let broker = spawn_network_process(client);
    let root = broker.create_renderer_handle();
    let sub = root.subscribe_fetches(WAIT).unwrap();
    sub.submit(
        Request {
            method: "GET".into(),
            url: "http://127.0.0.1:1/gate".parse().unwrap(),
            ..Default::default()
        },
        None,
    )
    .unwrap();
    running.recv_timeout(WAIT).unwrap();
    let thread = std::thread::spawn(move || broker.shutdown());
    assert!(matches!(events.recv_timeout(WAIT), Ok(Probe::Joining)));
    assert!(matches!(sub.try_recv(), Ok(FetchEvent::Started(..))));
    assert!(
        matches!(sub.try_recv(),Ok(FetchEvent::Response(_,Err(e))) if e == crate::broker::FetchFailure::Retired)
    );
    assert!(matches!(sub.try_recv(), Err(TryRecvError::Disconnected)));
    release.send(()).unwrap();
    assert!(matches!(events.recv_timeout(WAIT), Ok(Probe::Joined)));
    assert!(matches!(events.recv_timeout(WAIT), Ok(Probe::Stopped)));
    thread.join().unwrap();
}

#[test]
fn lookup_keeps_the_slot_and_wakes_the_waiting_broker() {
    for shutdown in [false, true] {
        let (probe, events) = crossbeam_channel::unbounded();
        let mut client = test_client();
        client.probe = Some(probe);
        let broker = spawn_network_process_with_limit(client, 1).unwrap();
        let root = broker.create_renderer_handle();
        let sub = root.subscribe_fetches(WAIT).unwrap();
        let id = sub
            .submit(
                Request {
                    method: "GET".into(),
                    url: "http://localhost:1/".parse().unwrap(),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        let Ok(Probe::Lookup(release)) = events.recv_timeout(WAIT) else {
            panic!("lookup did not inherit the connection reservation")
        };
        assert!(matches!(sub.try_recv(),Ok(FetchEvent::Started(key,_)) if key==id));
        let next = sub.submit(Request::default(), None).unwrap();
        assert!(sub.cancel(id));
        assert!(matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Response(key,Err(_))) if key==id));
        assert!(matches!(
            events.recv_timeout(WAIT),
            Ok(Probe::IdleWithChild)
        ));
        assert!(matches!(
            sub.try_recv(),
            Err(crossbeam_channel::TryRecvError::Empty)
        ));
        if shutdown {
            let (done, observed) = crossbeam_channel::bounded(1);
            std::thread::spawn(move || {
                broker.shutdown();
                let _ = done.send(());
            });
            observed.recv_timeout(WAIT).unwrap();
            assert!(
                matches!(sub.try_recv(),Ok(FetchEvent::Response(_,Err(e))) if e == crate::broker::FetchFailure::Retired)
            );
            assert!(matches!(sub.try_recv(), Err(TryRecvError::Disconnected)));
            release.send(()).unwrap();
        } else {
            release.send(()).unwrap();
            assert!(matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Started(key,_)) if key==next));
            broker.shutdown();
        }
    }
}

struct StopFromParent {
    owner: std::sync::Arc<std::sync::Mutex<Option<NetworkProcessHandle>>>,
    returned: crossbeam_channel::Sender<()>,
}
impl elidex_plugin::NetworkMiddleware for StopFromParent {
    fn name(&self) -> &'static str {
        "shutdown probe"
    }
    fn on_request(
        &self,
        _: &mut elidex_plugin::HttpRequest,
    ) -> Result<(), elidex_plugin::NetworkError> {
        assert!(crate::runtime::on_worker());
        let owner = self.owner.lock().unwrap().take().unwrap();
        owner.shutdown();
        let _ = self.returned.send(());
        Ok(())
    }
    fn on_response(
        &self,
        _: &mut elidex_plugin::HttpResponse,
    ) -> Result<(), elidex_plugin::NetworkError> {
        Ok(())
    }
}

#[test]
fn active_parent_can_stop_its_own_broker() {
    let owner = std::sync::Arc::new(std::sync::Mutex::new(None));
    let (returned, done) = crossbeam_channel::bounded(1);
    let (probe, events) = crossbeam_channel::unbounded();
    let mut client = test_client();
    client.probe = Some(probe);
    client.add_middleware(Box::new(StopFromParent {
        owner: owner.clone(),
        returned,
    }));
    let broker = spawn_network_process(client);
    let root = broker.create_renderer_handle();
    *owner.lock().unwrap() = Some(broker);
    root.fetch_async(Request {
        method: "GET".into(),
        url: "http://127.0.0.1:1/".parse().unwrap(),
        ..Default::default()
    });
    done.recv_timeout(WAIT).unwrap();
    loop {
        if matches!(events.recv_timeout(WAIT).unwrap(), Probe::Stopped) {
            break;
        }
    }
}

#[test]
fn starts_are_independent_across_subscriptions() {
    use std::io::{BufRead, BufReader, Write};
    let broker = spawn_network_process_with_limit(test_client(), 2).unwrap();
    let root = broker.create_renderer_handle();
    let subscribe = || root.subscribe_fetches(WAIT).unwrap();
    let (a, b, c) = (subscribe(), subscribe(), subscribe());
    let hold = |sub: &FetchSubscription, count: usize| {
        let mut held = Vec::new();
        for chunk in (0..count).step_by(6) {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            for _ in 0..(count - chunk).min(6) {
                let request = Request {
                    method: "GET".into(),
                    url: format!("http://{}/", listener.local_addr().unwrap())
                        .parse()
                        .unwrap(),
                    ..Default::default()
                };
                let id = sub.submit(request, None).unwrap();
                assert!(matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Started(key,_)) if key==id));
                let end = Instant::now() + WAIT;
                let stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                && Instant::now() < end =>
                        {
                            std::thread::yield_now();
                        }
                        Err(e) => panic!("{e}"),
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(WAIT)).unwrap();
                let mut reader = BufReader::new(stream);
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                }
                held.push((id, reader.into_inner()));
            }
        }
        held
    };
    let mut first = hold(&a, 2);
    let next = a.submit(Request::default(), None).unwrap();
    let _second = hold(&b, 2);
    let _third = hold(&c, 1);
    assert!(
        matches!(a.try_recv(), Err(crossbeam_channel::TryRecvError::Empty))
            && matches!(b.try_recv(), Err(crossbeam_channel::TryRecvError::Empty))
    );
    let (id, mut stream) = first.pop().unwrap();
    stream
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
        .unwrap();
    assert!(matches!(a.recv_timeout(WAIT),Ok(FetchEvent::Response(key,Ok(_))) if key==id));
    assert!(matches!(a.recv_timeout(WAIT),Ok(FetchEvent::Started(key,_)) if key==next));
    broker.shutdown();
}

#[test]
fn residual_dns_counts_across_real_brokers() {
    use crate::runtime::budget::PROCESS;
    const CHILD: &str = "ELIDEX_RESIDUAL_DNS_TEST";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(
                concat!(module_path!(), "::residual_dns_counts_across_real_brokers")
                    .split_once("::")
                    .unwrap()
                    .1,
            )
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "{output:?}"
        );
        return;
    }
    let (probe, events) = crossbeam_channel::unbounded();
    let mut client = test_client();
    client.probe = Some(probe);
    let a = spawn_network_process(client);
    let root = a.create_renderer_handle();
    let sub = root.subscribe_fetches(WAIT).unwrap();
    let id = sub
        .submit(
            Request {
                method: "POST".into(),
                url: "http://localhost:1/".parse().unwrap(),
                body: bytes::Bytes::from_static(b"test"),
                ..Default::default()
            },
            None,
        )
        .unwrap();
    let Ok(Probe::Lookup(release)) = events.recv_timeout(WAIT) else {
        panic!("lookup did not start")
    };
    assert_eq!(PROCESS.usage(), (1, 4));
    assert!(sub.cancel(id));
    a.shutdown();
    assert_eq!(PROCESS.usage(), (1, 0));
    let b = spawn_network_process(test_client());
    let other = b.create_renderer_handle();
    let next = other.subscribe_fetches(WAIT).unwrap();
    let held: Vec<_> = (0..4351)
        .map(|i| PROCESS.admit(u64::MAX - i / 1088, 0).unwrap())
        .collect();
    let rejected = next.submit(Request::default(), None).unwrap();
    assert!(
        matches!(next.recv_timeout(WAIT),Ok(FetchEvent::Response(key,Err(e))) if key==rejected && e == crate::broker::FetchFailure::Network("too many concurrent fetches".into()))
    );
    release.send(()).unwrap();
    let end = Instant::now() + WAIT;
    while PROCESS.usage().0 != 4351 {
        assert!(Instant::now() < end);
        std::thread::yield_now();
    }
    let accepted = next.submit(Request::default(), None).unwrap();
    assert!(matches!(next.recv_timeout(WAIT),Ok(FetchEvent::Started(key,_)) if key==accepted));
    b.shutdown();
    drop(held);
    assert_eq!(PROCESS.usage(), (0, 0));
}

#[test]
fn queued_image_checks_lifetime_at_assignment() {
    use crate::broker::StartVeto;
    let (broker, _owner, _root, sub, gate, release) = blocked();
    let images = sub.into_images();
    let next = || {
        let mut select = crossbeam_channel::Select::new();
        images.register(&mut select);
        select.ready_timeout(WAIT).unwrap();
        images.try_recv().unwrap().unwrap()
    };
    let submit = |owner: &std::sync::Arc<()>| {
        let lifetime = std::sync::Arc::downgrade(owner);
        let veto = StartVeto::new(lifetime);
        images
            .submit_with_veto(Request::default(), Instant::now() + WAIT, Some(veto))
            .unwrap()
    };
    let old = std::sync::Arc::new(());
    let current = std::sync::Arc::new(());
    let stale = submit(&old);
    let live = submit(&current);
    // An expired request behind both is a FIFO barrier while the worker is busy.
    let barrier = images.submit(Request::default(), Instant::now()).unwrap();
    assert!(matches!(next(), FetchEvent::NotStarted(id) if id == barrier));
    drop(old);
    release.send(()).unwrap();
    // The worker limit in blocked() is per client. All three jobs
    // share one subscription, including the gate's terminal notice.
    let mut events = (0..4)
        .map(|_| next())
        .filter(|event| !matches!(event, FetchEvent::Response(id, _) if *id == gate));
    assert!(matches!(events.next(), Some(FetchEvent::NotStarted(id)) if id == stale));
    assert!(matches!(events.next(), Some(FetchEvent::Started(id, _)) if id == live));
    assert!(matches!(events.next(), Some(FetchEvent::Response(id, _)) if id == live));
    assert!(events.next().is_none());
    broker.shutdown();
}
