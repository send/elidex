use super::*;
use crate::broker::tests::test_client;
use std::net::TcpListener;

#[test]
fn script_close_precedes_upgrade_even_while_broker_is_paused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url::Url::parse(&format!("ws://{}/", listener.local_addr().unwrap())).unwrap();
    let mut broker = NetworkProcessState::new(1);
    let (renderer, _control) = request_tests::registered_renderer(&mut broker);
    let cid = renderer.client_id();
    // Install the loopback worker directly. The production broker disallows private URLs.
    let (commands, port, end) = realtime_tests::socket(&mut broker, &renderer, 0);
    let worker = crate::ws::spawn_with_dial(
        url,
        vec![],
        "http://example.com".into(),
        port,
        crate::connector::TcpDial::LOOPBACK,
        end,
    );
    broker.add_ws((cid, 0), worker);
    let (stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    assert!(stream.peek(&mut [0]).unwrap() > 0);
    broker.forward_events();
    assert!(renderer.drain_events().is_empty());
    // Keep a broker request pending while the script closes its own connection.
    assert!(renderer.send(RendererToNetwork::WebSocketClose(1)));
    assert!(renderer.send_ws_command(&commands, WsCommand::Close(Some(1000), String::new())));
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
    broker.forward_events();
    drop(peer);
    let events = renderer.drain_events();
    assert_eq!(events.len(), 1);
    let first = &events[0];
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
    assert!(renderer.drain_events().is_empty());
    assert!(!broker.ws_handles.contains_key(&(cid, 0)));
}

#[test]
fn connection_owns_socket_commands() {
    let mut broker = NetworkProcessState::new(1);
    let (owner, _owner_control) = request_tests::registered_renderer(&mut broker);
    let (other, _other_control) = request_tests::registered_renderer(&mut broker);
    assert_ne!(owner.client_id(), other.client_id());
    let (commands, port) = crate::ws::ws_command_channel();
    assert!(owner.send(RendererToNetwork::WebSocketOpen {
        conn_id: 1,
        url: url::Url::parse("ws://example.org/").unwrap(),
        commands: port,
        protocols: vec![],
        origin: "http://example.org".into(),
    }));
    broker.clients[&owner.client_id()]
        .response_tx
        .send(NetworkToRenderer::WebSocketEvent(1, WsEvent::BytesSent(1)))
        .unwrap();
    assert!(owner.send_ws_command(&commands, WsCommand::Close(Some(1000), String::new())));
    assert_eq!(
        owner.response_rx.len(),
        1,
        "a command must not drain events"
    );
    assert!(!other.send_ws_command(&commands, WsCommand::Close(Some(1000), String::new())));

    let (detached, port) = crate::ws::ws_command_channel();
    assert!(port.bind(owner.client_id()));
    drop(port);
    assert!(!owner.send_ws_command(&detached, WsCommand::SendText("test".into())));
}

#[test]
fn parent_retirement_stops_a_silent_upgrade_before_broker_teardown() {
    let mut broker = NetworkProcessState::new(1);
    let (renderer, control) = request_tests::registered_renderer(&mut broker);
    let cid = renderer.client_id();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url::Url::parse(&format!("ws://{}/", listener.local_addr().unwrap())).unwrap();
    let (_commands, port, end) = realtime_tests::socket(&mut broker, &renderer, 1);
    let cancel = end.cancel.clone();
    let worker = crate::ws::spawn_with_dial(
        url,
        vec![],
        "http://example.com".into(),
        port,
        crate::connector::TcpDial::LOOPBACK,
        end,
    );
    broker.add_ws((cid, 1), worker);
    let limit = Duration::from_secs(3);
    let (stream, _) = listener.accept().unwrap();
    stream.set_read_timeout(Some(limit)).unwrap();
    assert!(stream.peek(&mut [0]).unwrap() > 0);
    renderer.scope.end();
    assert!(cancel.is_cancelled());
    let thread = broker.ws_handles[&(cid, 1)].thread.as_ref().unwrap();
    let deadline = Instant::now() + limit;
    while !thread.is_finished() {
        assert!(
            Instant::now() < deadline,
            "upgrade still waiting after retirement"
        );
        std::thread::yield_now();
    }
    broker.handle_control(control.recv_timeout(limit).unwrap());
    assert!(broker.ws_handles.is_empty());
}

#[test]
fn established_socket_preserves_only_an_owned_terminal() {
    use tokio_tungstenite::tungstenite::{accept, Message};
    for forward_first in [None, Some(false), Some(true)] {
        let mut broker = NetworkProcessState::new(1);
        let (renderer, control) = request_tests::registered_renderer(&mut broker);
        let cid = renderer.client_id();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = url::Url::parse(&format!("ws://{}/", listener.local_addr().unwrap())).unwrap();
        let (_commands, port, end) = realtime_tests::socket(&mut broker, &renderer, 1);
        let worker = crate::ws::spawn_with_dial(
            url,
            vec![],
            "http://example.com".into(),
            port,
            crate::connector::TcpDial::LOOPBACK,
            end,
        );
        let limit = Duration::from_secs(3);
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(limit)).unwrap();
        let mut peer = accept(stream).unwrap();
        let deadline = Instant::now() + limit;
        while worker.event_rx.is_empty() {
            assert!(Instant::now() < deadline, "no upgrade event");
            std::thread::yield_now();
        }
        broker.add_ws((cid, 1), worker);
        let Some(forward_first) = forward_first else {
            let unwind = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let _state = broker;
                panic!("broker failed");
            }));
            assert!(unwind.is_err());
            assert_eq!(peer.get_mut().peek(&mut [0]).unwrap(), 0);
            continue;
        };
        if !forward_first {
            assert!(renderer.send(RendererToNetwork::WebSocketClose(1)));
        }
        renderer.scope.end();
        if forward_first {
            broker.forward_events();
            assert!(broker.ws_handles[&(cid, 1)].event_rx.is_empty());
            assert!(renderer.drain_events().is_empty());
        }
        broker.handle_control(control.recv_timeout(limit).unwrap());
        let close = peer.read().unwrap();
        assert!(matches!(close, Message::Close(Some(frame)) if u16::from(frame.code)==1001));
        // The server can complete the close handshake while flushing its reply.
        assert!(matches!(
            peer.flush(),
            Ok(()) | Err(tokio_tungstenite::tungstenite::Error::ConnectionClosed)
        ));
        broker.forward_events();
        if forward_first {
            let deadline = Instant::now() + limit;
            loop {
                let events = renderer.drain_events();
                if !events.is_empty() {
                    assert!(matches!(
                        events.as_slice(),
                        [NetworkToRenderer::WebSocketEvent(1, WsEvent::Closed { .. })]
                    ));
                    break;
                }
                assert!(Instant::now() < deadline, "missing terminal");
                std::thread::yield_now();
            }
        }
        assert!(renderer.drain_events().is_empty());
    }
}

#[test]
fn direct_commands_require_registration_at_enqueue() {
    use tokio_tungstenite::tungstenite::{accept, Error, Message};

    let mut broker = NetworkProcessState::new(1);
    let (renderer, control) = request_tests::registered_renderer(&mut broker);
    let cid = renderer.client_id();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url::Url::parse(&format!("ws://{}/", listener.local_addr().unwrap())).unwrap();
    let (commands, port, end) = realtime_tests::socket(&mut broker, &renderer, 1);
    let worker = crate::ws::spawn_with_dial(
        url,
        vec![],
        "http://example.com".into(),
        port,
        crate::connector::TcpDial::LOOPBACK,
        end,
    );
    let limit = Duration::from_secs(3);
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + limit;
    let stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                std::thread::yield_now();
            }
            Err(e) => panic!("accept: {e}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream.set_write_timeout(Some(limit)).unwrap();
    stream.set_read_timeout(Some(limit)).unwrap();
    let mut peer = accept(stream).unwrap();
    worker.event_rx.recv_timeout(limit).unwrap();
    broker.clients[&cid]
        .response_tx
        .advance(Operation::WebSocket(1), false);
    assert!(matches!(
        renderer.drain_events().as_slice(),
        [NetworkToRenderer::WebSocketEvent(
            1,
            WsEvent::Connected { .. }
        )]
    ));
    broker.add_ws((cid, 1), worker);

    assert!(renderer.send_ws_command(&commands, WsCommand::SendText("before".into())));
    assert_eq!(peer.read().unwrap(), Message::Text("before".into()));
    assert!(renderer.send_ws_command(&commands, WsCommand::SendBinary(vec![1])));
    assert_eq!(peer.read().unwrap(), Message::Binary(vec![1].into()));

    // Registration is checked at enqueue, independently of the broker control turn.
    renderer.scope.end();
    let text = renderer.send_ws_command(&commands, WsCommand::SendText("after".into()));
    let binary = renderer.send_ws_command(&commands, WsCommand::SendBinary(vec![2]));
    let close = renderer.send_ws_command(&commands, WsCommand::Close(Some(1000), String::new()));
    assert!(!text && !binary && !close, "enqueue requires registration");

    // Mark the FIFO boundary before the broker processes the control turn.
    broker.ws_handles[&(cid, 1)]
        .command_tx
        .send(WsCommand::Close(Some(1001), String::new()))
        .unwrap();
    let next = peer.read().unwrap();
    assert!(matches!(next, Message::Close(Some(frame)) if u16::from(frame.code) == 1001));
    assert!(matches!(
        peer.flush(),
        Ok(()) | Err(Error::ConnectionClosed)
    ));
    broker.handle_control(control.recv_timeout(limit).unwrap());
}

#[test]
fn abandoned_delivery_does_not_interrupt_data_or_close() {
    use tokio_tungstenite::tungstenite::{accept, Message};
    {
        let mut broker = NetworkProcessState::new(1);
        let (renderer, _control) = request_tests::registered_renderer(&mut broker);
        let cid = renderer.client_id();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = url::Url::parse(&format!("ws://{}/", listener.local_addr().unwrap())).unwrap();
        let (commands, port, end) = realtime_tests::socket(&mut broker, &renderer, 1);
        let worker = crate::ws::spawn_with_dial(
            url,
            vec![],
            "http://example.com".into(),
            port,
            crate::connector::TcpDial::LOOPBACK,
            end,
        );
        let limit = Duration::from_secs(3);
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(limit)).unwrap();
        stream.set_write_timeout(Some(limit)).unwrap();
        let mut peer = accept(stream).unwrap();
        worker.event_rx.recv_timeout(limit).unwrap();
        broker.add_ws((cid, 1), worker);
        assert!(renderer.send(RendererToNetwork::WebSocketClose(1)));
        {
            // Keep the broker paused. A Pong proves that the worker consumed
            // the preceding Text despite having no delivery destination.
            peer.send(Message::Text("discard".into())).unwrap();
            peer.send(Message::Ping(vec![1].into())).unwrap();
            assert_eq!(peer.read().unwrap(), Message::Pong(vec![1].into()));
        }
        assert!(renderer.send_ws_command(&commands, WsCommand::SendText("abc".into())));
        broker.drain_requests(&Arc::new(test_client()));
        assert_eq!(peer.read().unwrap(), Message::Text("abc".into()));
        let Message::Close(frame) = peer.read().unwrap() else {
            panic!("expected close")
        };
        assert_eq!(frame.map(|f| u16::from(f.code)), Some(1001));
        let _ = peer.flush();
        let thread = broker
            .ws_handles
            .get_mut(&(cid, 1))
            .unwrap()
            .thread
            .take()
            .unwrap();
        let deadline = Instant::now() + limit;
        while !thread.is_finished() {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        thread.join().unwrap();
        broker.forward_events();
        assert!(!renderer.has_events());
        assert!(renderer.scope.registry().live(cid));
    }
}
