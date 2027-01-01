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

impl NetworkHandle {
    /// Hold the metadata limit on three siblings without allocating their payloads.
    #[must_use]
    pub fn test_fill_sibling_metadata(&self) -> impl Sized {
        static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let serial = SERIAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let work = self.scope.registry().client_work(self.client_id).unwrap();
        let held = [(); 3].map(|()| {
            let child = self.create_sibling_handle();
            let tree = child
                .scope
                .registry()
                .client_work(child.client_id)
                .unwrap()
                .tree;
            assert_eq!(tree, work.tree);
            let charge = crate::runtime::budget::PROCESS.fill_metadata(child.client_id, tree);
            (charge, child)
        });
        (held, serial)
    }

    /// Current request count, body and metadata bytes.
    #[must_use]
    pub fn test_request_usage(&self) -> (usize, u64, u64) {
        crate::runtime::budget::PROCESS.client_usage(self.client_id)
    }
}

impl NetworkHandle {
    /// Whether the renderer still holds any pending fetch rows.
    #[must_use]
    pub fn test_has_fetch_rows(&self) -> bool {
        !self.pending.is_empty()
    }
}
