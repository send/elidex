//! Bounded renderer drains. Fetch values stay in their rows during GC
//! probes, partitioning and callbacks for earlier events.
use super::{renderer::Notice, FetchId, NetworkHandle, NetworkToRenderer, Response};

impl NetworkHandle {
    /// Consume the current snapshot in arrival order.
    pub fn drain_events(&self) -> Vec<NetworkToRenderer> {
        self.collect_arrivals();
        self.buffered
            .borrow_mut()
            .drain(..)
            .filter_map(|notice| self.consume(notice))
            .collect()
    }

    /// Consume the current fetch snapshot, leaving realtime events in order.
    pub fn drain_fetch_responses_only(&self) -> Vec<(FetchId, Result<Response, String>)> {
        let mut replies = Vec::new();
        self.visit_fetches(|id, value| {
            replies.push((id, value));
            true
        });
        replies
    }

    /// Whether the next drain has any work.
    #[must_use]
    pub fn has_events(&self) -> bool {
        !self.buffered.borrow().is_empty() || !self.response_rx.is_empty()
    }

    /// Number of queued notices already collected from the channel.
    #[must_use]
    pub fn buffered_len(&self) -> usize {
        self.buffered.borrow().len()
    }

    /// Consume one collected event without polling for later arrivals.
    #[must_use]
    pub fn pop_buffered_front(&self) -> Option<NetworkToRenderer> {
        let notice = self.buffered.borrow_mut().pop_front()?;
        self.consume(notice)
    }

    /// Inspect pending SSE events for GC without consuming fetch values.
    #[must_use]
    pub fn has_pending_event_for_conn(&self, conn_id: u64) -> bool {
        self.collect_arrivals();
        self.buffered.borrow().iter().any(|evt| matches!(evt, Notice::Event(NetworkToRenderer::EventSourceEvent(id, _)) if *id == conn_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HttpVersion;

    /// Construct a `NetworkHandle` whose response channel is held
    /// open by the returned `Sender`, so a test can inject events
    /// through `response_tx.send(...)` and exercise the channel
    /// `try_recv` branch of `drain_fetch_responses_only`.
    /// `disconnected()` drops its `response_tx` immediately, so its
    /// `try_recv` returns `Disconnected` and skips the channel
    /// branch entirely — fine for buffered-only tests, useless for
    /// channel-arrival tests.
    fn handle_with_injectable_channel() -> (NetworkHandle, super::super::renderer::Output) {
        let mut handle = NetworkHandle::disconnected();
        let (tx, rx) = handle.pending.channel();
        handle.response_rx = rx;
        (handle, tx)
    }

    fn ok_response() -> Response {
        let url = url::Url::parse("http://example.com/r").unwrap();
        Response {
            status: 200,
            headers: Vec::new(),
            body: bytes::Bytes::from_static(b"ok"),
            url: url.clone(),
            version: HttpVersion::H1,
            url_list: vec![url],
            is_redirect_tainted: false,
        }
    }

    #[test]
    fn drain_fetch_responses_only_empty() {
        let renderer = NetworkHandle::disconnected();
        let fetches = renderer.drain_fetch_responses_only();
        assert!(fetches.is_empty());
        assert!(renderer.drain_events().is_empty());
    }

    #[test]
    fn drain_fetch_responses_only_partitions_buffered_events_in_place() {
        // Pre-populate `buffered` with [WS, Fetch, WS, Fetch, SSE].
        // After the partial drain, the two Fetch entries come back
        // (in arrival order), and the remaining buffer is
        // [WS, WS, SSE] — non-fetch events keep their original
        // relative order so a sibling consumer's later
        // `drain_events` sees the same sequence the broker
        // produced.
        let renderer = NetworkHandle::disconnected();
        let fetch_a = FetchId::next();
        let fetch_b = FetchId::next();
        renderer.rebuffer_events(vec![
            NetworkToRenderer::WebSocketEvent(1, crate::ws::WsEvent::TextMessage("a".into())),
            NetworkToRenderer::FetchResponse(fetch_a, Ok(ok_response())),
            NetworkToRenderer::WebSocketEvent(1, crate::ws::WsEvent::TextMessage("b".into())),
            NetworkToRenderer::FetchResponse(fetch_b, Err("boom".into())),
            NetworkToRenderer::EventSourceEvent(
                2,
                crate::sse::SseEvent::Connected {
                    final_url: url::Url::parse("https://example.com/stream").unwrap(),
                },
            ),
        ]);

        let fetches = renderer.drain_fetch_responses_only();
        let ids: Vec<FetchId> = fetches.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![fetch_a, fetch_b]);
        assert!(fetches[0].1.is_ok());
        assert!(fetches[1].1.is_err());

        let leftover = renderer.drain_events();
        assert_eq!(leftover.len(), 3);
        match &leftover[0] {
            NetworkToRenderer::WebSocketEvent(_, crate::ws::WsEvent::TextMessage(s)) => {
                assert_eq!(s, "a");
            }
            other => panic!("expected WS('a'), got {other:?}"),
        }
        match &leftover[1] {
            NetworkToRenderer::WebSocketEvent(_, crate::ws::WsEvent::TextMessage(s)) => {
                assert_eq!(s, "b");
            }
            other => panic!("expected WS('b'), got {other:?}"),
        }
        assert!(matches!(
            leftover[2],
            NetworkToRenderer::EventSourceEvent(_, _)
        ));
    }

    #[test]
    fn drain_fetch_responses_only_partitions_channel_arrivals() {
        // Inject events through the live response channel so the
        // `try_recv` branch is exercised (buffered is empty).
        let (renderer, response_tx) = handle_with_injectable_channel();
        let fetch_a = FetchId::next();
        let fetch_b = FetchId::next();
        renderer.pending.reserve(fetch_a);
        renderer.pending.reserve(fetch_b);
        response_tx
            .send(NetworkToRenderer::WebSocketEvent(
                3,
                crate::ws::WsEvent::TextMessage("x".into()),
            ))
            .unwrap();
        response_tx
            .send(NetworkToRenderer::FetchResponse(fetch_a, Ok(ok_response())))
            .unwrap();
        response_tx
            .send(NetworkToRenderer::FetchResponse(fetch_b, Ok(ok_response())))
            .unwrap();
        response_tx
            .send(NetworkToRenderer::WebSocketEvent(
                3,
                crate::ws::WsEvent::TextMessage("y".into()),
            ))
            .unwrap();

        let fetches = renderer.drain_fetch_responses_only();
        let ids: Vec<FetchId> = fetches.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![fetch_a, fetch_b]);

        let leftover = renderer.drain_events();
        assert_eq!(leftover.len(), 2);
        for ev in &leftover {
            assert!(matches!(ev, NetworkToRenderer::WebSocketEvent(_, _)));
        }
    }

    #[test]
    fn drain_fetch_responses_only_buffered_precedes_channel_arrivals() {
        // The order-of-fetches contract: previously buffered
        // entries come first, then channel arrivals, mirroring
        // `drain_events`'s buffered-then-try_recv walk.  Required
        // so the partial-drain replacement preserves the same
        // arrival order the VM previously observed.
        let (renderer, response_tx) = handle_with_injectable_channel();
        let buffered_id = FetchId::next();
        let arrival_id = FetchId::next();
        renderer.pending.reserve(arrival_id);
        renderer.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
            buffered_id,
            Ok(ok_response()),
        )]);
        response_tx
            .send(NetworkToRenderer::FetchResponse(
                arrival_id,
                Ok(ok_response()),
            ))
            .unwrap();

        let fetches = renderer.drain_fetch_responses_only();
        let ids: Vec<FetchId> = fetches.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![buffered_id, arrival_id]);
        assert!(renderer.drain_events().is_empty());
    }

    #[test]
    fn has_pending_event_for_conn_matches_only_buffered_sse_for_that_conn() {
        let renderer = NetworkHandle::disconnected();
        // No buffered events → no pending event for any conn.
        assert!(!renderer.has_pending_event_for_conn(7));

        renderer.rebuffer_events(vec![
            NetworkToRenderer::WebSocketEvent(7, crate::ws::WsEvent::TextMessage("ws".into())),
            NetworkToRenderer::EventSourceEvent(
                7,
                crate::sse::SseEvent::Event {
                    event_type: "foo".into(),
                    data: "hi".into(),
                    last_event_id: String::new(),
                },
            ),
        ]);
        // Matches the SSE event for conn 7 (NOT the WS event, NOT another conn).
        assert!(renderer.has_pending_event_for_conn(7));
        assert!(!renderer.has_pending_event_for_conn(9));

        // The peek settles the channel into the buffer but leaves the already-
        // buffered events intact (no channel here → nothing moves), so a repeat
        // peek still reports the same and the later drain still returns both.
        assert!(renderer.has_pending_event_for_conn(7));
        let drained = renderer.drain_events();
        assert_eq!(drained.len(), 2);
        // Drained → no longer pending.
        assert!(!renderer.has_pending_event_for_conn(7));
    }

    #[test]
    fn has_pending_event_for_conn_sees_channel_pending_sse_before_first_drain() {
        // Codex R2a: an inbound `EventSourceEvent` sitting in `response_rx` (not
        // yet moved to `buffered`) — e.g. a GC firing between arrival and the very
        // first drain — MUST be visible to the peek, else the §9.2.9 task-queued
        // clause reports "no queued task" for a conn that has one → F3 silent
        // drop. The peek settles the channel into the buffer (same
        // `process_response` routing a drain uses), so it covers the full inbound
        // pipeline (channel + buffer), not just already-buffered events.
        let (renderer, response_tx) = handle_with_injectable_channel();
        // Nothing buffered yet; the event lives only on the channel.
        response_tx
            .send(NetworkToRenderer::EventSourceEvent(
                11,
                crate::sse::SseEvent::Event {
                    event_type: "foo".into(),
                    data: "hi".into(),
                    last_event_id: String::new(),
                },
            ))
            .unwrap();
        // A buffered-only scan would miss this; the peek settles the channel first.
        assert!(
            renderer.has_pending_event_for_conn(11),
            "a channel-pending SSE event must be seen by the peek (R2a)",
        );
        // Wrong conn still doesn't match, and the settle didn't drop the event:
        // a subsequent `drain_events` still delivers it.
        assert!(!renderer.has_pending_event_for_conn(9));
        let drained = renderer.drain_events();
        assert_eq!(drained.len(), 1);
        assert!(matches!(
            drained[0],
            NetworkToRenderer::EventSourceEvent(11, _)
        ));
    }

    #[test]
    fn drain_fetch_responses_only_keeps_buffered_non_fetch_before_channel_non_fetch() {
        // Sibling guarantee for the non-fetch side: the relative
        // order of *non-fetch* events across (prior buffer, channel
        // arrivals) is preserved in the new buffer, even when the
        // channel produces non-fetch events too.
        let (renderer, response_tx) = handle_with_injectable_channel();
        renderer.rebuffer_events(vec![NetworkToRenderer::WebSocketEvent(
            5,
            crate::ws::WsEvent::TextMessage("buffered".into()),
        )]);
        let fid = FetchId::next();
        renderer.pending.reserve(fid);
        response_tx
            .send(NetworkToRenderer::FetchResponse(fid, Ok(ok_response())))
            .unwrap();
        response_tx
            .send(NetworkToRenderer::WebSocketEvent(
                5,
                crate::ws::WsEvent::TextMessage("arrival".into()),
            ))
            .unwrap();

        let fetches = renderer.drain_fetch_responses_only();
        assert_eq!(fetches.len(), 1);
        let leftover = renderer.drain_events();
        assert_eq!(leftover.len(), 2);
        match &leftover[0] {
            NetworkToRenderer::WebSocketEvent(_, crate::ws::WsEvent::TextMessage(s)) => {
                assert_eq!(s, "buffered");
            }
            other => panic!("expected WS('buffered'), got {other:?}"),
        }
        match &leftover[1] {
            NetworkToRenderer::WebSocketEvent(_, crate::ws::WsEvent::TextMessage(s)) => {
                assert_eq!(s, "arrival");
            }
            other => panic!("expected WS('arrival'), got {other:?}"),
        }
    }

    fn sse_event(conn: u64, data: &str) -> NetworkToRenderer {
        NetworkToRenderer::EventSourceEvent(
            conn,
            crate::sse::SseEvent::Event {
                event_type: "message".into(),
                data: data.into(),
                last_event_id: String::new(),
            },
        )
    }

    fn ws_text(conn: u64, txt: &str) -> NetworkToRenderer {
        NetworkToRenderer::WebSocketEvent(conn, crate::ws::WsEvent::TextMessage(txt.into()))
    }

    #[test]
    fn pop_buffered_front_returns_front_leaving_tail_buffered() {
        // The count-bounded batch drain's per-event step (the elidex-js VM's
        // `tick_network` loop, Codex R3 finding 3): each `pop_buffered_front`
        // returns the FRONT event and leaves the rest in the buffer, so a
        // `has_pending_event_for_conn` scan between pops still sees the
        // not-yet-pulled events for every conn.
        let renderer = NetworkHandle::disconnected();
        renderer.rebuffer_events(vec![
            sse_event(0, "a"),
            sse_event(1, "b"),
            sse_event(0, "c"),
        ]);
        assert_eq!(renderer.buffered_len(), 3);

        // Before pulling: both conns show pending.
        assert!(renderer.has_pending_event_for_conn(0));
        assert!(renderer.has_pending_event_for_conn(1));

        // Pop #1 (conn 0 "a"); conn 1's event is still buffered.
        let e0 = renderer.pop_buffered_front().expect("event 1");
        assert!(matches!(e0, NetworkToRenderer::EventSourceEvent(0, _)));
        assert!(
            renderer.has_pending_event_for_conn(1),
            "sibling conn 1's event must remain buffered while conn 0's dispatches (R3)",
        );

        // Pop #2 (conn 1 "b").
        let e1 = renderer.pop_buffered_front().expect("event 2");
        assert!(matches!(e1, NetworkToRenderer::EventSourceEvent(1, _)));

        // Pop #3 (conn 0 "c").
        let e2 = renderer.pop_buffered_front().expect("event 3");
        assert!(matches!(e2, NetworkToRenderer::EventSourceEvent(0, _)));

        // Drained.
        assert!(renderer.pop_buffered_front().is_none());
        assert!(!renderer.has_pending_event_for_conn(0));
        assert!(!renderer.has_pending_event_for_conn(1));
    }

    #[test]
    fn pop_buffered_front_does_not_settle_channel() {
        // Buffered-only guard (Codex R4): a channel-pending event (not yet in
        // `buffered`) is NOT visible to `pop_buffered_front` — it does NOT settle
        // the channel, so the front pop of an empty buffer returns `None` even
        // though the channel holds an event.  That event is still recoverable via
        // a subsequent drain (nothing was dropped).
        let (renderer, response_tx) = handle_with_injectable_channel();
        response_tx.send(sse_event(3, "x")).unwrap();
        // Buffer empty, channel NOT settled — the no-settle guard.
        assert!(
            renderer.pop_buffered_front().is_none(),
            "pop_buffered_front must NOT settle the channel (buffered-only)",
        );
        // The event is still recoverable: a real drain settles and returns it.
        let drained = renderer.drain_events();
        assert_eq!(drained.len(), 1);
        assert!(matches!(
            drained[0],
            NetworkToRenderer::EventSourceEvent(3, _)
        ));
    }

    #[test]
    fn rebuffer_settles_a_raw_fetch_response_before_pop() {
        let renderer = NetworkHandle::disconnected();
        let fid = FetchId::next();
        renderer.pending.reserve(fid);
        renderer.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
            fid,
            Ok(ok_response()),
        )]);

        let ev = renderer
            .pop_buffered_front()
            .expect("raw-buffered FetchResponse popped");
        match ev {
            NetworkToRenderer::FetchResponse(id, Ok(_)) => assert_eq!(id, fid),
            other => panic!("expected FetchResponse, got {other:?}"),
        }
        assert!(
            renderer.pending.is_empty(),
            "rebuffering a raw FetchResponse must remove its pending id",
        );
    }

    #[test]
    fn count_bounded_batch_leaves_mid_loop_channel_arrival_for_next_tick() {
        // Codex R4 F1 (hard-bound the tick) at broker level: the VM's
        // `tick_network` runs a COUNT-BOUNDED batch — snapshot `batch =
        // buffered_len()` after the fetch drain, then pop exactly `batch` events
        // buffered-only.  A mid-loop channel arrival lands PAST the batch
        // boundary and is NOT consumed this tick (the old whole-buffer pop
        // re-settled the channel every iteration and livelocked under a busy
        // stream).  The arrival is recovered by the next tick's drain.
        let (renderer, response_tx) = handle_with_injectable_channel();
        renderer.rebuffer_events(vec![ws_text(1, "w1"), ws_text(1, "w2")]);
        let batch = renderer.buffered_len();
        assert_eq!(batch, 2);

        // Simulate a mid-loop network-thread arrival on the channel.
        response_tx.send(ws_text(1, "w3")).unwrap();

        // The count-bounded loop: exactly `batch` pops, buffered-only.
        let mut dispatched: Vec<NetworkToRenderer> = Vec::new();
        let mut iters = 0;
        for _ in 0..batch {
            iters += 1;
            let Some(ev) = renderer.pop_buffered_front() else {
                break;
            };
            dispatched.push(ev);
        }
        assert_eq!(iters, batch, "the loop ran exactly `batch` times");
        assert_eq!(dispatched.len(), 2);
        let texts: Vec<String> = dispatched
            .iter()
            .map(|e| match e {
                NetworkToRenderer::WebSocketEvent(_, crate::ws::WsEvent::TextMessage(s)) => {
                    s.clone()
                }
                other => panic!("expected WS text, got {other:?}"),
            })
            .collect();
        assert_eq!(texts, vec!["w1".to_string(), "w2".to_string()]);
        assert!(
            !texts.iter().any(|t| t == "w3"),
            "the mid-loop arrival must NOT be consumed by this batch (hard bound)",
        );

        // Next tick: the drain settles the channel and recovers "w3".
        let next = renderer.drain_events();
        assert_eq!(next.len(), 1);
        match &next[0] {
            NetworkToRenderer::WebSocketEvent(_, crate::ws::WsEvent::TextMessage(s)) => {
                assert_eq!(s, "w3");
            }
            other => panic!("expected WS('w3') next tick, got {other:?}"),
        }
    }

    #[test]
    fn count_bounded_batch_does_not_drop_mid_loop_fetch_reply() {
        // Codex R4 F2 (fetch reply not pulled into the realtime batch) at broker
        // level: a `FetchResponse` arriving mid-callback (on the channel, after
        // the fetch drain ran this tick) must NOT be pulled into the realtime
        // batch — the old per-iteration settle pulled it into `buffered`, cleared
        // its `pending` id, and the realtime arm then dropped it →
        // Promise leak.  Count-bounded buffered-only pops leave it in
        // `response_rx` for the next tick's `drain_fetch_responses_only`.  (The
        // arm-level safety net is now settle-not-drop — Codex R5-F1 Fix B — so a
        // reply that DID reach the arm would be settled anyway; this test pins the
        // complementary guarantee that the count bound keeps it off the realtime
        // path in the first place.)
        let (renderer, response_tx) = handle_with_injectable_channel();
        renderer.rebuffer_events(vec![ws_text(1, "w1")]);
        let batch = renderer.buffered_len();
        assert_eq!(batch, 1);

        // Simulate a mid-callback fetch reply on the channel.
        let fid = FetchId::next();
        renderer.pending.reserve(fid);
        response_tx
            .send(NetworkToRenderer::FetchResponse(fid, Ok(ok_response())))
            .unwrap();

        // The count-bounded loop dispatches only the buffered WS event.
        let mut dispatched: Vec<NetworkToRenderer> = Vec::new();
        for _ in 0..batch {
            let Some(ev) = renderer.pop_buffered_front() else {
                break;
            };
            dispatched.push(ev);
        }
        assert_eq!(dispatched.len(), 1);
        assert!(
            matches!(
                dispatched[0],
                NetworkToRenderer::WebSocketEvent(1, crate::ws::WsEvent::TextMessage(_))
            ),
            "only the buffered WS event is dispatched this batch",
        );

        // The fetch reply is recovered — settle-able next tick, NOT dropped.
        let fetches = renderer.drain_fetch_responses_only();
        let ids: Vec<FetchId> = fetches.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![fid]);
        assert!(fetches[0].1.is_ok());
    }

    #[test]
    fn count_bounded_batch_does_not_drop_gc_settled_fetch_reply() {
        // Codex R4 F2 GC-settle residual — the path the count bound closes but the
        // pure-channel F2 test (`count_bounded_batch_does_not_drop_mid_loop_fetch_reply`)
        // does NOT exercise. During batch dispatch a GC fires and
        // `has_pending_event_for_conn` runs `collect_arrivals`, appending a
        // mid-callback FetchResponse to the BACK of `buffered` (past the batch
        // boundary snapshotted before the loop). The count bound must NOT pop it this
        // tick; the next tick's `drain_fetch_responses_only` recovers + settles it.
        let (renderer, response_tx) = handle_with_injectable_channel();
        renderer.rebuffer_events(vec![ws_text(1, "w1"), ws_text(1, "w2")]);
        let batch = renderer.buffered_len();
        assert_eq!(batch, 2);

        let mut dispatched: Vec<NetworkToRenderer> = Vec::new();
        for i in 0..batch {
            let Some(ev) = renderer.pop_buffered_front() else {
                break;
            };
            dispatched.push(ev);
            if i == 0 {
                // Simulate a GC firing during dispatch of event 0: a mid-callback
                // FetchResponse arrives on the channel and a keepalive peek
                // (`has_pending_event_for_conn`) settles it into `buffered`'s BACK.
                let fid = FetchId::next();
                renderer.pending.reserve(fid);
                response_tx
                    .send(NetworkToRenderer::FetchResponse(fid, Ok(ok_response())))
                    .unwrap();
                let _ = renderer.has_pending_event_for_conn(999);
                // `buffered` is now [w2, FetchResponse(fid)] — the FetchResponse is
                // past the batch boundary (index 1 >= remaining batch slots).
            }
        }
        // Only the two batched WS events were dispatched — the GC-settled
        // FetchResponse was NOT popped by the count-bounded loop.
        assert_eq!(dispatched.len(), 2);
        assert!(dispatched
            .iter()
            .all(|e| matches!(e, NetworkToRenderer::WebSocketEvent(..))));

        // The GC-settled FetchResponse is recovered next tick, NOT dropped.
        let fetches = renderer.drain_fetch_responses_only();
        let ids: Vec<FetchId> = fetches.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids.len(), 1);
        assert!(fetches[0].1.is_ok());
    }
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;
    #[test]
    fn a_reaction_can_inspect_the_queue_and_abandon_the_remaining_rows() {
        let mut handle = NetworkHandle::disconnected();
        let (tx, rx) = handle.pending.channel();
        handle.response_rx = rx;
        let [first, second, later] = std::array::from_fn(|_| FetchId::next());
        for id in [first, second, later] {
            handle.pending.reserve(id);
        }
        let reply = |id| {
            tx.send(NetworkToRenderer::FetchResponse(id, Err("reply".into())))
                .unwrap();
        };
        reply(first);
        reply(second);
        let mut seen = Vec::new();
        let count = handle.visit_fetches(|id, _| {
            seen.push(id);
            assert!(handle.pending.ready(second));
            reply(later);
            assert!(!handle.has_pending_event_for_conn(5));
            false
        });
        assert_eq!(count, 0);
        assert_eq!(seen, [first]);
        assert!(matches!(handle.drain_fetch_responses_only().as_slice(),[(id,_)] if *id==later));
        assert!(handle.pending.is_empty());
    }

    #[test]
    fn retirement_only_fills_missing_rows_after_gc_collects_a_notice() {
        let mut handle = NetworkHandle::disconnected();
        let (tx, rx) = handle.pending.channel();
        handle.response_rx = rx;
        let done = FetchId::next();
        let unread = FetchId::next();
        handle.pending.reserve(done);
        handle.pending.reserve(unread);
        tx.send(NetworkToRenderer::FetchResponse(done, Err("done".into())))
            .unwrap();
        assert!(!handle.has_pending_event_for_conn(42));
        tx.send(NetworkToRenderer::RendererUnregistered).unwrap();
        assert!(
            matches!(handle.drain_fetch_responses_only().as_slice(),[(a,Err(x)),(b,Err(y))] if *a==done && *b==unread && x=="done" && y=="renderer unregistered")
        );
        assert!(tx
            .send(NetworkToRenderer::FetchResponse(unread, Err("late".into())))
            .is_err());
        assert!(handle.pending.is_empty());
        assert!(!handle.has_events());
    }
}
