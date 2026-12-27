//! Broker integration tests for lifecycle (spawn / register / unregister / drain / id / multi-renderer / debug).
//!
//! Sub-module of `broker::tests`; helpers (e.g. `test_client`) and
//! shared imports come from `super` (`tests/mod.rs`).

use std::time::Duration;

use super::super::*;
use super::test_client;

#[test]
fn spawn_and_shutdown() {
    let handle = spawn_network_process(test_client());
    handle.shutdown();
}

#[test]
fn create_renderer_handle() {
    let handle = spawn_network_process(test_client());
    let renderer = handle.create_renderer_handle();
    assert!(renderer.client_id() > 0);
    handle.shutdown();
}

#[test]
fn unregister_renderer() {
    let handle = spawn_network_process(test_client());
    let renderer = handle.create_renderer_handle();
    let cid = renderer.client_id();
    handle.unregister_renderer(cid);
    // Brief wait for unregistration to propagate.
    std::thread::sleep(Duration::from_millis(10));
    handle.shutdown();
}
#[test]
fn drain_events_empty() {
    let handle = spawn_network_process(test_client());
    let renderer = handle.create_renderer_handle();
    let events = renderer.drain_events();
    assert!(events.is_empty());
    handle.shutdown();
}

#[test]
fn fetch_id_monotonic() {
    let a = FetchId::next();
    let b = FetchId::next();
    assert!(b.0 > a.0);
}

#[test]
fn multiple_renderers() {
    let handle = spawn_network_process(test_client());
    let r1 = handle.create_renderer_handle();
    let r2 = handle.create_renderer_handle();
    assert_ne!(r1.client_id(), r2.client_id());
    handle.shutdown();
}

#[test]
fn debug_network_handle() {
    let handle = spawn_network_process(test_client());
    let renderer = handle.create_renderer_handle();
    let debug = format!("{renderer:?}");
    assert!(debug.contains("NetworkHandle"));
    handle.shutdown();
}

// ---------------------------------------------------------------------------
// Slot #10.6c — RegisterRenderer ack handshake
//
// `create_renderer_handle` / `create_sibling_handle` now block
// on a one-shot ack that the broker emits AFTER `clients.insert`
// in `dispatch::handle_control::RegisterRenderer`.  This closes
// the cross-channel race where a `Fetch` on `request_tx` could
// be observed by the broker BEFORE the matching `Register` on
// `control_tx` (the stale-cid gate would silently drop the
// Fetch).  On ack timeout / disconnect the factories fall
// through to a pre-unregistered handle whose every operation
// short-circuits via the slot #10.6b `unregistered` flag.
// ---------------------------------------------------------------------------

/// The first request must reach the registered client immediately after
/// its factory returns. A default request fails validation in the worker.
fn assert_registered(handle: &NetworkHandle) {
    let id = handle.fetch_async(crate::Request::default());
    assert!(
        matches!(handle.response_rx.recv_timeout(Duration::from_secs(5)),
        Ok(NetworkToRenderer::FetchResponse(actual, Err(_))) if actual == id)
    );
}

#[test]
fn create_renderer_handle_synchronously_registers_cid() {
    let np = spawn_network_process(test_client());
    assert_registered(&np.create_renderer_handle());
}

#[test]
fn create_sibling_handle_synchronously_registers_cid() {
    let np = spawn_network_process(test_client());
    assert_registered(&np.create_renderer_handle().create_sibling_handle());
}

/// Slot #10.6c regression: when the broker has already
/// exited, `NetworkProcessHandle::create_renderer_handle`
/// must return promptly with a pre-unregistered handle whose
/// layer-1 short-circuit (slot #10.6b) fires on every
/// operation, rather than blocking for the full ack timeout.
///
/// Construction: spawn a real broker, take a `control_tx`
/// clone via `r0.control_tx` (the `pub(super)` field is
/// visible to this test module), send `Shutdown` through the
/// clone, and poll-spin on the same clone until a probe send
/// fails — the failure proves the broker thread has exited
/// and `control_rx` has been dropped.  Then call
/// `np.create_renderer_handle()`: the `register_with_timeout`
/// helper observes the dead control channel on its first
/// `send`, takes the fast-fail branch, and returns
/// `pre_unregistered=true`.  The deterministic gate
/// observation is `cancel_fetch(FetchId::next()) == false`
/// (lesson #133): a pre-unregistered handle's
/// `cancel_fetch` short-circuits via `check_unregistered`
/// and returns `false` synchronously.
///
/// Wall-clock budget for the post-shutdown call is well below
/// the 500 ms `REGISTER_ACK_TIMEOUT` because the disconnected
/// path bypasses the recv altogether — anything above
/// hundreds of ms here would mean the fast-fail branch
/// failed to fire.
#[test]
fn create_renderer_handle_post_shutdown_returns_pre_unregistered() {
    let np = spawn_network_process(test_client());
    // First renderer is the donor of the control_tx clone we
    // use to manually shut the broker down.
    let r0 = np.create_renderer_handle();
    let ctrl = r0.control_tx.clone();

    // Send Shutdown.  Broker drains it, returns false from
    // `handle_control`, exits its main loop, and
    // `network_process_main` drops `control_rx` on return.
    ctrl.send(NetworkProcessControl::Shutdown)
        .expect("first Shutdown send should succeed against a live broker");

    // Poll-spin probe sends until the broker is observably
    // gone (send returns Err because control_rx has been
    // dropped).  2 s budget absorbs CI scheduler jitter; the
    // healthy path is microseconds.  Sending Shutdown
    // repeatedly is harmless: each is a no-op until the broker
    // exits, at which point the send fails.
    let probe_deadline = std::time::Instant::now() + Duration::from_secs(2);
    while ctrl.send(NetworkProcessControl::Shutdown).is_ok() {
        assert!(
            std::time::Instant::now() <= probe_deadline,
            "broker did not exit within 2 s of Shutdown"
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    // Broker is gone.  `np`'s `control_tx` clone is now
    // disconnected, so `register_with_timeout` takes the
    // SendError fast-fail path and returns
    // `pre_unregistered=true`.  The wall-clock ceiling has
    // to thread the needle (Copilot R7 → R8): tight enough
    // to fail if a regression made the call wait the full
    // 500 ms `REGISTER_ACK_TIMEOUT` (R8 — the previous 2 s
    // bound was too loose to distinguish), but loose enough
    // to absorb CI-scheduler jitter on a correct fast-fail
    // (R7 — the original 500 ms bound was too tight).  300 ms
    // is the goldilocks: a regressed timeout-path call would
    // take ≥ 500 ms and therefore fail; a correct fast-fail
    // is sub-millisecond plus typical CI jitter (≤ 100 ms),
    // leaving ~200 ms of headroom.
    let started = std::time::Instant::now();
    let renderer = np.create_renderer_handle();
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_millis(300),
        "post-shutdown create_renderer_handle blocked for {elapsed:?} — \
         expected fast-fail via the SendError path (sub-ms + CI jitter); \
         a regression that fell through to the 500 ms REGISTER_ACK_TIMEOUT \
         recv path would land here, distinguishable by the 300 ms ceiling"
    );
    assert!(
        !renderer.cancel_fetch(FetchId::next()),
        "post-shutdown handle's cancel_fetch returned true — \
         handle should be pre-unregistered (slot #10.6b layer 1 gate)"
    );

    // np's Drop will send another Shutdown (errors silently)
    // and join the already-exited broker thread (returns
    // immediately).
}

/// Slot #10.6c regression: the same pre-unregistered fallback
/// covers `NetworkHandle::create_sibling_handle`.  A renderer
/// thread that races the parent's
/// `NetworkProcessHandle::shutdown` while constructing a Web
/// Worker handle must NOT block for the full
/// `REGISTER_ACK_TIMEOUT` — it must return quickly with a
/// handle whose `cancel_fetch` short-circuits.
#[test]
fn create_sibling_handle_post_shutdown_returns_pre_unregistered() {
    let np = spawn_network_process(test_client());
    let parent = np.create_renderer_handle();
    let ctrl = parent.control_tx.clone();
    ctrl.send(NetworkProcessControl::Shutdown)
        .expect("first Shutdown send should succeed against a live broker");

    let probe_deadline = std::time::Instant::now() + Duration::from_secs(2);
    while ctrl.send(NetworkProcessControl::Shutdown).is_ok() {
        assert!(
            std::time::Instant::now() <= probe_deadline,
            "broker did not exit within 2 s of Shutdown"
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    // Wall-clock ceiling: 300 ms.  Both viable paths
    // (parent-fast-path / SendError fast-fail) are sub-ms;
    // 300 ms catches a regression that fell through to the
    // 500 ms `REGISTER_ACK_TIMEOUT` recv path.
    let started = std::time::Instant::now();
    let sibling = parent.create_sibling_handle();
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_millis(300),
        "post-shutdown create_sibling_handle blocked for {elapsed:?} — \
         expected pre-unregistered short-circuit (either parent-fast-path \
         or SendError fast-fail; both sub-ms); a regression that fell \
         through to the 500 ms REGISTER_ACK_TIMEOUT recv path would land \
         here, distinguishable by the 300 ms ceiling"
    );
    assert!(
        !sibling.cancel_fetch(FetchId::next()),
        "post-shutdown sibling's cancel_fetch returned true — \
         sibling should inherit the pre-unregistered fallback"
    );
}
