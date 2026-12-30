//! Fetch updates across nested visits.
use super::{
    handle_with_injectable_channel, ok_response, sse_event, FetchId, NetworkHandle,
    NetworkToRenderer,
};
use crate::broker::{outbox, renderer::Output, FetchFailure, FetchUpdate};
use crate::CancelHandle;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn start(handle: &NetworkHandle, output: &Output) -> (FetchId, FetchId) {
    let first = FetchId::next();
    let second = FetchId::next();
    handle.pending.reserve(first);
    handle.pending.reserve_upload(second, 5);
    output
        .send(NetworkToRenderer::FetchResponse(first, Ok(ok_response())))
        .unwrap();
    let stage = output.observe(second, &CancelHandle::new()).unwrap();
    stage(2).unwrap()();
    (first, second)
}

#[test]
fn nested_retirement() {
    let broker = crate::broker::spawn_network_process(crate::NetClient::default());
    let (owner, h) = broker.create_root();
    let (first, second) = start(&h, h.local_output.as_ref().unwrap());
    let mut visits = vec![];
    h.visit_fetch_updates(|id, update| {
        assert_eq!(id, first);
        assert!(matches!(update, FetchUpdate::Response(Ok(_))));
        owner.end();
        h.visit_fetch_updates(|key, value| {
            assert!(matches!(
                value,
                FetchUpdate::Response(Err(FetchFailure::Retired))
            ));
            visits.push(key);
            true
        });
        true
    });
    assert_eq!(visits, [second]);
    assert!(h.drain_events().is_empty());
    broker.shutdown();
}

#[test]
fn nested_fetch_and_realtime_visits() {
    let (h, tx) = handle_with_injectable_channel();
    let (first, second) = start(&h, &tx);
    let mut order = vec![];
    h.visit_fetch_updates(|id, _| {
        assert_eq!(id, first);
        tx.send(NetworkToRenderer::FetchResponse(second, Ok(ok_response())))
            .unwrap();
        tx.send(sse_event(7, "nested")).unwrap();
        let inner = h.visit_fetch_updates(|key, update| {
            assert_eq!(key, second);
            order.push(match update {
                FetchUpdate::Upload(p) => Some(p.sent),
                FetchUpdate::Response(result) => {
                    result.unwrap();
                    None
                }
            });
            true
        });
        assert_eq!(order, [Some(3), None]);
        assert!(matches!(
            inner.pop_front(),
            Some(NetworkToRenderer::EventSourceEvent(7, _))
        ));
        assert!(inner.pop_front().is_none());
        true
    });
    assert!(h.drain_events().is_empty());
}

struct Interrupt;

fn interrupted(f: impl FnOnce()) {
    if let Err(payload) = catch_unwind(AssertUnwindSafe(f)) {
        if !payload.is::<Interrupt>() {
            std::panic::resume_unwind(payload);
        }
    }
}

#[test]
fn nested_unwind_preserves_unvisited_replies() {
    for interrupt_upload in [true, false] {
        let (h, tx) = handle_with_injectable_channel();
        let (first, second) = start(&h, &tx);
        let third = FetchId::next();
        let fourth = FetchId::next();
        h.pending.reserve(third);
        h.pending.reserve(fourth);
        tx.send(sse_event(7, "outer")).unwrap();
        let mut seen = vec![];
        let outer = h.visit_fetch_updates(|id, _| {
            assert_eq!(id, first);
            for key in [second, third, fourth] {
                tx.send(NetworkToRenderer::FetchResponse(key, Ok(ok_response())))
                    .unwrap();
            }
            interrupted(|| {
                h.visit_fetch_updates(|key, update| {
                    let progress = matches!(update, FetchUpdate::Upload(_));
                    seen.push((key, progress));
                    if (interrupt_upload && progress) || key == third {
                        std::panic::panic_any(Interrupt);
                    }
                    true
                });
            });
            assert_eq!(seen.len(), if interrupt_upload { 1 } else { 3 });
            true
        });
        assert!(matches!(
            outer.pop_front(),
            Some(NetworkToRenderer::EventSourceEvent(7, _))
        ));
        assert!(outer.pop_front().is_none());
        h.visit_fetch_updates(|id, u| {
            seen.push((id, matches!(u, FetchUpdate::Upload(_))));
            true
        });
        assert_eq!(
            seen,
            [
                (second, true),
                (second, false),
                (third, false),
                (fourth, false)
            ]
        );
    }
}

struct Sample {
    id: FetchId,
    token: CancelHandle,
    stage: crate::upload::Observer,
    sent: usize,
    done: bool,
}

struct Run<'a> {
    rows: Vec<Sample>,
    output: &'a Output,
    state: u32,
}

impl Run<'_> {
    fn draw(&mut self, bound: usize) -> usize {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state as usize % bound
    }

    fn arrive(&mut self) {
        let index = self.draw(self.rows.len());
        let action = self.draw(24);
        let left = self.draw(16);
        let row = &self.rows[index];
        match action {
            0 => {
                let _ = outbox::flush(self.output.retire(&mut vec![], &mut vec![]));
            }
            1..=3 => row.token.cancel(),
            4..=8 => {
                let _ = self
                    .output
                    .send(NetworkToRenderer::FetchResponse(row.id, Ok(ok_response())));
            }
            _ => {
                if let Some(flush) = (row.stage)(left) {
                    flush();
                }
            }
        }
    }

    fn visit(&mut self, h: &NetworkHandle, depth: usize) {
        h.visit_fetch_updates(|id, update| {
            let row = self.rows.iter_mut().find(|r| r.id == id).unwrap();
            assert!(!row.done);
            match update {
                FetchUpdate::Upload(p) => {
                    assert!(p.sent > row.sent && p.sent <= 16);
                    assert_eq!(p.complete, p.sent == 16);
                    row.sent = p.sent;
                }
                FetchUpdate::Response(_) => row.done = true,
            }
            if depth > 0 {
                self.arrive();
                match self.draw(4) {
                    0 => std::panic::panic_any(Interrupt),
                    1 | 2 => self.visit(h, depth - 1),
                    _ => {}
                }
            }
            true
        });
    }
}

#[test]
fn monotonic_updates_until_one_response() {
    for seed in 1..=64 {
        eprintln!("upload seed={seed}");
        let (h, tx) = handle_with_injectable_channel();
        let rows = (0..8)
            .map(|_| {
                let id = FetchId::next();
                h.pending.reserve_upload(id, 16);
                let token = CancelHandle::new();
                let stage = tx.observe(id, &token).unwrap();
                Sample {
                    id,
                    token,
                    stage,
                    sent: 0,
                    done: false,
                }
            })
            .collect();
        let mut run = Run {
            rows,
            output: &tx,
            state: seed,
        };
        for _ in 0..16 {
            for _ in 0..4 {
                run.arrive();
            }
            interrupted(|| run.visit(&h, 3));
        }
        outbox::flush(tx.retire(&mut vec![], &mut vec![])).unwrap();
        run.visit(&h, 0);
        assert!(run.rows.iter().all(|row| row.done));
        assert!(h.pending.is_empty());
    }
}

#[test]
fn replay_coalescing_and_cancellation_before_the_reply() {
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

#[test]
fn local_and_rebuffered_replies_share_the_upload_row() {
    for local in [true, false] {
        let (handle, output) = handle_with_injectable_channel();
        let id = FetchId::next();
        handle.pending.reserve_upload(id, 1);
        let stage = output.observe(id, &CancelHandle::new()).unwrap();
        stage(0).unwrap()();
        if local {
            handle.local_reply(id, Ok(ok_response()));
        } else {
            handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
                id,
                Ok(ok_response()),
            )]);
        }
        let mut order = vec![];
        handle.visit_fetch_updates(|key, update| {
            assert_eq!(key, id);
            order.push(matches!(update, FetchUpdate::Upload(_)));
            true
        });
        assert_eq!(order, [true, false]);
        assert!(handle.pending.is_empty());
        assert!(handle.drain_events().is_empty());
    }
}

#[test]
fn unwind_restores_interleaved_upload_positions() {
    let (handle, output) = handle_with_injectable_channel();
    let (first, second) = start(&handle, &output);
    let (third, fourth) = start(&handle, &output);
    interrupted(|| {
        handle.visit_fetch_updates(|id, _| {
            assert_eq!(id, first);
            std::panic::panic_any(Interrupt);
        });
    });
    let mut seen = vec![];
    handle.visit_fetch_updates(|id, update| {
        seen.push((id, matches!(update, FetchUpdate::Upload(_))));
        true
    });
    assert_eq!(seen, [(second, true), (third, false), (fourth, true)]);
}
