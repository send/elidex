//! `NetworkRoot::end` ends a handle with all of its siblings, and no other handle.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::time::Duration;

use crossbeam_channel::{unbounded, Receiver};

use super::super::*;
use super::test_client;

/// The limit of a wait for something that must happen.
const LIMIT: Duration = Duration::from_secs(20);

/// A server that reads each request and hands its connection over unanswered.
fn unanswered() -> (url::Url, Receiver<TcpStream>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let (accepted, connections) = unbounded();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let _ = stream.read(&mut [0; 1024]);
            if accepted.send(stream).is_err() {
                return;
            }
        }
    });
    (url, connections)
}

/// Fetches `url` on a thread of its own; the handle comes back with the result.
fn fetch(
    handle: NetworkHandle,
    url: &url::Url,
) -> Receiver<(NetworkHandle, Result<Response, String>)> {
    let request = Request {
        method: "GET".to_string(),
        url: url.clone(),
        ..Default::default()
    };
    let (done, result) = unbounded();
    std::thread::spawn(move || {
        let response = handle.fetch_blocking(request);
        let _ = done.send((handle, response));
    });
    result
}

#[test]
fn root_end_ends_all_siblings_and_later_ones_and_no_other_handle() {
    let process = spawn_network_process(test_client());
    let (owner, first) = process.create_root();
    let sibling = first.create_sibling_handle();
    let nested = sibling.create_sibling_handle();
    let other = process.create_renderer_handle();

    let (url, connections) = unanswered();
    let members = [first, sibling, nested].map(|handle| fetch(handle, &url));
    let _held = [(); 3].map(|()| connections.recv_timeout(LIMIT).unwrap());
    let (url, connections) = unanswered();
    let answered = fetch(other, &url);
    let mut connection = connections.recv_timeout(LIMIT).unwrap();

    owner.end();

    for member in members {
        let (handle, response) = member.recv_timeout(LIMIT).expect("the fetch must end");
        assert!(response.is_err());
        let late = handle.create_sibling_handle();
        assert!(late.unregistered.load(Ordering::Acquire));
        assert!(late
            .request_tx
            .send(BrokerRequest::Message(RendererToNetwork::Shutdown))
            .is_err());
    }
    connection
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
        .unwrap();
    let (other, response) = answered.recv_timeout(LIMIT).unwrap();
    assert_eq!(response.unwrap().status, 200);
    assert!(!other
        .create_sibling_handle()
        .unregistered
        .load(Ordering::Acquire));
}

#[test]
fn a_tab_outlives_its_first_document_and_cancels_a_dedicated_fetch() {
    let process = spawn_network_process(test_client());
    let (owner, first) = process.create_root();
    let second = first.create_sibling_handle();
    drop(first);
    let (frame, _broker) = second
        .create_frame_network(|| Ok(spawn_network_process(test_client())))
        .unwrap()
        .unwrap();
    let (url, connections) = unanswered();
    let answered = fetch(frame, &url);
    let _held = connections.recv_timeout(LIMIT).unwrap();
    owner.end();
    let (frame, response) = answered.recv_timeout(LIMIT).unwrap();
    assert!(response.is_err());
    assert!(matches!(
        frame.subscribe_fetches(LIMIT),
        Err(RegistrationError::Disconnected)
    ));
    assert!(frame
        .create_frame_network(|| panic!("late spawn"))
        .unwrap()
        .is_none());
}

#[test]
fn retirement_during_spawn_discards_the_whole_broker() {
    let process = spawn_network_process(test_client());
    let (owner, root) = process.create_root();
    let frame = root
        .create_frame_network(|| {
            owner.end();
            Ok(spawn_network_process(test_client()))
        })
        .unwrap();
    assert!(frame.is_none());
}

#[test]
fn dropping_the_root_stops_its_renderer_but_spares_another_root() {
    let broker = spawn_network_process(test_client());
    let (owner, renderer) = broker.create_root();
    let (other_owner, other) = broker.create_root();
    let sub = renderer.subscribe_fetches(LIMIT).unwrap();
    drop(owner);
    assert!(sub.submit(Request::default(), None).is_err());
    assert_eq!(renderer.create_sibling_handle().client_id(), 0);
    assert_ne!(other.create_sibling_handle().client_id(), 0);
    other_owner.end();
    other_owner.end();
    assert_eq!(other.create_sibling_handle().client_id(), 0);
}

#[test]
fn subscription_follows_its_renderer_not_its_sibling() {
    let broker = spawn_network_process(test_client());
    let (_owner, renderer) = broker.create_root();
    let sibling = renderer.create_sibling_handle();
    let sub = renderer.subscribe_fetches(LIMIT).unwrap();
    drop(renderer);
    assert!(sub.submit(Request::default(), None).is_err());
    assert!(sibling.subscribe_fetches(LIMIT).is_ok());
}

#[test]
fn ending_root_inside_visit_replaces_only_unread_successes() {
    let broker = spawn_network_process(test_client());
    let (owner, renderer) = broker.create_root();
    let first = FetchId::next();
    let second = FetchId::next();
    for id in [first, second] {
        renderer.local_reply(id, Ok(super::ok_response()));
    }
    let mut seen = Vec::new();
    renderer.visit_fetches(|id, value| {
        seen.push((id, value.map(|r| r.status)));
        owner.end();
        true
    });
    assert_eq!(
        seen,
        [
            (first, Ok(200)),
            (second, Err(crate::broker::FetchFailure::Retired))
        ]
    );
    renderer.visit_fetches(|_, _| panic!("duplicate terminal"));
}

#[test]
fn blocking_success_is_committed_at_consumption() {
    let broker = spawn_network_process(test_client());
    let (owner, renderer) = broker.create_root();
    for retire in [false, true] {
        let id = FetchId::next();
        let (tx, rx) = crossbeam_channel::bounded(1);
        tx.send(Ok(super::ok_response())).unwrap();
        renderer
            .scope
            .registry()
            .with_client(renderer.client_id, |dest| {
                assert!(dest.blocking.insert(id, tx).is_none());
            })
            .unwrap();
        if retire {
            owner.end();
        }
        let value = renderer.wait_for_fetch(id, std::time::Instant::now() + LIMIT, rx);
        if retire {
            assert_eq!(value.unwrap_err(), crate::broker::FetchFailure::Retired);
        } else {
            assert_eq!(value.unwrap().status, 200);
        }
    }
}

#[cfg(feature = "test-hooks")]
#[test]
fn subscriber_consumption_after_renderer_drop_sees_only_one_abort() {
    for retire_first in [false, true] {
        let reply = super::ok_response();
        let request = Request {
            url: reply.url.clone(),
            ..Default::default()
        };
        let renderer = NetworkHandle::mock_with_responses(vec![(request.url.clone(), Ok(reply))]);
        let sub = renderer.subscribe_fetches(LIMIT).unwrap();
        let id = sub.submit(request, None).unwrap();
        assert!(matches!(sub.try_recv(), Ok(FetchEvent::Started(key, _)) if key == id));
        let mut select = crossbeam_channel::Select::new();
        let index = sub.register(&mut select);
        assert_eq!(select.ready_timeout(LIMIT).unwrap(), index);
        if retire_first {
            drop(renderer);
            assert!(sub.submit(Request::default(), None).is_err());
            assert!(
                matches!(sub.try_recv(), Ok(FetchEvent::Response(key, Err(e))) if key == id && e == crate::broker::FetchFailure::Retired)
            );
        } else {
            assert!(
                matches!(sub.try_recv(), Ok(FetchEvent::Response(key, Ok(r))) if key == id && r.status == 200)
            );
            drop(renderer);
        }
        assert!(matches!(
            sub.try_recv(),
            Err(crossbeam_channel::TryRecvError::Disconnected)
        ));
    }
}
