//! Bidirectional channel abstraction built on `crossbeam_channel`.
//!
//! Provides [`LocalChannel`] and [`channel_pair()`], shared by the browser ↔
//! content IPC layer and the parent ↔ worker messaging layer.

use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, TryRecvError};

/// A bidirectional channel endpoint.
///
/// Each endpoint can send messages of type `S` and receive messages of type `R`.
pub struct LocalChannel<S, R> {
    tx: Sender<S>,
    rx: Receiver<R>,
    // Fields drop in declaration order. The receiver must see Disconnected
    // when the final notification runs, even during thread unwinding.
    wake: WakeOnClose,
}

#[derive(Default)]
struct WakeOnClose(Option<std::sync::Arc<dyn Fn() + Send + Sync>>);

impl WakeOnClose {
    fn notify(&self) {
        if let Some(wake) = &self.0 {
            wake();
        }
    }
}

impl Drop for WakeOnClose {
    fn drop(&mut self) {
        self.notify();
    }
}

impl<S, R> LocalChannel<S, R> {
    /// Wake the receiver after each successful enqueue and once after
    /// disconnection. The callback can run during unwinding and must not panic.
    #[must_use]
    pub fn with_send_wake(mut self, wake: std::sync::Arc<dyn Fn() + Send + Sync>) -> Self {
        self.wake.0 = Some(wake);
        self
    }

    /// Send a message. Returns `Err` if the other end is disconnected.
    pub fn send(&self, msg: S) -> Result<(), crossbeam_channel::SendError<S>> {
        self.tx.send(msg)?;
        self.wake.notify();
        Ok(())
    }

    /// Try to receive a message without blocking.
    pub fn try_recv(&self) -> Result<R, TryRecvError> {
        self.rx.try_recv()
    }

    /// Watch for input or disconnection without reserving a message.
    /// After readiness, use [`Self::try_recv`] and retry an empty read against the original deadline.
    pub fn register<'a>(&'a self, select: &mut crossbeam_channel::Select<'a>) -> usize {
        select.recv(&self.rx)
    }

    /// Receive a message with a timeout.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<R, RecvTimeoutError> {
        self.rx.recv_timeout(timeout)
    }

    /// Number of messages currently queued on the receive side (O(1)).
    ///
    /// A snapshot at call time: it bounds a non-blocking receive scan to the
    /// messages present now, so a concurrent sender cannot make the scan
    /// unbounded (the content event loop's buffer-drain intake uses this to
    /// mirror the Phase-2 drain's snapshot bound — Codex PR#469 R16).
    #[must_use]
    pub fn len(&self) -> usize {
        self.rx.len()
    }

    /// Whether the receive side currently has no queued messages.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rx.is_empty()
    }
}

/// Create a pair of connected bidirectional channels.
///
/// Returns `(a_end, b_end)` where:
/// - `a_end` sends `A` and receives `B`
/// - `b_end` sends `B` and receives `A`
///
/// Uses unbounded channels: the browser sends at most one message per input event,
/// and the content thread drains messages on each loop iteration, so the queue
/// depth is naturally bounded by input rate. Bounded channels risk deadlock when
/// both sides send simultaneously (each blocks waiting for the other to recv).
pub fn channel_pair<A: Send, B: Send>() -> (LocalChannel<A, B>, LocalChannel<B, A>) {
    let (tx_a, rx_a) = crossbeam_channel::unbounded();
    let (tx_b, rx_b) = crossbeam_channel::unbounded();
    (
        LocalChannel {
            tx: tx_a,
            rx: rx_b,
            wake: WakeOnClose::default(),
        },
        LocalChannel {
            tx: tx_b,
            rx: rx_a,
            wake: WakeOnClose::default(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_observes_input_and_disconnect_without_consuming() {
        let (a, b) = channel_pair::<u32, ()>();
        let mut select = crossbeam_channel::Select::new();
        let index = b.register(&mut select);
        assert!(select.try_ready().is_err());
        a.send(17).unwrap();
        assert_eq!(select.try_ready(), Ok(index));
        assert_eq!(b.try_recv(), Ok(17));
        drop(a);
        assert_eq!(select.try_ready(), Ok(index));
        assert_eq!(
            b.try_recv(),
            Err(crossbeam_channel::TryRecvError::Disconnected)
        );
    }

    #[test]
    fn channel_pair_roundtrip() {
        let (a, b) = channel_pair::<String, u32>();
        a.send("hello".to_string()).unwrap();
        b.send(42).unwrap();

        assert_eq!(b.try_recv().unwrap(), "hello");
        assert_eq!(a.try_recv().unwrap(), 42);
    }

    #[test]
    fn try_recv_empty() {
        let (a, _b) = channel_pair::<String, u32>();
        assert!(a.try_recv().is_err());
    }

    #[test]
    fn recv_timeout_empty() {
        let (a, _b) = channel_pair::<String, u32>();
        let result = a.recv_timeout(Duration::from_millis(1));
        assert!(matches!(result, Err(RecvTimeoutError::Timeout)));
    }

    #[test]
    fn disconnect_detected() {
        let (a, b) = channel_pair::<String, u32>();
        drop(b);
        assert!(a.send("test".to_string()).is_err());
    }

    #[test]
    fn multiple_messages_ordered() {
        let (a, b) = channel_pair::<u32, u32>();
        for i in 0..5 {
            a.send(i).unwrap();
        }
        for i in 0..5 {
            assert_eq!(b.try_recv().unwrap(), i);
        }
    }

    #[test]
    fn len_reflects_queued_receive_side() {
        let (a, b) = channel_pair::<u32, u32>();
        // `b.len()`/`b.is_empty()` observe messages queued for `b` to RECEIVE (sent by `a`) —
        // the snapshot the content event loop uses to bound its buffer-drain scan.
        assert!(b.is_empty());
        assert_eq!(b.len(), 0);
        for i in 0..3 {
            a.send(i).unwrap();
        }
        assert!(!b.is_empty());
        assert_eq!(b.len(), 3);
        b.try_recv().unwrap();
        assert_eq!(b.len(), 2);
    }
}
