//! One real worker held in middleware makes admission order observable.
use super::*;
use crate::broker::handle::spawn_network_process_with_limit;
use crossbeam_channel::{RecvTimeoutError, TryRecvError};
use std::time::Instant;
const WAIT: Duration = Duration::from_secs(5);

fn blocked() -> (
    NetworkProcessHandle,
    NetworkHandle,
    FetchSubscription,
    FetchId,
    std::sync::mpsc::Sender<()>,
) {
    let (entered_tx, entered) = std::sync::mpsc::channel();
    let (release, release_rx) = std::sync::mpsc::channel();
    let mut client = test_client();
    client.add_middleware(Box::new(GateMiddleware {
        entered_tx: std::sync::Mutex::new(entered_tx),
        release_rx: std::sync::Mutex::new(release_rx),
    }));
    let broker = spawn_network_process_with_limit(client, 1).unwrap();
    let root = broker.create_renderer_handle();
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
    assert!(matches!(sub.events().try_recv(),Ok(FetchEvent::Started(id,_)) if id==gate));
    (broker, root, sub, gate, release)
}

#[test]
fn full_worker_expires_cancels_and_retires_without_another_wakeup() {
    let (broker, root, sub, gate, release) = blocked();
    let other = root.subscribe_fetches(WAIT).unwrap();
    assert!(matches!(
        other.events().try_recv(),
        Err(TryRecvError::Empty)
    ));
    let mut select = crossbeam_channel::Select::new();
    let index = select.recv(other.events());
    let deadline = Instant::now() + Duration::from_millis(60);
    let waiting = other.submit(Request::default(), None).unwrap();
    let expired = other.submit(Request::default(), Some(deadline)).unwrap();
    assert_eq!(select.ready_timeout(WAIT).unwrap(), index);
    assert!(matches!(other.events().try_recv(),Ok(FetchEvent::NotStarted(id)) if id==expired));
    assert!(Instant::now() >= deadline);
    assert!(other.cancel(expired));
    assert!(other.cancel(waiting));
    assert!(other.cancel(waiting));
    assert!(
        matches!(other.events().recv_timeout(WAIT),Ok(FetchEvent::Response(id,Err(reason))) if id==waiting && reason=="aborted")
    );
    assert!(sub.cancel(gate));
    assert!(
        matches!(sub.events().recv_timeout(WAIT),Ok(FetchEvent::Response(id,Err(reason))) if id==gate && reason=="aborted")
    );
    other
        .submit(Request::default(), Some(Instant::now() + WAIT))
        .unwrap();
    broker.end_family(root.family());
    assert!(matches!(
        other.events().recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected)
    ));
    assert!(matches!(
        other.submit(Request::default(), None),
        Err(SendFailed(_))
    ));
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
    let (broker, root, sub, gate, release) = blocked();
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
    // The expired request is a barrier after all three clients entered.
    let barrier = other
        .submit(Request::default(), Some(Instant::now()))
        .unwrap();
    assert!(
        matches!(other.events().recv_timeout(WAIT),Ok(FetchEvent::NotStarted(id)) if id==barrier)
    );
    assert!(sub.cancel(gate));
    assert!(
        matches!(sub.events().recv_timeout(WAIT),Ok(FetchEvent::Response(id,Err(_))) if id==gate)
    );
    drop(release);
    let consume = |stream: &FetchSubscription, id| {
        let FetchEvent::Started(actual, at) = stream.events().recv_timeout(WAIT).unwrap() else {
            panic!("expected assignment")
        };
        assert_eq!(actual, id);
        assert!(
            matches!(stream.events().recv_timeout(WAIT),Ok(FetchEvent::Response(actual,Ok(response))) if actual==id && response.body.as_ref()==b"ok")
        );
        at
    };
    let first = consume(&sub, ids[0]);
    let next = consume(&other, one);
    assert!(
        matches!(root.response_rx.recv_timeout(WAIT),Ok(NetworkToRenderer::FetchResponse(id,Ok(_))) if id==ordinary)
    );
    let second = consume(&sub, ids[1]);
    assert!(first <= next && next <= second);
    for id in ids.into_iter().skip(2) {
        consume(&sub, id);
    }
    server.join().unwrap();
    broker.shutdown();
    assert!(matches!(
        sub.events().recv_timeout(WAIT),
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
    let index = select.recv(sub.events());
    assert_eq!(select.ready_timeout(WAIT).unwrap(), index);
    let mut select = crossbeam_channel::Select::new();
    let index = select.recv(sub.events());
    assert_eq!(select.ready_timeout(WAIT).unwrap(), index);
    assert!(matches!(sub.events().try_recv(),Ok(FetchEvent::Started(actual,_)) if actual==id));
    assert_eq!(select.ready_timeout(WAIT).unwrap(), index);
    broker.shutdown();
    assert!(
        matches!(sub.events().try_recv(),Ok(FetchEvent::Response(actual,Err(_))) if actual==id)
    );
    assert!(matches!(
        sub.events().recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected)
    ));
}

#[test]
fn panic_after_assignment_finishes_once_and_releases_the_only_slot() {
    let (broker, root, sub, gate, release) = blocked();
    assert!(sub.cancel(gate));
    release.send(()).unwrap();
    assert!(
        matches!(sub.events().recv_timeout(WAIT), Ok(FetchEvent::Response(id, Err(_))) if id == gate)
    );
    let request = Request {
        method: "GET".into(),
        url: "http://127.0.0.1:1/panic".parse().unwrap(),
        ..Default::default()
    };
    let id = sub.submit(request.clone(), None).unwrap();
    assert!(
        matches!(sub.events().recv_timeout(WAIT),Ok(FetchEvent::Started(actual,_)) if actual==id)
    );
    assert!(
        matches!(sub.events().recv_timeout(WAIT),Ok(FetchEvent::Response(actual,Err(reason))) if actual==id && reason=="fetch worker stopped")
    );
    assert!(sub.cancel(id));
    let ordinary = root.fetch_async(request);
    assert!(
        matches!(root.response_rx.recv_timeout(WAIT),Ok(NetworkToRenderer::FetchResponse(actual,Err(reason))) if actual==ordinary && reason=="fetch worker stopped")
    );
    assert!(root.cancel_fetch(ordinary));
    let barrier = root.fetch_async(Request::default());
    assert!(
        matches!(root.response_rx.recv_timeout(WAIT),Ok(NetworkToRenderer::FetchResponse(actual,_)) if actual==barrier)
    );
    broker.shutdown();
    assert!(matches!(
        sub.events().recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected)
    ));
}

#[test]
fn blocking_timeout_withdraws_a_queued_post() {
    let (_broker, root, sub, gate, release) = blocked();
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
        .submit_blocking(id, request, Duration::from_millis(100))
        .unwrap_err()
        .contains("timeout"));
    assert!(sub.cancel(gate));
    let barrier = root.fetch_async(Request::default());
    assert!(
        matches!(sub.events().recv_timeout(WAIT), Ok(FetchEvent::Response(actual, Err(e))) if actual == gate && e == "aborted")
    );
    release.send(()).unwrap();
    let mut select = crossbeam_channel::Select::new();
    select.recv(&root.response_rx);
    select.ready_timeout(WAIT).unwrap();
    // A late cancellation reply may arrive before the barrier. The public
    // drain must only deliver the barrier, never another result for id.
    let deadline = Instant::now() + WAIT;
    let mut replies = root.drain_fetch_responses_only();
    while replies.is_empty() {
        select.ready_deadline(deadline).unwrap();
        replies.extend(root.drain_fetch_responses_only());
    }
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
    assert!(matches!(sub.events().try_recv(),Ok(FetchEvent::NotStarted(id)) if id==expired));
    for (wanted, message) in [
        (live, "shared".to_owned()),
        (missing, format!("mock: no response for {}", request.url)),
    ] {
        assert!(matches!(sub.events().try_recv(),Ok(FetchEvent::Started(id,_)) if id==wanted));
        assert!(
            matches!(sub.events().try_recv(),Ok(FetchEvent::Response(id,Err(reason))) if id==wanted && reason==message)
        );
    }
    assert_eq!(root.drain_recorded_requests().len(), 2);
    assert!(sub.events().is_empty());
}

#[test]
fn running_timeout_has_no_second_terminal_event() {
    let (entered_tx, entered) = std::sync::mpsc::channel();
    let (release, release_rx) = std::sync::mpsc::channel();
    let mut client = test_client();
    client.add_middleware(Box::new(GateMiddleware {
        entered_tx: std::sync::Mutex::new(entered_tx),
        release_rx: std::sync::Mutex::new(release_rx),
    }));
    let broker = spawn_network_process_with_limit(client, 1).unwrap();
    let root = broker.create_renderer_handle();
    let request = Request {
        method: "POST".into(),
        url: "http://127.0.0.1:1/gate".parse().unwrap(),
        ..Default::default()
    };
    assert!(root
        .submit_blocking(FetchId::next(), request, Duration::from_secs(1))
        .unwrap_err()
        .contains("timeout"));
    entered.try_recv().unwrap();
    let mut select = crossbeam_channel::Select::new();
    select.recv(&root.response_rx);
    select.ready_timeout(WAIT).unwrap();
    release.send(()).unwrap();
    assert!(root.drain_events().is_empty());
}
