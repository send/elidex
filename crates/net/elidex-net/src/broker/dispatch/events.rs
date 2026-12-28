//! One rotation shared by WebSocket and EventSource feedback.
use super::{NetworkProcessState, NetworkToRenderer, SseHandle, WsHandle, TURN_LIMIT};
use crossbeam_channel::TryRecvError;

pub(super) type Connection = (u64, u64);

/// Every queued source has a key in its handle map until it leaves the rotation.
#[derive(Clone, Copy)]
pub(super) enum Source {
    Ws(Connection),
    Sse(Connection),
}

impl NetworkProcessState {
    pub(super) fn remove_sources(&mut self, client_id: u64) {
        self.sources.retain(|source| match source {
            Source::Ws((cid, _)) | Source::Sse((cid, _)) => *cid != client_id,
        });
        self.scan_left = self.scan_left.min(self.sources.len());
    }

    pub(super) fn add_ws(&mut self, key: Connection, handle: WsHandle) {
        if self.ws_handles.insert(key, handle).is_none() {
            self.sources.push_back(Source::Ws(key));
        }
    }

    pub(super) fn add_sse(&mut self, key: Connection, handle: SseHandle) {
        if self.sse_handles.insert(key, handle).is_none() {
            self.sources.push_back(Source::Sse(key));
        }
    }

    pub(super) fn forward_events(&mut self) {
        // Count empty and disconnected probes too. After a delivery, check
        // every source again before sleeping, continuing across turns.
        if self.scan_left == 0 {
            self.scan_left = self.sources.len();
        }
        for _ in 0..TURN_LIMIT {
            if self.scan_left == 0 {
                break;
            }
            let Some(source) = self.sources.pop_front() else {
                self.scan_left = 0;
                break;
            };
            self.scan_left -= 1;
            let (cid, result) = match source {
                Source::Ws(key @ (cid, id)) => (
                    cid,
                    self.ws_handles[&key]
                        .event_rx
                        .try_recv()
                        .map(|event| NetworkToRenderer::WebSocketEvent(id, event)),
                ),
                Source::Sse(key @ (cid, id)) => (
                    cid,
                    self.sse_handles[&key]
                        .event_rx
                        .try_recv()
                        .map(|event| NetworkToRenderer::EventSourceEvent(id, event)),
                ),
            };
            match result {
                Ok(event) => {
                    if let Some(client) = self.clients.get(&cid).filter(|c| c.work.active()) {
                        let _ = client.response_tx.send(event);
                    }
                    self.scan_left = self.sources.len() + 1;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    match source {
                        Source::Ws(key) => {
                            self.ws_handles.remove(&key);
                            if let Some(client) = self.clients.get(&cid) {
                                client.work.finish(super::Operation::WebSocket(key.1));
                            }
                        }
                        Source::Sse(key) => {
                            self.sse_handles.remove(&key);
                            if let Some(client) = self.clients.get(&cid) {
                                client.work.finish(super::Operation::EventSource(key.1));
                            }
                        }
                    }
                    continue;
                }
            }
            self.sources.push_back(source);
        }
    }
}
