//! Distinguish a wait for a connection from a wait to start a fetch.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Instant;

const WAIT: Duration = Duration::from_secs(5);
const OK: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";

fn endpoint() -> (TcpListener, Request) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let request = Request {
        method: "GET".into(),
        url: format!("http://{}/", listener.local_addr().unwrap())
            .parse()
            .unwrap(),
        ..Default::default()
    };
    (listener, request)
}

fn receive(stream: &TcpStream) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0);
        if line == "\r\n" {
            break;
        }
    }
}

fn accept(listener: &TcpListener) -> TcpStream {
    let end = Instant::now() + WAIT;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(WAIT)).unwrap();
                receive(&stream);
                return stream;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < end => {
                std::thread::yield_now();
            }
            Err(e) => panic!("{e}"),
        }
    }
}

fn start(sub: &FetchSubscription, request: &Request) -> FetchId {
    let id = sub.submit(request.clone(), None).unwrap();
    assert!(matches!(sub.recv_timeout(WAIT),Ok(FetchEvent::Started(key,_)) if key==id));
    id
}

fn wait_for_pool(transport: &crate::HttpTransport, sub: &FetchSubscription, count: usize) {
    let end = Instant::now() + WAIT;
    while transport.waiting() != count {
        assert!(
            Instant::now() < end
                && matches!(sub.try_recv(), Err(crossbeam_channel::TryRecvError::Empty))
        );
        std::thread::yield_now();
    }
}

fn client(short: Option<url::Url>) -> crate::NetClient {
    let client = crate::NetClient::with_config(crate::NetClientConfig {
        transport: crate::TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    });
    client
        .transport
        .reuse_override
        .set(Duration::from_secs(3))
        .unwrap();
    if let Some(url) = short {
        client
            .transport
            .deadline_override
            .set((url, Duration::from_secs(1)))
            .unwrap();
    }
    client
}

#[test]
fn full_origin_waits_until_reuse_or_its_own_deadline() {
    for expires in [true, false] {
        let (listener, x) = endpoint();
        let mut other = x.clone();
        other.url.set_path("/other");
        let net = client(expires.then(|| other.url.clone()));
        let transport = net.transport.clone();
        let broker = spawn_network_process(net);
        let root = broker.create_renderer_handle();
        let a = root.subscribe_fetches(WAIT).unwrap();
        let b = root.subscribe_fetches(WAIT).unwrap();
        let mut held = Vec::new();
        for _ in 0..6 {
            start(&a, &x);
            held.push(accept(&listener));
        }
        for _ in 0..58 {
            let (peer, req) = endpoint();
            start(&a, &req);
            held.push(accept(&peer));
        }
        let id = start(&b, &other);
        wait_for_pool(&transport, &b, 1);
        assert!(
            matches!(a.try_recv(), Err(crossbeam_channel::TryRecvError::Empty))
                && listener.accept().is_err()
        );
        if expires {
            assert!(
                matches!(b.recv_timeout(WAIT),Ok(FetchEvent::Response(key,Err(e))) if key==id && matches!(&e, crate::broker::FetchFailure::Network(msg) if msg.contains("timed out")))
            );
            assert_eq!(transport.waiting(), 0);
        }
        held[0].write_all(OK).unwrap();
        assert!(matches!(
            a.recv_timeout(WAIT),
            Ok(FetchEvent::Response(_, Ok(_)))
        ));
        if expires {
            held[0].set_nonblocking(true).unwrap();
            assert_eq!(
                held[0].peek(&mut [0]).unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
        } else {
            receive(&held[0]);
            held[0].write_all(OK).unwrap();
            assert!(matches!(b.recv_timeout(WAIT),Ok(FetchEvent::Response(key,Ok(_))) if key==id));
        }
        assert!(
            listener.accept().is_err()
                && matches!(b.try_recv(), Err(crossbeam_channel::TryRecvError::Empty))
        );
        broker.shutdown();
    }
}

#[test]
fn sixty_four_pool_waits_share_start_slots_across_origins() {
    let (peer, x) = endpoint();
    let (other, y) = endpoint();
    let net = client(None);
    let transport = net.transport.clone();
    let broker = spawn_network_process(net);
    let root = broker.create_renderer_handle();
    let a = root.subscribe_fetches(WAIT).unwrap();
    let b = root.subscribe_fetches(WAIT).unwrap();
    let mut held = Vec::new();
    for _ in 0..6 {
        start(&a, &x);
        held.push(accept(&peer));
    }
    let ids: Vec<_> = (0..64).map(|_| start(&b, &x)).collect();
    wait_for_pool(&transport, &b, 64);
    let waiting = b.submit(y.clone(), None).unwrap();
    let expired = b
        .submit(y, Some(Instant::now() + Duration::from_millis(100)))
        .unwrap();
    assert!(matches!(b.recv_timeout(WAIT),Ok(FetchEvent::NotStarted(key)) if key==expired));
    assert!(other.accept().is_err());
    held[0].write_all(OK).unwrap();
    receive(&held[0]);
    assert!(matches!(
        b.try_recv(),
        Err(crossbeam_channel::TryRecvError::Empty)
    ));
    held[0].write_all(OK).unwrap();
    assert!(
        matches!(b.recv_timeout(WAIT),Ok(FetchEvent::Response(key,Ok(_))) if ids.contains(&key))
    );
    assert!(matches!(b.recv_timeout(WAIT),Ok(FetchEvent::Started(key,_)) if key==waiting));
    let _socket = accept(&other);
    broker.shutdown();
}

#[test]
fn another_origin_uses_the_last_start_or_the_one_returned_by_timeout() {
    for full in [false, true] {
        let (peer, busy) = endpoint();
        let (other, idle) = endpoint();
        let mut short = busy.clone();
        short.url.set_path("/expires");
        let net = client(Some(short.url.clone()));
        let transport = net.transport.clone();
        let broker = spawn_network_process(net);
        let root = broker.create_renderer_handle();
        let holder = root.subscribe_fetches(WAIT).unwrap();
        let waiter = root.subscribe_fetches(WAIT).unwrap();
        let mut held = Vec::new();
        for _ in 0..6 {
            start(&holder, &busy);
            held.push(accept(&peer));
        }
        for _ in 0..63 {
            start(&waiter, &busy);
        }
        wait_for_pool(&transport, &waiter, 63);
        let expired = full.then(|| start(&waiter, &short));
        wait_for_pool(&transport, &waiter, if full { 64 } else { 63 });
        let waiting = waiter.submit(idle, None).unwrap();
        if let Some(id) = expired {
            assert!(matches!(waiter.recv_timeout(WAIT),
                Ok(FetchEvent::Response(key,Err(e))) if key == id && matches!(&e, crate::broker::FetchFailure::Network(msg) if msg.contains("timed out"))));
        }
        assert!(matches!(waiter.recv_timeout(WAIT),
            Ok(FetchEvent::Started(key,_)) if key == waiting));
        let _socket = accept(&other);
        assert_eq!(transport.waiting(), 63);
        assert!(
            peer.accept().is_err()
                && matches!(
                    holder.try_recv(),
                    Err(crossbeam_channel::TryRecvError::Empty)
                )
        );
        broker.shutdown();
    }
}

#[test]
fn the_fifth_client_needs_a_broker_slot_even_for_an_idle_origin() {
    let (peer, busy) = endpoint();
    let (other, idle) = endpoint();
    let net = client(None);
    let transport = net.transport.clone();
    let broker = spawn_network_process(net);
    let root = broker.create_renderer_handle();
    let clients: Vec<_> = (0..5)
        .map(|_| root.subscribe_fetches(WAIT).unwrap())
        .collect();
    let mut held = Vec::new();
    for (i, sub) in clients[..4].iter().enumerate() {
        for j in 0..64 {
            start(sub, &busy);
            if i == 0 && j < 6 {
                held.push(accept(&peer));
            }
        }
    }
    let fifth = &clients[4];
    wait_for_pool(&transport, fifth, 250);
    let id = fifth.submit(idle.clone(), None).unwrap();
    let expired = fifth
        .submit(idle, Some(Instant::now() + Duration::from_millis(100)))
        .unwrap();
    assert!(matches!(fifth.recv_timeout(WAIT),
        Ok(FetchEvent::NotStarted(key)) if key == expired));
    assert!(other.accept().is_err());
    held[0].write_all(OK).unwrap();
    assert!(matches!(fifth.recv_timeout(WAIT),
        Ok(FetchEvent::Started(key,_)) if key == id));
    let _socket = accept(&other);
    broker.shutdown();
}
