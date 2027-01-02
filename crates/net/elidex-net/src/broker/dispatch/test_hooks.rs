//! Bind a VM to a registered client with a manually driven broker.
use super::{Arc, BrokerRequest, NetClient, NetworkProcessState, RendererToNetwork, Turn};
use crate::broker::realtime::Feedback;
use crate::broker::NetworkHandle;
use std::time::Duration;

impl NetworkHandle {
    /// Hold this registration's ordinary slots and report waiting brokers.
    pub fn test_hold_tree(&self) -> impl Fn() -> usize {
        let work = self
            .scope
            .registry()
            .client_work(self.client_id)
            .expect("registered renderer");
        super::Starts::hold_tree(work.tree)
    }

    /// Wait for one response on an otherwise idle renderer.
    pub fn test_fetch_reply(&self, id: crate::broker::FetchId) {
        let notice = self
            .response_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert!(
            matches!(self.consume(notice), Some(super::NetworkToRenderer::FetchResponse(key,_)) if key == id)
        );
    }

    /// Advance the upgrade after construction, then observe the peer after teardown.
    pub fn test_close_peer() -> (Self, impl FnOnce() -> Box<dyn FnOnce() -> Option<u16>>) {
        let mut state = NetworkProcessState::with_runtime(1, crate::runtime::broker().unwrap());
        let (tx, control) = crossbeam_channel::unbounded();
        let limit = Duration::from_secs(3);
        let registration = std::thread::spawn(move || {
            crate::broker::issuer::Scope::new(crate::broker::registry::ClientRegistry::default())
                .issue(&Arc::new(tx), None, "test", limit)
        });
        state.handle_control(control.recv_timeout(limit).unwrap());
        let (renderer, result) = registration.join().unwrap();
        result.unwrap();
        (renderer, move || {
            let Some(Turn::Ready(inbox)) = state.requests.next() else {
                panic!("missing open")
            };
            let (
                cid,
                BrokerRequest::Open(
                    RendererToNetwork::WebSocketOpen {
                        conn_id, commands, ..
                    },
                    end,
                ),
            ) = inbox.receive()
            else {
                panic!("expected WS")
            };
            end.send(crate::ws::WsEvent::Connected {
                protocol: String::new(),
                extensions: String::new(),
            })
            .unwrap();
            Box::new(move || {
                crate::ws::test_io::read_close(commands, end, |worker| {
                    state.add_ws((cid, conn_id), worker);
                    state.drain_requests(&Arc::new(NetClient::default()));
                })
            }) as Box<dyn FnOnce() -> Option<u16>>
        })
    }
}
