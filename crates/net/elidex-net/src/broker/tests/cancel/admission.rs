//! One real worker held in middleware makes admission order observable.
use super::*;
use crate::broker::handle::spawn_network_process_with_limit;

use std::time::Instant;
const WAIT: Duration = Duration::from_secs(5);

fn blocked() -> (
    NetworkProcessHandle,
    NetworkHandle,
    NetworkHandle,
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
    let sub = root.create_sibling_handle();
    let gate = sub.fetch_async(Request {
        method: "GET".into(),
        url: "http://127.0.0.1:1/gate".parse().unwrap(),
        ..Default::default()
    });
    entered.recv_timeout(WAIT).unwrap();
    (broker, root, sub, gate, release)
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
    assert!(sub.cancel_fetch(gate));
    let barrier = root.fetch_async(Request::default());
    assert!(
        matches!(sub.response_rx.recv_timeout(WAIT), Ok(NetworkToRenderer::FetchResponse(actual, Err(e))) if actual == gate && e == "aborted")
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
