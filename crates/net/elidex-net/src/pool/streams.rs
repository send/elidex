//! HTTP/2 stream admission and request-body progress.
use crate::error::{NetError, NetErrorKind};
use bytes::{Buf, Bytes};
use futures_util::task::AtomicWaker;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::sync::watch;

pub(super) struct State {
    limit: usize,
    active: usize,
    ended: bool,
}

pub(crate) struct Flow {
    state: watch::Sender<State>,
    pub(super) waker: AtomicWaker,
}

impl Flow {
    pub(super) fn new() -> Self {
        Self {
            state: watch::channel(State {
                limit: 1,
                active: 0,
                ended: false,
            })
            .0,
            waker: AtomicWaker::new(),
        }
    }

    pub(super) fn publish(&self, limit: usize, ended: bool) {
        self.state.send_if_modified(|s| {
            let changed = s.limit != limit || (ended && !s.ended);
            s.limit = limit;
            s.ended |= ended;
            changed
        });
    }

    #[cfg(test)]
    pub(super) async fn wait_for_zero(&self) {
        self.state
            .subscribe()
            .wait_for(|s| s.limit == 0 && !s.ended)
            .await
            .unwrap();
    }

    #[cfg(test)]
    pub(crate) async fn wait_for_multiplexing(&self) {
        self.state
            .subscribe()
            .wait_for(|s| s.limit > 1)
            .await
            .unwrap();
    }

    pub(crate) fn ended(&self) -> bool {
        self.state.borrow().ended
    }

    pub(super) fn subscribe(&self) -> watch::Receiver<State> {
        self.state.subscribe()
    }

    pub(super) fn reserve(&self) -> bool {
        self.state.send_if_modified(|s| {
            if s.ended || s.active >= s.limit {
                return false;
            }
            s.active += 1;
            true
        })
    }

    #[cfg(test)]
    pub(super) async fn first_unlimited(&self) -> Result<(), NetError> {
        self.first(&mut super::WaitBudget::new(None)).await
    }

    // Subscribe before checking so a concurrent SETTINGS or EOF cannot be lost.
    pub(super) async fn first(&self, budget: &mut super::WaitBudget) -> Result<(), NetError> {
        let mut changes = self.state.subscribe();
        loop {
            budget.check()?;
            if self.reserve() {
                return budget.leave();
            }
            budget.start()?;
            if self.ended()
                || tokio::select! {
                    error = budget.timer() => return Err(error),
                    result = changes.changed() => result.is_err(),
                }
            {
                return Err(NetError::new(
                    NetErrorKind::Other,
                    "HTTP/2 closed before the first request",
                ));
            }
        }
    }
    pub(crate) fn release(&self) {
        self.state.send_modify(|s| s.active -= 1);
    }
}

pub(super) struct Observer(pub Arc<Flow>);
impl Drop for Observer {
    fn drop(&mut self) {
        self.0.publish(0, true);
    }
}

// Hyper can hand an entire body to h2 before flow control allows it onto
// the wire. Track consumption of the DATA buffer rather than Body polling.
pub(crate) struct Upload(pub Bytes, pub Arc<AtomicBool>, pub crate::upload::Tap);
impl Buf for Upload {
    fn chunk(&self) -> &[u8] {
        self.0.chunk()
    }
    fn remaining(&self) -> usize {
        self.0.remaining()
    }
    fn advance(&mut self, n: usize) {
        if n != 0 {
            self.2.consume(
                || {
                    self.0.advance(n);
                    self.0.len()
                },
                || self.1.store(true, Ordering::Release),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt;

    #[tokio::test]
    async fn first_stream_observes_zero_then_increase_or_driver_drop() {
        for closed in [false, true] {
            let flow = Arc::new(Flow::new());
            let observer = Observer(flow.clone());
            flow.publish(0, false);
            let mut first = std::pin::pin!(flow.first_unlimited());
            assert!(first.as_mut().now_or_never().is_none());
            if closed {
                drop(observer);
            } else {
                flow.publish(1, false);
            }
            assert_eq!(first.await.is_err(), closed);
            assert!(!flow.reserve());
        }
    }

    #[tokio::test]
    async fn settings_wake_the_first_sender_without_other_traffic() {
        use crate::connector::ConnectedStream;
        use crate::pool::{ConnectionPool, PooledConnection};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let tcp = crate::connector::TcpDial::LOOPBACK
                .connect("127.0.0.1", listener.local_addr().unwrap().port())
                .await
                .unwrap();
            let (mut peer, _) = listener.accept().await.unwrap();
            let PooledConnection::H2(mut h) =
                ConnectionPool::handshake(ConnectedStream::Plain(tcp), true)
                    .await
                    .unwrap()
            else {
                panic!("expected h2")
            };
            let mut changes = h.flow.state.subscribe();
            peer.write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0])
                .await
                .unwrap();
            changes.wait_for(|s| s.limit == 0).await.unwrap();
            let mut first = std::pin::pin!(h.flow.first_unlimited());
            assert!(first.as_mut().now_or_never().is_none());
            peer.write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 1])
                .await
                .unwrap();
            first.await.unwrap();
            let request = http::Request::get("http://example.org/")
                .body(http_body_util::Full::default())
                .unwrap();
            let mut response = std::pin::pin!(h.sender.send_request(request));
            assert!(response.as_mut().now_or_never().is_none());
            peer.read_exact(&mut [0; 24]).await.unwrap();
            loop {
                let mut header = [0; 9];
                peer.read_exact(&mut header).await.unwrap();
                if header[3] == 1 {
                    break;
                }
                let len = u32::from_be_bytes([0, header[0], header[1], header[2]]);
                peer.read_exact(&mut vec![0; usize::try_from(len).unwrap()])
                    .await
                    .unwrap();
            }
        })
        .await
        .unwrap();
    }
}
