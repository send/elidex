//! A synchronous fetch has exactly one private return path.
use super::super::{FetchId, NetworkHandle, NetworkToRenderer, WsEvent};
use std::time::Duration;

#[test]
fn blocking_wait_leaves_other_events_in_place() {
    let mut handle = NetworkHandle::disconnected();
    let (responses, rx) = handle.pending.channel();
    handle.response_rx = rx;
    let other = FetchId::next();
    handle.pending.reserve(other);
    responses
        .send(NetworkToRenderer::FetchResponse(
            other,
            Err(crate::broker::FetchFailure::Network("other".into())),
        ))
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
        matches!(handle.drain_events().as_slice(), [NetworkToRenderer::FetchResponse(id, Err(e)), NetworkToRenderer::WebSocketEvent(1,_)] if *id==other && *e == crate::broker::FetchFailure::Network("other".into()))
    );
}
