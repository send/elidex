//! Bind a VM to a registered client with a manually driven broker.
use super::{Arc, BrokerRequest, NetClient, NetworkProcessState, RendererToNetwork, Turn};
use crate::broker::realtime::Feedback;
use crate::broker::NetworkHandle;
use std::time::Duration;

impl NetworkHandle {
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
