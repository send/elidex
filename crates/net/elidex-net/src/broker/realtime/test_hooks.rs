use super::{terminal, BrokerRequest, Completion, Event, NetworkHandle, Operation, Request};
use crate::ws::WsCommandPort;
impl NetworkHandle {
    /// Queue a synthetic retry task and probe whether its receiver authorized it.
    #[cfg(feature = "test-hooks")]
    pub fn mock_retry_task(
        &self,
        id: u64,
        task: crate::broker::RetryTask,
    ) -> impl FnOnce() -> bool {
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        self.rebuffer_events(vec![Event::EventSourceRetry(id, task, tx)]);
        move || rx.try_recv().is_ok()
    }

    pub(in crate::broker) fn inject(&self, events: Vec<Event>) -> Vec<Event> {
        let mut other = Vec::new();
        for event in events {
            let op = match &event {
                Event::WebSocketEvent(id, _) => Operation::WebSocket(*id),
                Event::EventSourceEvent(id, _) | Event::EventSourceRetry(id, ..) => {
                    Operation::EventSource(*id)
                }
                _ => {
                    other.push(event);
                    continue;
                }
            };
            let mut streams = self.mock_streams.borrow_mut();
            if let Some(BrokerRequest::Open(_, end)) = streams.get(&op) {
                let done = terminal(&event);
                let _ = end.emit(event);
                if done {
                    streams.remove(&op);
                }
            } else if self.mock_responses.is_none() {
                other.push(event);
            }
        }
        other
    }
    pub(crate) fn take_socket(&self, id: u64) -> (WsCommandPort, Box<Completion>) {
        let Some(BrokerRequest::Open(Request::WebSocketOpen { commands, .. }, end)) = self
            .mock_streams
            .borrow_mut()
            .remove(&Operation::WebSocket(id))
        else {
            panic!("expected websocket")
        };
        (commands, end)
    }
}
