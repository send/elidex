//! A synchronous fetch has exactly one private return path.
use super::super::{
    requests::Requests, BrokerRequest, FetchId, NetworkHandle, NetworkToRenderer, Request, WsEvent,
};
use std::time::Duration;

#[test]
fn blocking_wait_leaves_other_events_in_place() {
    let mut handle = NetworkHandle::disconnected();
    let (responses, rx) = crossbeam_channel::unbounded();
    handle.response_rx = rx;
    let other = FetchId::next();
    handle.outstanding_fetches.borrow_mut().insert(other);
    responses
        .send(NetworkToRenderer::FetchResponse(other, Err("other".into())))
        .unwrap();
    responses
        .send(NetworkToRenderer::WebSocketEvent(1, WsEvent::BytesSent(2)))
        .unwrap();
    let (tx, rx) = crossbeam_channel::bounded(1);
    tx.try_send(Err("target".into())).unwrap();
    assert_eq!(
        handle
            .wait_for_fetch(
                FetchId::next(),
                std::time::Instant::now() + Duration::from_secs(5),
                rx
            )
            .unwrap_err(),
        "target"
    );
    assert_eq!(handle.response_rx.len(), 2);
    assert!(handle.buffered.borrow().is_empty());
    assert!(
        matches!(handle.drain_events().as_slice(), [NetworkToRenderer::FetchResponse(id, Err(e)), NetworkToRenderer::WebSocketEvent(1,_)] if *id==other && e=="other")
    );
}

#[test]
fn unread_blocking_request_disconnects_on_retirement() {
    let mut handle = NetworkHandle::disconnected();
    let mut requests = Requests::new();
    handle.request_tx = requests.register(1);
    let (responses, rx) = crossbeam_channel::unbounded();
    handle.response_rx = rx;
    let (tx, answer) = crossbeam_channel::bounded(1);
    let id = FetchId::next();
    handle
        .request_tx
        .send(BrokerRequest::Scheduled(
            id,
            Request::default(),
            None,
            Some(tx),
        ))
        .unwrap();
    responses
        .send(NetworkToRenderer::RendererUnregistered)
        .unwrap();
    requests.remove(1);
    assert_eq!(
        handle
            .wait_for_fetch(
                id,
                std::time::Instant::now() + Duration::from_secs(5),
                answer
            )
            .unwrap_err(),
        "renderer unregistered"
    );
    assert!(handle.drain_events().is_empty());
}
