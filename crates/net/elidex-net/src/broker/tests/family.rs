//! `end_family` ends a handle with all of its siblings, and no other handle.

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
fn end_family_ends_all_siblings_and_later_ones_and_no_other_handle() {
    let process = spawn_network_process(test_client());
    let first = process.create_renderer_handle();
    let sibling = first.create_sibling_handle();
    let nested = sibling.create_sibling_handle();
    let other = process.create_renderer_handle();
    let family = first.family();

    let (url, connections) = unanswered();
    let members = [first, sibling, nested].map(|handle| fetch(handle, &url));
    let _held = [(); 3].map(|()| connections.recv_timeout(LIMIT).unwrap());
    let (url, connections) = unanswered();
    let answered = fetch(other, &url);
    let mut connection = connections.recv_timeout(LIMIT).unwrap();

    process.end_family(family);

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
    let first = process.create_renderer_handle();
    let family = first.family();
    let second = first.create_sibling_handle();
    drop(first);
    let (frame, _broker) = second
        .create_frame_network(|| Ok(spawn_network_process(test_client())))
        .unwrap()
        .unwrap();
    let (url, connections) = unanswered();
    let answered = fetch(frame, &url);
    let _held = connections.recv_timeout(LIMIT).unwrap();
    process.end_family(family);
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
    let root = process.create_renderer_handle();
    let frame = root
        .create_frame_network(|| {
            process.end_family(root.family());
            Ok(spawn_network_process(test_client()))
        })
        .unwrap();
    assert!(frame.is_none());
}
