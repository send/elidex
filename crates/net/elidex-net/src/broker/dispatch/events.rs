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
    // A broker can unwind after a worker published its last wakeup.
    pub(super) fn detach_streams(&self) {
        for (&(cid, id), socket) in &self.ws_handles {
            if let Some(client) = self.clients.get(&cid) {
                client
                    .response_tx
                    .advance(super::Operation::WebSocket(id), true);
            }
            socket.cancel.cancel();
        }
        for (&(cid, id), source) in &self.sse_handles {
            if let Some(client) = self.clients.get(&cid) {
                client
                    .response_tx
                    .advance(super::Operation::EventSource(id), true);
            }
            source.cancel.cancel();
        }
    }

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
            let (cid, op, result) = match source {
                Source::Ws(key @ (cid, id)) => {
                    let handle = &self.ws_handles[&key];
                    let event = match &handle.ready {
                        Some(rx) => rx.try_recv().map(|()| None),
                        None => handle
                            .event_rx
                            .try_recv()
                            .map(|event| Some(NetworkToRenderer::WebSocketEvent(id, event))),
                    };
                    (cid, super::Operation::WebSocket(id), event)
                }
                Source::Sse(key @ (cid, id)) => {
                    let handle = &self.sse_handles[&key];
                    let event = match &handle.ready {
                        Some(rx) => rx.try_recv().map(|()| None),
                        None => handle
                            .event_rx
                            .try_recv()
                            .map(|event| Some(NetworkToRenderer::EventSourceEvent(id, event))),
                    };
                    (cid, super::Operation::EventSource(id), event)
                }
            };
            match result {
                Ok(event) => {
                    if let Some(client) = self.clients.get(&cid) {
                        if let Some(event) = event {
                            if client.work.active() {
                                let _ = client.response_tx.send(event);
                            }
                        } else {
                            client.response_tx.advance(op, false);
                        }
                    }
                    self.scan_left = self.sources.len() + 1;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    match source {
                        Source::Ws(key) => {
                            self.ws_handles.remove(&key);
                            if let Some(client) = self.clients.get(&cid) {
                                client.response_tx.advance(op, true);
                            }
                        }
                        Source::Sse(key) => {
                            self.sse_handles.remove(&key);
                            if let Some(client) = self.clients.get(&cid) {
                                client.response_tx.advance(op, true);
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
