use super::*;

#[test]
fn quiet_worker_disconnect_wakes_before_thread_exit() {
    use crate::app::{
        repaint::Repaint,
        test_support::{base, held_exit_wake},
    };
    for hidden in [false, true] {
        for panic_on_exit in [false, true] {
            let mut coordinator = SwCoordinator::new();
            let (wake, events, release) = held_exit_wake();
            let (parent, worker) = elidex_plugin::channel_pair();
            let worker = worker.with_send_wake(wake.into());
            let thread = std::thread::spawn(move || {
                let _worker = worker;
                assert!(!panic_on_exit, "simulated worker failure");
            });
            let mut handle = SwHandle::new(
                base(),
                base(),
                parent,
                elidex_plugin::ClosingFlag::default(),
                thread,
            );
            handle.set_state(SwState::Activated);
            coordinator.handles.insert(base().to_string(), handle);
            let mut repaint = Repaint::default();
            repaint.set_occluded(hidden);
            events
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            assert!(coordinator.handles[base().as_str()].is_alive());
            coordinator.tick();
            assert!(coordinator.handles.is_empty());
            assert!(matches!(
                coordinator.drain_client_broadcasts().as_slice(),
                [SwClientBroadcast::StateChanged {
                    state: SwState::Redundant,
                    ..
                }]
            ));
            release.send(()).unwrap();
            coordinator.tick();
            assert!(coordinator.drain_client_broadcasts().is_empty());
            assert!(events
                .recv_timeout(std::time::Duration::from_secs(5))
                .is_err());
            assert_eq!(
                repaint.before_wait(std::time::Instant::now(), || panic!("unexpected redraw")),
                winit::event_loop::ControlFlow::Wait
            );
        }
    }
}

#[test]
fn client_state_to_snapshot_converts_all_enum_variants() {
    let cases = [
        (
            ClientType::Window,
            FrameType::TopLevel,
            VisibilityState::Visible,
            true,
        ),
        (
            ClientType::Worker,
            FrameType::Nested,
            VisibilityState::Hidden,
            false,
        ),
        (
            ClientType::SharedWorker,
            FrameType::Auxiliary,
            VisibilityState::Visible,
            true,
        ),
        (
            ClientType::Window,
            FrameType::None,
            VisibilityState::Hidden,
            false,
        ),
    ];

    for (client_type, frame_type, visibility, focused) in cases {
        let state = ClientState {
            id: "client-id".to_owned(),
            url: "https://example.com/page".to_owned(),
            client_type,
            frame_type,
            visibility,
            focused,
        };
        let snap = client_state_to_snapshot(&state);

        assert_eq!(snap.id, state.id);
        assert_eq!(snap.url, state.url);
        assert_eq!(snap.focused, focused);

        let expected_type = match client_type {
            ClientType::Window => elidex_api_sw::ClientType::Window,
            ClientType::Worker => elidex_api_sw::ClientType::Worker,
            ClientType::SharedWorker => elidex_api_sw::ClientType::SharedWorker,
        };
        let expected_frame = match frame_type {
            FrameType::TopLevel => elidex_api_sw::FrameType::TopLevel,
            FrameType::Nested => elidex_api_sw::FrameType::Nested,
            FrameType::Auxiliary => elidex_api_sw::FrameType::Auxiliary,
            FrameType::None => elidex_api_sw::FrameType::None,
        };
        let expected_vis = match visibility {
            VisibilityState::Visible => elidex_api_sw::VisibilityState::Visible,
            VisibilityState::Hidden => elidex_api_sw::VisibilityState::Hidden,
        };
        assert_eq!(snap.client_type, expected_type);
        assert_eq!(snap.frame_type, expected_frame);
        assert_eq!(snap.visibility, expected_vis);
    }
}

// --- 2e-b settle-deliver round-trips ---
//
// These exercise the browser→content half of the SW client-request cutover:
// the `SwCoordinator` handlers 2e-b adds (`update` / `unregister_and_reply`
// / `post_message_to_worker`) must emit the `BrowserToContent` reply that the
// content-thread `deliver_sw_client_update` bracket settles the client
// promise from. The content/VM half (promise resolution + event firing) is
// covered by `elidex-js` `tests_service_worker_client` (register/unregister
// resolve, worker identity). NOTE: the shell lib does not yet compile during
// the in-progress S5-6b flip (20 stage-2f errors), so these do not run until
// stage 3 — they are written to pass then.

/// A `BrowserToContent` reply channel end (what a coordinator handler sends
/// on) plus the content-side end that reads it back.
fn reply_pair() -> (
    elidex_plugin::LocalChannel<crate::ipc::BrowserToContent, crate::ipc::ContentToBrowser>,
    elidex_plugin::LocalChannel<crate::ipc::ContentToBrowser, crate::ipc::BrowserToContent>,
) {
    elidex_plugin::channel_pair::<crate::ipc::BrowserToContent, crate::ipc::ContentToBrowser>()
}

fn reg_at(scope: &str, script: &str, state: SwState, uvc: UpdateViaCache) -> SwRegistration {
    SwRegistration {
        scope: url::Url::parse(scope).unwrap(),
        script_url: url::Url::parse(script).unwrap(),
        state,
        script_hash: None,
        last_update_check: None,
        update_via_cache: uvc,
    }
}

#[test]
fn registration_acquires_cache_only_after_validation() {
    use elidex_api_sw::SwRegisterError;
    use elidex_net::broker::NetworkHandle;

    let page = url::Url::parse("https://example.com/").unwrap();
    let script = page.join("app/sw.js").unwrap();
    for (path, available, expected) in [
        ("other/", true, (0, 0, 0)),
        ("app/", false, (1, 0, 0)),
        ("app/", true, (1, 1, 1)),
    ] {
        let scope = page.join(path).unwrap();
        let mut coord = SwCoordinator::with_persistence(SwPersistence::open_in_memory().unwrap());
        let (browser, content) = reply_pair();
        let mut opens = 0;
        let mut starts = 0;
        coord.register(
            &script,
            &scope,
            &page,
            UpdateViaCache::None,
            |validated| {
                assert_eq!(validated, &scope);
                opens += 1;
                available.then(|| Arc::new(Mutex::new(SqliteConnection::open_in_memory().unwrap())))
            },
            || {
                starts += 1;
                NetworkHandle::mock_with_responses(vec![])
            },
            &browser,
        );
        let saved = coord.persistence.as_ref().unwrap().load_all().unwrap();
        assert_eq!((opens, coord.registration_saves, starts), expected);
        assert_eq!(saved.len(), expected.1);
        assert_eq!(coord.store.all().len(), expected.1);
        assert_eq!(coord.handles.len(), expected.2);
        let Ok(crate::ipc::BrowserToContent::SwRegistered(reply)) = content.try_recv() else {
            panic!("expected a registration reply");
        };
        assert_eq!(reply.scope, scope);
        assert_eq!(reply.success, starts == 1);
        assert_eq!(reply.worker.is_some(), reply.success);
        match expected {
            (0, _, _) => assert!(matches!(
                reply.error,
                Some(SwRegisterError::SecurityError(_))
            )),
            (1, 0, _) => assert!(matches!(reply.error, Some(SwRegisterError::TypeError(_)))),
            _ => assert!(reply.error.is_none()),
        }
        assert!(content.try_recv().is_err());
    }
}

#[test]
fn update_existing_registration_settles_with_worker_and_cache() {
    let mut coord = SwCoordinator::new();
    let scope = url::Url::parse("https://example.com/app/").unwrap();
    coord.store.register(reg_at(
        "https://example.com/app/",
        "https://example.com/sw.js",
        SwState::Activated,
        UpdateViaCache::None,
    ));

    let (browser_end, content_end) = reply_pair();
    coord.update(&scope, &browser_end);

    match content_end.try_recv() {
        Ok(crate::ipc::BrowserToContent::SwRegistered(data)) => {
            assert_eq!(data.scope, scope);
            assert!(data.success);
            assert!(data.error.is_none());
            let worker = data.worker.expect("worker snapshot on success");
            assert_eq!(worker.script_url, "https://example.com/sw.js");
            assert_eq!(worker.state, SwState::Activated);
            assert_eq!(data.update_via_cache, UpdateViaCache::None);
        }
        other => panic!("expected SwRegistered, got {other:?}"),
    }
}

#[test]
fn update_missing_registration_replies_typeerror() {
    let mut coord = SwCoordinator::new();
    let scope = url::Url::parse("https://example.com/nope/").unwrap();

    let (browser_end, content_end) = reply_pair();
    coord.update(&scope, &browser_end);

    match content_end.try_recv() {
        Ok(crate::ipc::BrowserToContent::SwRegistered(data)) => {
            assert!(!data.success);
            assert!(data.worker.is_none());
            assert!(matches!(
                data.error,
                Some(elidex_api_sw::SwRegisterError::TypeError(_))
            ));
        }
        other => panic!("expected SwRegistered failure, got {other:?}"),
    }
}

#[test]
fn unregister_and_reply_removes_and_settles_true() {
    let mut coord = SwCoordinator::new();
    let scope = url::Url::parse("https://example.com/app/").unwrap();
    coord.store.register(reg_at(
        "https://example.com/app/",
        "https://example.com/sw.js",
        SwState::Activated,
        UpdateViaCache::default(),
    ));
    assert!(coord.store.get_by_scope(&scope).is_some());

    let (browser_end, content_end) = reply_pair();
    coord.unregister_and_reply(&scope, &browser_end);

    match content_end.try_recv() {
        Ok(crate::ipc::BrowserToContent::SwUnregistered { scope: s, success }) => {
            assert_eq!(s, scope);
            assert!(success);
        }
        other => panic!("expected SwUnregistered, got {other:?}"),
    }
    assert!(coord.store.get_by_scope(&scope).is_none());
}

#[test]
fn unregister_and_reply_missing_settles_false() {
    let mut coord = SwCoordinator::new();
    let scope = url::Url::parse("https://example.com/nope/").unwrap();

    let (browser_end, content_end) = reply_pair();
    coord.unregister_and_reply(&scope, &browser_end);

    match content_end.try_recv() {
        Ok(crate::ipc::BrowserToContent::SwUnregistered { success, .. }) => {
            assert!(!success);
        }
        other => panic!("expected SwUnregistered, got {other:?}"),
    }
}

#[test]
fn post_message_to_worker_reaches_sw_channel() {
    let mut coord = SwCoordinator::new();
    let scope = url::Url::parse("https://example.com/app/").unwrap();
    let script = url::Url::parse("https://example.com/sw.js").unwrap();

    // Install a handle whose worker end we can read back.
    let (parent_ch, worker_ch) =
        elidex_plugin::channel_pair::<elidex_api_sw::ContentToSw, elidex_api_sw::SwToContent>();
    let handle = SwHandle::new(
        scope.clone(),
        script,
        parent_ch,
        elidex_plugin::ClosingFlag::default(),
        std::thread::spawn(|| {}),
    );
    coord.handles.insert(scope.to_string(), handle);

    coord.post_message_to_worker(
        &scope,
        "payload".to_owned(),
        "https://example.com".to_owned(),
        "client-42".to_owned(),
    );

    match worker_ch.try_recv() {
        Ok(elidex_api_sw::ContentToSw::PostMessage {
            data,
            origin,
            client_id,
        }) => {
            assert_eq!(data, "payload");
            assert_eq!(origin, "https://example.com");
            assert_eq!(client_id, "client-42");
        }
        other => panic!("expected ContentToSw::PostMessage, got {other:?}"),
    }
}

#[test]
fn post_message_to_worker_no_handle_is_noop() {
    let coord = SwCoordinator::new();
    let scope = url::Url::parse("https://example.com/gone/").unwrap();
    // No handle registered — must not panic (fire-and-forget).
    coord.post_message_to_worker(
        &scope,
        "x".to_owned(),
        "https://example.com".to_owned(),
        "c".to_owned(),
    );
}
