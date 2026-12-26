use super::*;
use crate::broker::requests::RequestSender;

fn register(
    state: &mut NetworkProcessState,
    client_id: u64,
) -> (
    RequestSender,
    crossbeam_channel::Receiver<NetworkToRenderer>,
) {
    register_family(state, client_id, NetworkFamily(client_id))
}

fn register_family(
    state: &mut NetworkProcessState,
    client_id: u64,
    family: NetworkFamily,
) -> (
    RequestSender,
    crossbeam_channel::Receiver<NetworkToRenderer>,
) {
    let (response_tx, replies) = crossbeam_channel::unbounded();
    let (ack_tx, ack) = crossbeam_channel::bounded(1);
    assert!(
        state.handle_control(NetworkProcessControl::RegisterRenderer {
            client_id,
            family,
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

#[test]
fn end_family_removes_waiting_and_pending_requests_in_order() {
    let mut state = NetworkProcessState::new(4);
    state.active_workers = 4;
    let client = Arc::new(NetClient::default());
    let family = NetworkFamily(1);
    let (a, _ra) = register(&mut state, 1);
    let (b, _rb) = register_family(&mut state, 2, family);
    let (other, _rc) = register(&mut state, 3);
    fetch(&a);
    fetch(&b);
    state.drain_requests(&client);
    assert_eq!(state.waiting.len(), 2);
    let first = fetch(&other);
    for _ in 0..64 {
        fetch(&a);
        fetch(&b);
    }
    let second = fetch(&other);
    state.handle_control(NetworkProcessControl::EndFamily(family));
    assert!(state.waiting.is_empty());
    for sender in [a, b] {
        assert!(sender
            .send(BrokerRequest::Message(RendererToNetwork::Shutdown))
            .is_err());
    }
    let third = fetch(&other);
    state.drain_requests(&client);
    let order: Vec<_> = state.waiting.iter().map(|entry| entry.1).collect();
    assert_eq!(order, [first, second, third]);
    assert!(state.requests.next().is_none());
}

#[test]
fn ended_family_declines_registration_without_a_receiver() {
    let mut state = NetworkProcessState::new(1);
    let family = NetworkFamily(1);
    state.handle_control(NetworkProcessControl::EndFamily(family));
    let (response_tx, _responses) = crossbeam_channel::unbounded();
    let (ack_tx, ack) = crossbeam_channel::bounded(1);
    state.handle_control(NetworkProcessControl::RegisterRenderer {
        client_id: 2,
        family,
        response_tx,
        ack_tx,
    });
    assert!(matches!(ack.try_recv(), Err(TryRecvError::Disconnected)));
    assert!(!state.clients.contains_key(&2));
    assert!(state.requests.next().is_none());
}

#[test]
fn unregister_publishes_marker_before_retiring_inbox() {
    let mut state = NetworkProcessState::new(1);
    let (sender, _) = register(&mut state, 1);
    // Wait for the real unregister path to offer the marker. A zero-capacity
    // channel keeps send blocked until recv, and ready does not consume it.
    let (tx, rx) = crossbeam_channel::bounded(0);
    state.clients.get_mut(&1).unwrap().response_tx = tx;
    let broker = std::thread::spawn(move || state.unregister_client(1));
    let mut select = crossbeam_channel::Select::new();
    select.recv(&rx);
    select.ready_timeout(Duration::from_secs(5)).unwrap();
    let request = || BrokerRequest::Fetch(FetchId::next(), Request::default());
    let during = sender.send(request());
    assert!(matches!(
        rx.recv().unwrap(),
        NetworkToRenderer::RendererUnregistered
    ));
    broker.join().unwrap();
    assert!(during.is_ok());
    assert!(sender.send(request()).is_err());
}
