use super::*;

#[test]
fn queued_completion_cannot_settle_a_timed_out_call_again() {
    let handle = NetworkHandle::disconnected();
    let (tx, rx) = crossbeam_channel::bounded(1);
    tx.try_send(Err("completed".into())).unwrap();
    assert!(handle
        .wait_for_fetch(FetchId::next(), std::time::Instant::now(), rx)
        .unwrap_err()
        .contains("timeout"));
    assert!(tx
        .try_send(Err("late".into()))
        .unwrap_err()
        .is_disconnected());
    assert!(handle.drain_events().is_empty());
}

#[test]
fn unregister_between_check_and_send_settles_each_fetch_once() {
    for blocking in [false, true] {
        let broker = spawn_network_process(NetClient::default());
        let (owner, handle) = broker.create_root();
        let first = FetchId::next();
        handle.pending.reserve(first);
        assert!(!handle.check_unregistered());
        owner.end();
        let last = FetchId::next();
        let mut expected = vec![first];
        if blocking {
            assert_eq!(
                handle
                    .submit_blocking(last, Request::default(), Duration::from_secs(30), None)
                    .unwrap_err(),
                "renderer unregistered"
            );
        } else {
            handle.submit_async(last, Request::default(), false);
            expected.push(last);
        }
        // The unregister marker's sender may still be flushing the local reply.
        broker.shutdown();
        let actual: Vec<_> = handle
            .drain_events()
            .into_iter()
            .map(|event| {
                let NetworkToRenderer::FetchResponse(id, Err(error)) = event else {
                    panic!("expected a terminal error");
                };
                assert_eq!(error, crate::broker::FetchFailure::Retired);
                id
            })
            .collect();
        assert_eq!(actual, expected);
        assert!(handle.drain_events().is_empty());
        assert!(handle.pending.is_empty());
    }
}

#[test]
fn a_frame_network_requires_the_first_registration_to_finish() {
    let process = spawn_network_process(NetClient::default());
    let root = process.create_renderer_handle();
    let (tx, rx) = crossbeam_channel::unbounded();
    let client = Arc::new(NetClient::new_credentialless());
    let (done, finished) = crossbeam_channel::bounded(1);
    let thread = std::thread::spawn(move || {
        let receive = || rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let NetworkProcessControl::RegisterRenderer {
            client_id, ack_tx, ..
        } = receive()
        else {
            panic!("expected registration");
        };
        // The withdrawal proves the deadline passed without a scheduling assumption.
        assert!(
            matches!(receive(), NetworkProcessControl::UnregisterRenderer { client_id: withdrawn } if withdrawn == client_id)
        );
        assert!(matches!(receive(), NetworkProcessControl::Shutdown));
        let mut requests = crate::broker::requests::Requests::new();
        assert!(ack_tx.send(requests.register(client_id)).is_err());
        done.send(()).unwrap();
    });
    let result = root.create_frame_network(|| {
        Ok(NetworkProcessHandle {
            lifetime: BrokerLifetime::default(),
            control_tx: Arc::new(tx),
            cookie_jar: client.cookie_jar_arc(),
            thread: Some(thread),
        })
    });
    assert!(result.is_err());
    finished.try_recv().unwrap();
    assert!(!root.retirement().retired());
}

#[test]
fn retired_frame_broker_exits_while_the_parent_keeps_its_handle() {
    let process = spawn_network_process(NetClient::default());
    let root = process.create_renderer_handle();
    let (_frame, mut dedicated) = root
        .create_frame_network(|| Ok(spawn_network_process(NetClient::default())))
        .unwrap()
        .unwrap();
    let thread = dedicated.thread.take().unwrap();
    let (done, rx) = crossbeam_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = done.send(thread.join().is_ok());
    });
    root.scope.end();
    assert_eq!(rx.recv_timeout(Duration::from_secs(3)), Ok(true));
    assert_ne!(process.create_renderer_handle().client_id(), 0);
}

#[test]
fn offline_and_retired_sources_have_distinct_registration_results() {
    assert!(matches!(
        NetworkHandle::disconnected().try_create_sibling_handle(),
        Ok(None)
    ));
    let process = spawn_network_process(NetClient::default());
    let (owner, source) = process.create_root();
    let child = source.try_create_sibling_handle().unwrap().unwrap();
    assert_ne!(child.client_id(), source.client_id());
    let retirement = child.retirement();
    drop(child);
    assert!(retirement.retired());
    assert!(!source.retirement().retired());
    owner.end();
    assert!(matches!(
        source.try_create_sibling_handle(),
        Err(super::super::RegistrationError::Disconnected)
    ));
}

#[cfg(feature = "test-hooks")]
#[test]
fn retired_mock_refuses_registration() {
    let root = NetworkHandle::mock_with_responses(Vec::new());
    root.scope.end();
    assert!(root.create_sibling_handle().mock_responses.is_none());
    assert!(matches!(
        root.subscribe_fetches(Duration::from_secs(1)),
        Err(super::super::RegistrationError::Disconnected)
    ));
}
