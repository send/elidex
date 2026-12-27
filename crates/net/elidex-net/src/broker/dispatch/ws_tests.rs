use super::*;
use crate::broker::{tests::test_client, NetworkHandle};
use std::net::TcpListener;

#[test]
fn script_close_precedes_upgrade_even_while_broker_is_paused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url::Url::parse(&format!("ws://{}/", listener.local_addr().unwrap())).unwrap();
    let mut renderer = NetworkHandle::disconnected();
    let cid = renderer.client_id();
    let mut broker = NetworkProcessState::new(1);
    let (feedback, rx) = crossbeam_channel::unbounded();
    broker.clients.insert(
        cid,
        Client {
            started: 0,
            family: FamilyId(cid),
            ended: Arc::default(),
            response_tx: feedback,
        },
    );
    renderer.request_tx = broker.requests.register(cid);
    // Install the loopback worker directly. The production broker disallows private URLs.
    let (commands, port) = crate::ws::ws_command_channel();
    assert!(port.bind(cid));
    let worker = crate::ws::spawn_with_dial(
        url,
        vec![],
        "http://example.com".into(),
        port,
        crate::connector::TcpDial::LOOPBACK,
    );
    broker.ws_handles.insert((cid, 0), worker);
    let (stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    assert!(stream.peek(&mut [0]).unwrap() > 0);
    broker.forward_ws_events();
    assert!(rx.is_empty());
    // Keep a broker request pending while the script closes its own connection.
    assert!(renderer.send(RendererToNetwork::WebSocketClose(1)));
    assert!(renderer.send_ws_command(&commands, WsCommand::Close(1000, String::new())));
    // Release a valid 101 while the broker is still paused. A client that
    // already failed the opening handshake can disconnect before the reply.
    let peer = tokio_tungstenite::tungstenite::accept(stream);
    let thread = broker.ws_handles[&(cid, 0)].thread.as_ref().unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while !thread.is_finished() {
        assert!(
            std::time::Instant::now() < deadline,
            "worker did not finish"
        );
        std::thread::yield_now();
    }
    broker.cleanup_finished();
    broker.drain_requests(&Arc::new(test_client()));
    broker.forward_ws_events();
    drop(peer);
    let first = rx.try_recv().expect("failed terminal must survive cleanup");
    assert!(
        matches!(
            first,
            NetworkToRenderer::WebSocketEvent(
                0,
                WsEvent::Closed {
                    code: 1006,
                    was_clean: false,
                    failed: true,
                    ..
                }
            )
        ),
        "{first:?}"
    );
    assert!(rx.is_empty());
    assert!(!broker.ws_handles.contains_key(&(cid, 0)));
}

#[test]
fn connection_owns_socket_commands() {
    let mut requests = Requests::new();
    let mut owner = NetworkHandle::disconnected();
    owner.client_id = 1;
    owner.request_tx = requests.register(1);
    let mut other = NetworkHandle::disconnected();
    other.client_id = 2;
    other.request_tx = requests.register(2);
    let (commands, port) = crate::ws::ws_command_channel();
    assert!(owner.send(RendererToNetwork::WebSocketOpen {
        conn_id: 1,
        url: url::Url::parse("ws://example.org/").unwrap(),
        commands: port,
        protocols: vec![],
        origin: "http://example.org".into(),
    }));
    assert!(owner.send_ws_command(&commands, WsCommand::Close(1000, String::new())));
    assert!(!other.send_ws_command(&commands, WsCommand::Close(1000, String::new())));
}
