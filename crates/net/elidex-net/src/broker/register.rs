//! Slot #10.6c: `RegisterRenderer` ack-handshake helper.
//!
//! Extracted from `broker/handle.rs` in slot #10.6c Copilot R2
//! HX5 once the new helper + its tests pushed the parent file
//! past the project's ~1000-line file-split threshold (the same
//! convention applied earlier in slot #10.5 to
//! `vm/gc/mod.rs:16-28` and `vm/host/headers/mod.rs:67-82`).
//!
//! Defines:
//! - [`REGISTER_ACK_TIMEOUT`] — 500 ms upper bound on the
//!   `RegisterRenderer` ack wait.  See the doc comment for the
//!   trade-off rationale.
//! - [`send_registration`] lets subscribers shorten that ceiling.

use super::RegistrationError;
use std::time::{Duration, Instant};

use super::{requests::RequestSender, NetworkProcessControl};

/// Slot #10.6c: upper bound a renderer-creation call waits for
/// the broker's `RegisterRenderer` ack.
///
/// **500 ms** is intentionally tight: the healthy path is
/// sub-millisecond (one broker iteration —
/// `sel.ready_timeout(1s)` wakes immediately on the new control
/// message — plus the ack send), and even a heavily-loaded
/// broker drains control before request and inserts into
/// `clients` in tens of microseconds.  Anything past 500 ms is
/// pathology (broker thread starved, hung in a long lock, or
/// blocked on a slow `cleanup_finished` poll), at which point
/// we'd rather fast-fail to a pre-unregistered handle than
/// freeze the caller for several seconds.
///
/// The shorter ceiling matters because
/// [`super::handle::NetworkProcessHandle::create_renderer_handle`]
/// / [`super::handle::NetworkHandle::create_sibling_handle`]
/// are called directly from browser-thread paths (e.g.
/// `App::open_new_tab`, `sw_coordinator::register`) and the
/// `new Worker()` constructor in the JS host — none of those
/// tolerate a multi-second freeze of the event loop on a
/// stalled broker (Copilot R1).  An R1-era 5 s ceiling would
/// have been a UX regression on the very paths that drove the
/// original race fix.
///
/// On timeout the caller receives a pre-unregistered
/// `NetworkHandle` so every subsequent operation surfaces the
/// slot #10.6b synthetic error path immediately rather than
/// queueing into a broker that has no `clients` entry for us.
/// The timeout branch ALSO sends a follow-up
/// [`NetworkProcessControl::UnregisterRenderer`] so a broker
/// that resumes draining later cleans up the stale entry
/// itself (FIFO on `control_tx` guarantees the orphan-
/// preventing pair is processed in order — Copilot R1 F1).
pub(super) const REGISTER_ACK_TIMEOUT: Duration = Duration::from_millis(500);

/// Slot #10.6c: send `RegisterRenderer { client_id,
/// response_tx, ack_tx }` on `control_tx` and block on the ack receiver up
/// to [`REGISTER_ACK_TIMEOUT`].  Returns an error when the caller
/// should construct a **pre-unregistered** [`super::handle::NetworkHandle`]
/// (the ack was lost — broker is hung or already gone — or the
/// broker refused it because the parent has retired),
/// and the connection sender on a healthy ack.
///
/// `caller_label` distinguishes the warn-log emit site
/// (`create_renderer_handle` vs `create_sibling_handle`) so an
/// operator chasing an ack-timeout in the wild can pinpoint the
/// factory without adding a stack-trace to every log line.
///
/// The `bounded(1)` capacity is the standard rendezvous shape
/// for a single-shot ack: it guarantees that a successful broker
/// send happens-before the receiver's `recv` returns Ok.  A
/// `bounded(0)` rendezvous would also work but adds a
/// synchronous-handoff requirement that does nothing for
/// correctness here (the broker has already inserted into
/// `clients` by the time it sends the ack — buffering one element
/// for the broker to release the channel immediately is fine).
#[cfg(test)]
fn register_with_timeout(
    control_tx: &crossbeam_channel::Sender<NetworkProcessControl>,
    client_id: u64,
    work: std::sync::Arc<super::work::ClientWork>,
    response_tx: super::renderer::Output,
    caller_label: &'static str,
    timeout: Duration,
) -> Result<RequestSender, RegistrationError> {
    send_registration(
        control_tx,
        client_id,
        work,
        response_tx,
        caller_label,
        Instant::now() + timeout.min(REGISTER_ACK_TIMEOUT),
    )?
    .receive()
}

pub(super) struct PendingRegistration {
    registry: Option<super::registry::ClientRegistry>,
    control: Option<crossbeam_channel::Sender<NetworkProcessControl>>,
    client_id: u64,
    caller: &'static str,
    ack: crossbeam_channel::Receiver<RequestSender>,
    deadline: Instant,
}

pub(super) fn send_registration(
    control_tx: &crossbeam_channel::Sender<NetworkProcessControl>,
    client_id: u64,
    work: std::sync::Arc<super::work::ClientWork>,
    response_tx: super::renderer::Output,
    caller_label: &'static str,
    deadline: Instant,
) -> Result<PendingRegistration, RegistrationError> {
    let (ack_tx, ack_rx) = crossbeam_channel::bounded(1);

    if control_tx
        .send(NetworkProcessControl::RegisterRenderer {
            client_id,
            work,
            response_tx,
            ack_tx,
        })
        .is_err()
    {
        // Broker control channel is already closed: no point
        // waiting on the ack at all.  Return pre-unregistered so
        // the caller's NetworkHandle short-circuits every
        // subsequent operation via the slot #10.6b machinery.
        return Err(RegistrationError::Disconnected);
    }

    Ok(PendingRegistration {
        registry: None,
        control: Some(control_tx.clone()),
        client_id,
        caller: caller_label,
        ack: ack_rx,
        deadline,
    })
}

impl PendingRegistration {
    pub(super) fn tracked(mut self, registry: super::registry::ClientRegistry) -> Self {
        self.registry = Some(registry);
        self
    }

    pub(super) fn id(&self) -> u64 {
        self.client_id
    }

    pub(super) fn receive(mut self) -> Result<RequestSender, RegistrationError> {
        let result = self.ack.recv_deadline(self.deadline);
        self.complete(result)
    }

    #[cfg(test)]
    pub(super) fn expire_at(&mut self, deadline: Instant) {
        self.deadline = deadline;
    }

    pub(super) fn register<'a>(&'a self, select: &mut crossbeam_channel::Select<'a>) -> usize {
        select.recv(&self.ack)
    }

    pub(super) fn try_receive(&mut self) -> Option<Result<RequestSender, RegistrationError>> {
        use crossbeam_channel::{RecvTimeoutError, TryRecvError};
        let result = match self.ack.try_recv() {
            Ok(sender) => Ok(sender),
            Err(TryRecvError::Empty) if Instant::now() < self.deadline => return None,
            Err(TryRecvError::Empty) => Err(RecvTimeoutError::Timeout),
            Err(TryRecvError::Disconnected) => Err(RecvTimeoutError::Disconnected),
        };
        Some(self.complete(result))
    }

    fn complete(
        &mut self,
        result: Result<RequestSender, crossbeam_channel::RecvTimeoutError>,
    ) -> Result<RequestSender, RegistrationError> {
        match result {
            Ok(sender) if Instant::now() < self.deadline => {
                if let Some(registry) = &self.registry {
                    registry.publish(self.client_id, self.deadline)?;
                }
                self.registry = None;
                self.control = None;
                Ok(sender)
            }
            Ok(_) | Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                tracing::warn!(
                    client_id = self.client_id,
                    caller = self.caller,
                    "RegisterRenderer ack timed out"
                );
                Err(RegistrationError::Timeout)
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                // A rejected registration or a closed broker has no live entry.
                self.control = None;
                Err(RegistrationError::Disconnected)
            }
        }
    }
}

impl Drop for PendingRegistration {
    fn drop(&mut self) {
        // A timeout or abandonment must follow Register on the same FIFO,
        // even if the broker has not processed the request yet.
        if let Some(registry) = &self.registry {
            registry.retire(self.client_id);
        } else if let Some(control) = &self.control {
            super::issuer::unregister(control, self.client_id);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Slot #10.6c unit tests for [`send_registration`].  The
    //! integration coverage in `broker/tests/lifecycle.rs`
    //! exercises the live-broker happy path and the broker-
    //! exited disconnect path, but the **timeout** branch is
    //! hard to trigger with a real broker (we'd have to hang
    //! the broker thread for >`REGISTER_ACK_TIMEOUT`).  These
    //! tests drive [`send_registration`] directly with
    //! a tight injected timeout against a manually-controlled
    //! `control_rx` so the timeout / pre-unregistered cleanup
    //! branches fire deterministically in milliseconds.
    use std::time::Duration;

    use super::*;

    #[test]
    fn abandoning_registration_withdraws_once_even_before_the_broker_reads_it() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let (output, _events) = super::super::renderer::Pending::default().channel();
        let pending = send_registration(
            &tx,
            42,
            std::sync::Arc::default(),
            output,
            "test",
            Instant::now() + REGISTER_ACK_TIMEOUT,
        )
        .unwrap();
        drop(pending);
        assert!(matches!(
            rx.try_recv(),
            Ok(NetworkProcessControl::RegisterRenderer { client_id: 42, .. })
        ));
        assert!(matches!(
            rx.try_recv(),
            Ok(NetworkProcessControl::UnregisterRenderer { client_id: 42 })
        ));
        assert!(rx.is_empty());
    }

    #[test]
    fn queued_ack_cannot_publish_after_the_deadline() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let (output, _events) = super::super::renderer::Pending::default().channel();
        let pending = send_registration(
            &tx,
            42,
            std::sync::Arc::default(),
            output,
            "test",
            Instant::now(),
        )
        .unwrap();
        let NetworkProcessControl::RegisterRenderer { ack_tx, .. } = rx.try_recv().unwrap() else {
            panic!("expected registration");
        };
        let mut requests = crate::broker::requests::Requests::new();
        ack_tx.send(requests.register(42)).unwrap();
        assert!(matches!(pending.receive(), Err(RegistrationError::Timeout)));
        assert!(matches!(
            rx.try_recv(),
            Ok(NetworkProcessControl::UnregisterRenderer { client_id: 42 })
        ));
        assert!(rx.is_empty());
    }

    /// Slot #10.6c (Copilot R1 F1) regression: when the ack
    /// times out, `register_with_timeout` must NOT leave the
    /// `Register` message orphaned in `control_tx` — a stalled-
    /// but-alive broker that resumes draining later would
    /// process the Register, insert into `clients`, and never
    /// see a matching cleanup.  The fix is to queue a follow-up
    /// `UnregisterRenderer` on the timeout branch; FIFO on the
    /// crossbeam channel guarantees broker drains
    /// `Register → UnregisterRenderer` in order so the orphan
    /// entry is cleaned by the broker's standard
    /// `UnregisterRenderer` teardown sequence even when the
    /// caller's `NetworkHandle::Drop` runs much later (or
    /// not at all under embedder leak).
    #[test]
    fn timeout_emits_followup_unregister_to_clean_late_register() {
        let (control_tx, control_rx) = crossbeam_channel::unbounded();
        let (response_tx, _response_rx) = super::super::renderer::Pending::default().channel();

        let started = std::time::Instant::now();
        let sender = register_with_timeout(
            &control_tx,
            999,
            std::sync::Arc::default(),
            response_tx,
            "test",
            Duration::from_millis(20),
        );
        let elapsed = started.elapsed();
        assert!(
            matches!(sender, Err(RegistrationError::Timeout)),
            "timeout branch must return pre-unregistered=true"
        );
        assert!(
            elapsed >= Duration::from_millis(20) && elapsed < Duration::from_millis(500),
            "timeout fired in {elapsed:?}; expected ≥ 20 ms and well below the 500 ms production ceiling"
        );

        // FIFO order on `control_tx`: Register first, then the
        // follow-up UnregisterRenderer.  Both sides arrive
        // synchronously in `control_rx` because the channel is
        // unbounded and the sends are local.
        match control_rx.try_recv() {
            Ok(NetworkProcessControl::RegisterRenderer { client_id, .. }) => {
                assert_eq!(client_id, 999, "first message must be the Register we sent");
            }
            other => panic!("expected RegisterRenderer, got {other:?}"),
        }
        match control_rx.try_recv() {
            Ok(NetworkProcessControl::UnregisterRenderer { client_id }) => {
                assert_eq!(
                    client_id, 999,
                    "follow-up must be the matching UnregisterRenderer for the same cid"
                );
            }
            other => {
                panic!("expected follow-up UnregisterRenderer (Copilot R1 F1 fix), got {other:?}")
            }
        }
        // No further messages.
        assert!(
            control_rx.try_recv().is_err(),
            "extra control messages emitted by register_with_timeout timeout branch — \
             only Register + UnregisterRenderer are expected"
        );
    }

    /// Slot #10.6c regression: if `control_tx` is already
    /// disconnected (broker has exited), `register_with_timeout`
    /// must take the SendError fast-fail branch and return
    /// `no sender` synchronously — no waiting on
    /// the ack channel at all.  Disconnect-after-Send is
    /// covered separately by the integration tests.
    #[test]
    fn send_error_fast_fail_when_broker_already_gone() {
        let (control_tx, control_rx) = crossbeam_channel::unbounded();
        drop(control_rx);
        let (response_tx, _response_rx) = super::super::renderer::Pending::default().channel();

        let started = std::time::Instant::now();
        let sender = register_with_timeout(
            &control_tx,
            42,
            std::sync::Arc::default(),
            response_tx,
            "test",
            // The timeout would only fire if we got past the
            // SendError check.  Use a value that would visibly
            // dominate wall-clock if the fast-fail regressed.
            Duration::from_secs(10),
        );
        let elapsed = started.elapsed();
        assert!(matches!(sender, Err(RegistrationError::Disconnected)));
        assert!(
            elapsed < Duration::from_millis(100),
            "fast-fail branch took {elapsed:?}; expected sub-100 ms — \
             register_with_timeout waited on ack despite the dead control_tx"
        );
    }

    #[test]
    fn ack_path_returns_live_handle() {
        use crate::broker::{
            requests::{Requests, Turn},
            BrokerRequest, RendererToNetwork,
        };
        let (control_tx, control_rx) = crossbeam_channel::unbounded();
        let (response_tx, _response_rx) = super::super::renderer::Pending::default().channel();
        let surrogate = std::thread::spawn(move || {
            let mut requests = Requests::new();
            let NetworkProcessControl::RegisterRenderer {
                client_id, ack_tx, ..
            } = control_rx.recv_timeout(Duration::from_secs(2)).unwrap()
            else {
                panic!("expected registration")
            };
            ack_tx.send(requests.register(client_id)).unwrap();
            requests
        });
        let sender = register_with_timeout(
            &control_tx,
            7,
            std::sync::Arc::default(),
            response_tx,
            "test",
            Duration::from_secs(2),
        )
        .unwrap();
        let mut requests = surrogate.join().unwrap();
        sender
            .send(BrokerRequest::Message(RendererToNetwork::Shutdown))
            .unwrap();
        let Some(Turn::Ready(inbox)) = requests.next() else {
            panic!("expected ready receiver")
        };
        assert!(matches!(
            inbox.receive(),
            (7, BrokerRequest::Message(RendererToNetwork::Shutdown))
        ));
    }

    #[test]
    fn disconnected_path_returns_pre_unregistered_without_followup_unregister() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let (output, _events) = super::super::renderer::Pending::default().channel();
        let pending = send_registration(
            &tx,
            123,
            std::sync::Arc::default(),
            output,
            "test",
            Instant::now() + REGISTER_ACK_TIMEOUT,
        )
        .unwrap();
        // Drop only the acknowledgement sender. Keep the control receiver
        // alive so an erroneous withdrawal would still be observable.
        let NetworkProcessControl::RegisterRenderer { ack_tx, .. } = rx.try_recv().unwrap() else {
            panic!("expected registration");
        };
        drop(ack_tx);
        assert!(matches!(
            pending.receive(),
            Err(RegistrationError::Disconnected)
        ));
        assert!(rx.is_empty());
    }
}
