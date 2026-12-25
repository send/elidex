use super::*;
use crate::broker::requests::RequestSender;

fn register(
    state: &mut NetworkProcessState,
    client_id: u64,
) -> (
    RequestSender,
    crossbeam_channel::Receiver<NetworkToRenderer>,
) {
    let (response_tx, replies) = crossbeam_channel::unbounded();
    let (ack_tx, ack) = crossbeam_channel::bounded(1);
    assert!(
        state.handle_control(NetworkProcessControl::RegisterRenderer {
            client_id,
            response_tx,
            ack_tx
        })
    );
    (ack.try_recv().unwrap(), replies)
}

fn fetch(sender: &RequestSender) -> FetchId {
    let id = FetchId::next();
    sender
        .send(BrokerRequest::Fetch(id, Request::default()))
        .unwrap();
    id
}

#[test]
fn connection_order_decides_admission_at_capacity() {
    let mut state = NetworkProcessState::new(2);
    // Occupy the workers without starting I/O, leaving two admission slots.
    state.active_workers = 2;
    let (a, replies_a) = register(&mut state, 1);
    let (b, replies_b) = register(&mut state, 2);
    let first = fetch(&a);
    let second = fetch(&b);
    let last = fetch(&a);
    state.drain_requests(&Arc::new(NetClient::default()));
    let order: Vec<_> = state
        .waiting
        .iter()
        .map(|entry| (entry.0, entry.1))
        .collect();
    assert_eq!(order, [(1, first), (2, second)]);
    assert!(
        matches!(replies_a.try_recv(), Ok(NetworkToRenderer::FetchResponse(id, Err(_))) if id == last)
    );
    assert!(replies_b.is_empty());
}

#[test]
fn connection_close_retires_only_its_own_receiver() {
    let mut state = NetworkProcessState::new(1);
    state.active_workers = 1;
    let (a, replies) = register(&mut state, 1);
    let (b, _live) = register(&mut state, 2);
    drop(a);
    let id = fetch(&b);
    state.drain_requests(&Arc::new(NetClient::default()));
    assert!(matches!(
        replies.try_recv(),
        Ok(NetworkToRenderer::RendererUnregistered)
    ));
    assert!(!state.clients.contains_key(&1));
    assert_eq!(state.waiting[0].1, id);
}

#[test]
fn connection_turn_budget_is_shared_and_includes_retired_requests() {
    let mut state = NetworkProcessState::new(1);
    state.active_workers = 1;
    let (a, _old) = register(&mut state, 1);
    let (b, _live) = register(&mut state, 2);
    for _ in 0..32 {
        fetch(&a);
        b.send(BrokerRequest::Message(RendererToNetwork::WebSocketClose(0)))
            .unwrap();
    }
    let id = fetch(&b);
    state.handle_control(NetworkProcessControl::UnregisterRenderer { client_id: 1 });
    let client = Arc::new(NetClient::default());
    state.drain_requests(&client);
    assert!(state.waiting.is_empty());
    state.drain_requests(&client);
    assert_eq!(state.waiting[0].1, id);
}
