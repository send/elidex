//! Bounded renderer drains. Fetch values stay in their rows during GC
//! probes, partitioning and callbacks for earlier events.
use super::{renderer::Notice, FetchId, NetworkHandle, NetworkToRenderer, Response};

/// The realtime prefix present before a turn's first callback.
/// Nested turns advance the same cursor, including past this turn's end.
pub struct RealtimeBatch<'a> {
    handle: &'a NetworkHandle,
    end: u64,
}

impl Notice {
    pub(super) fn realtime(&self) -> bool {
        matches!(self, Self::Event(_) | Self::Stream(_))
    }
}

impl RealtimeBatch<'_> {
    /// Consume the next event in this prefix without collecting new arrivals.
    #[must_use]
    pub fn pop_front(&self) -> Option<NetworkToRenderer> {
        while self.handle.realtime_consumed.get() < self.end {
            let index = self
                .handle
                .buffered
                .borrow()
                .iter()
                .position(Notice::realtime)?;
            let notice = self.handle.buffered.borrow_mut().remove(index)?;
            if let Some(value) = self.handle.consume_buffered(notice) {
                return Some(value);
            }
        }
        None
    }
}

impl NetworkHandle {
    /// Called after partitioning out fetches, before running any callbacks.
    pub(super) fn realtime_batch(&self) -> RealtimeBatch<'_> {
        RealtimeBatch {
            handle: self,
            end: self.realtime_consumed.get()
                + self
                    .buffered
                    .borrow()
                    .iter()
                    .filter(|n| n.realtime())
                    .count() as u64,
        }
    }

    fn consume_buffered(&self, notice: Notice) -> Option<NetworkToRenderer> {
        if notice.realtime() {
            self.realtime_consumed.set(self.realtime_consumed.get() + 1);
        }
        self.consume(notice)
    }

    pub(super) fn partition_notices(&self, include_realtime: bool) -> Vec<Notice> {
        let mut queue = self.buffered.borrow_mut();
        let mut batch = Vec::new();
        for _ in 0..queue.len() {
            let notice = queue.pop_front().expect("snapshot length");
            if (!include_realtime && notice.realtime()) || self.pending.held(&notice) {
                queue.push_back(notice);
            } else {
                batch.push(notice);
            }
        }
        batch
    }

    /// Consume the current snapshot in arrival order.
    pub fn drain_events(&self) -> Vec<NetworkToRenderer> {
        self.collect_arrivals();
        self.partition_notices(true)
            .into_iter()
            .filter_map(|notice| self.consume_buffered(notice))
            .collect()
    }

    /// Consume the current fetch snapshot, leaving realtime events in order.
    pub fn drain_fetch_responses_only(
        &self,
    ) -> Vec<(FetchId, Result<Response, super::FetchFailure>)> {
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
    #[cfg(test)]
    fn buffered_len(&self) -> usize {
        self.buffered.borrow().len()
    }

    #[cfg(test)]
    /// Consume one collected event without polling for later arrivals.
    #[must_use]
    fn pop_buffered_front(&self) -> Option<NetworkToRenderer> {
        let notice = self.buffered.borrow_mut().pop_front()?;
        self.consume_buffered(notice)
    }

    /// Inspect pending SSE events for GC without consuming fetch values.
    #[must_use]
    pub fn has_pending_event_for_conn(&self, conn_id: u64) -> bool {
        self.collect_arrivals();
        let pending = self.pending.lock().rows.streams.pending(conn_id);
        #[cfg(any(test, feature = "test-hooks"))]
        if self.client_id == 0 {
            return self.buffered.borrow().iter().any(|evt| matches!(evt, Notice::Event(NetworkToRenderer::EventSourceEvent(id, _)) if *id == conn_id)) || pending;
        }
        pending
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::ok_response;
    use super::*;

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
        handle.local_output = Some(tx.clone());
        handle.response_rx = rx;
        (handle, tx)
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
            NetworkToRenderer::FetchResponse(
                fetch_b,
                Err(crate::broker::FetchFailure::Network("boom".into())),
            ),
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
    fn nested_drain_advances_the_outer_boundary() {
        for full_drain in [false, true] {
            let (client, tx) = handle_with_injectable_channel();
            tx.send(ws_text(1, "a")).unwrap();
            tx.send(sse_event(2, "b")).unwrap();
            let outer = client.visit_fetches(|_, _| unreachable!());
            assert!(matches!(
                outer.pop_front(),
                Some(NetworkToRenderer::WebSocketEvent(1, _))
            ));
            if full_drain {
                // The inner drain can also advance past the outer boundary.
                tx.send(ws_text(3, "inner")).unwrap();
                assert_eq!(client.drain_events().len(), 2);
            } else {
                let inner = client.visit_fetches(|_, _| unreachable!());
                assert!(matches!(
                    inner.pop_front(),
                    Some(NetworkToRenderer::EventSourceEvent(2, _))
                ));
            }
            tx.send(sse_event(4, "c")).unwrap();
            assert!(client.has_pending_event_for_conn(4));
            assert!(outer.pop_front().is_none());
            let next = client.visit_fetches(|_, _| unreachable!());
            assert!(matches!(
                next.pop_front(),
                Some(NetworkToRenderer::EventSourceEvent(4, _))
            ));
            assert!(next.pop_front().is_none());
            assert!(!client.has_events());
        }
    }

    #[test]
    fn realtime_boundary_precedes_fetch_callbacks() {
        let (client, tx) = handle_with_injectable_channel();
        let id = FetchId::next();
        client.pending.reserve(id);
        tx.send(NetworkToRenderer::FetchResponse(id, Ok(ok_response())))
            .unwrap();
        tx.send(ws_text(1, "a")).unwrap();
        let outer = client.visit_fetches(|received, _| {
            assert_eq!(received, id);
            let inner = client.visit_fetches(|_, _| unreachable!());
            assert!(inner.pop_front().is_some());
            tx.send(sse_event(2, "b")).unwrap();
            assert!(client.has_pending_event_for_conn(2));
            true
        });
        assert!(outer.pop_front().is_none());
        assert!(matches!(
            client.drain_events().as_slice(),
            [NetworkToRenderer::EventSourceEvent(2, _)]
        ));
    }

    #[test]
    fn realtime_batch_leaves_mid_loop_channel_arrival_for_next_tick() {
        let (renderer, response_tx) = handle_with_injectable_channel();
        renderer.rebuffer_events(vec![ws_text(1, "w1"), ws_text(1, "w2")]);
        let batch = renderer.visit_fetches(|_, _| unreachable!());

        // Simulate a mid-loop network-thread arrival on the channel.
        response_tx.send(ws_text(1, "w3")).unwrap();

        let dispatched: Vec<_> = std::iter::from_fn(|| batch.pop_front()).collect();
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
    fn realtime_batch_does_not_drop_mid_loop_fetch_reply() {
        let (renderer, response_tx) = handle_with_injectable_channel();
        renderer.rebuffer_events(vec![ws_text(1, "w1")]);
        let batch = renderer.visit_fetches(|_, _| unreachable!());

        // Simulate a mid-callback fetch reply on the channel.
        let fid = FetchId::next();
        renderer.pending.reserve(fid);
        response_tx
            .send(NetworkToRenderer::FetchResponse(fid, Ok(ok_response())))
            .unwrap();

        // The realtime batch dispatches only the buffered WS event.
        let dispatched: Vec<_> = std::iter::from_fn(|| batch.pop_front()).collect();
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
    fn realtime_batch_does_not_drop_gc_settled_fetch_reply() {
        let (renderer, response_tx) = handle_with_injectable_channel();
        renderer.rebuffer_events(vec![ws_text(1, "w1"), ws_text(1, "w2")]);
        let batch = renderer.visit_fetches(|_, _| unreachable!());

        let mut dispatched: Vec<NetworkToRenderer> = Vec::new();
        while let Some(ev) = batch.pop_front() {
            dispatched.push(ev);
            if dispatched.len() == 1 {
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
        // FetchResponse was NOT popped by the realtime batch.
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
        handle.local_output = Some(tx.clone());
        handle.response_rx = rx;
        let [first, second, later] = std::array::from_fn(|_| FetchId::next());
        for id in [first, second, later] {
            handle.pending.reserve(id);
        }
        let reply = |id| {
            tx.send(NetworkToRenderer::FetchResponse(
                id,
                Err(crate::broker::FetchFailure::Network("reply".into())),
            ))
            .unwrap();
        };
        reply(first);
        reply(second);
        let mut seen = Vec::new();
        let batch = handle.visit_fetches(|id, _| {
            seen.push(id);
            assert!(handle.pending.ready(second));
            reply(later);
            assert!(!handle.has_pending_event_for_conn(5));
            false
        });
        assert!(batch.pop_front().is_none());
        assert_eq!(seen, [first]);
        assert!(matches!(handle.drain_fetch_responses_only().as_slice(),[(id,_)] if *id==later));
        assert!(handle.pending.is_empty());
    }

    #[test]
    fn retirement_overrides_an_unread_cancellation_but_never_parses_error_text() {
        use crate::broker::FetchFailure;
        let broker = crate::broker::spawn_network_process(crate::NetClient::default());
        let (owner, handle) = broker.create_root();
        let send = |failure| {
            let id = FetchId::next();
            handle.pending.reserve(id);
            handle
                .local_output
                .as_ref()
                .unwrap()
                .send(NetworkToRenderer::FetchResponse(id, Err(failure)))
                .unwrap();
        };
        send(FetchFailure::Network("aborted".into()));
        send(FetchFailure::Cancelled);
        let mut failures = Vec::new();
        handle.visit_fetches(|_, result| {
            failures.push(result.unwrap_err());
            owner.end();
            true
        });
        assert_eq!(
            failures,
            [
                FetchFailure::Network("aborted".into()),
                FetchFailure::Retired
            ]
        );
        assert!(handle.drain_events().is_empty());
    }

    #[test]
    fn retirement_preserves_a_notice_collected_by_gc() {
        let broker = crate::broker::spawn_network_process(crate::NetClient::default());
        let (owner, handle) = broker.create_root();
        let tx = handle.local_output.as_ref().unwrap();
        let done = FetchId::next();
        let unread = FetchId::next();
        handle.pending.reserve(done);
        handle.pending.reserve(unread);
        tx.send(NetworkToRenderer::FetchResponse(
            done,
            Err(crate::broker::FetchFailure::Network("done".into())),
        ))
        .unwrap();
        assert!(!handle.has_pending_event_for_conn(42));
        owner.end();
        assert!(
            matches!(handle.drain_fetch_responses_only().as_slice(),[(a,Err(x)),(b,Err(y))] if *a==done && *b==unread && *x==crate::broker::FetchFailure::Retired && *y==crate::broker::FetchFailure::Retired)
        );
        assert!(tx
            .send(NetworkToRenderer::FetchResponse(
                unread,
                Err(crate::broker::FetchFailure::Network("late".into()))
            ))
            .is_err());
        assert!(handle.pending.is_empty());
        assert!(handle.drain_events().is_empty());
    }

    #[test]
    fn nested_drains_leave_a_held_reply_behind_its_upload_even_on_unwind() {
        use crate::broker::FetchUpdate;
        let (h, tx) = handle_with_injectable_channel();
        let a = FetchId::next();
        let b = FetchId::next();
        h.pending.reserve(a);
        h.pending.reserve_upload(b, 5);
        let stage = tx.observe(b, &crate::CancelHandle::new()).unwrap();
        tx.send(NetworkToRenderer::FetchResponse(a, Ok(ok_response())))
            .unwrap();
        stage(2).unwrap()();
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            h.visit_fetch_updates(|id, _| {
                assert_eq!(id, a);
                tx.send(NetworkToRenderer::FetchResponse(b, Ok(ok_response())))
                    .unwrap();
                tx.send(sse_event(7, "nested")).unwrap();
                let inner = h.visit_fetches(|_, _| panic!("premature response"));
                assert!(matches!(
                    inner.pop_front(),
                    Some(NetworkToRenderer::EventSourceEvent(7, _))
                ));
                assert!(inner.pop_front().is_none());
                assert!(h.drain_events().is_empty());
                panic!("unwind")
            });
        }))
        .unwrap_err();
        assert_eq!(panic.downcast_ref::<&str>(), Some(&"unwind"));
        let mut order = vec![];
        h.visit_fetch_updates(|id, u| {
            assert_eq!(id, b);
            order.push(match u {
                FetchUpdate::Upload(p) => Some(p.sent),
                FetchUpdate::Response(r) => {
                    r.unwrap();
                    None
                }
            });
            true
        });
        assert_eq!(order, [Some(3), None]);
    }

    #[test]
    fn replay_coalescing_and_cancellation_before_the_reply() {
        use crate::broker::FetchUpdate;
        let (h, tx) = handle_with_injectable_channel();
        for cancel in [true, false] {
            let id = FetchId::next();
            h.pending.reserve_upload(id, 5);
            let token = crate::CancelHandle::new();
            let stage = tx.observe(id, &token).unwrap();
            let flush = stage(4).unwrap();
            assert!(stage(2).is_none());
            assert!(h.response_rx.is_empty());
            flush();
            let mut positions = vec![];
            let mut drain = || {
                h.visit_fetch_updates(|_, u| {
                    let FetchUpdate::Upload(p) = u else { panic!() };
                    positions.push((p.sent, p.complete));
                    true
                });
            };
            drain();
            assert!(stage(3).is_none());
            if cancel {
                stage(1).unwrap()();
                token.cancel();
            } else {
                stage(0).unwrap()();
            }
            drain();
            assert_eq!(
                positions,
                if cancel {
                    vec![(3, false)]
                } else {
                    vec![(3, false), (5, true)]
                }
            );
            assert!(stage(0).is_none());
            tx.send(NetworkToRenderer::FetchResponse(
                id,
                Err(crate::broker::FetchFailure::Retired),
            ))
            .unwrap();
            assert_eq!(h.drain_events().len(), 1);
            assert!(stage(1).is_none());
        }
    }
}
