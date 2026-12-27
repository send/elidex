//! Opt-in fetch timing and results on a dedicated sibling connection.
use super::{BrokerRequest, FetchId, NetworkHandle, RendererToNetwork, Request, Response};
use std::time::{Duration, Instant};

/// A registration timeout permits retry. A disconnected broker or ended
/// family cannot issue this sibling.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistrationError {
    /// The broker did not acknowledge within the caller's budget.
    Timeout,
    /// The broker is gone or the family has ended.
    Disconnected,
}

/// The broker did not receive the request. No event follows for this ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SendFailed(pub FetchId);

/// Private to an admission subscriber. Existing renderer streams are unchanged.
#[derive(Debug)]
pub enum FetchEvent {
    /// Exactly one worker assigned, before connection acquisition.
    Started(FetchId, Instant),
    /// The start deadline was reached in the queue. Terminal.
    NotStarted(FetchId),
    /// Response including the complete body, failure, or cancellation.
    Response(FetchId, Result<Response, String>),
}

/// A fetch-only sibling. Drain queued events before treating disconnection
/// as terminal for all remaining IDs. Use the receiver in a crossbeam select
/// to wait without racing an empty check against registration.
pub struct FetchSubscription {
    handle: NetworkHandle,
    events: crossbeam_channel::Receiver<FetchEvent>,
    #[cfg(feature = "test-hooks")]
    mock: Option<crossbeam_channel::Sender<FetchEvent>>,
}

impl NetworkHandle {
    /// Register a sibling with a private ordered start and completion stream.
    /// The timeout can shorten the usual registration ceiling.
    pub fn subscribe_fetches(
        &self,
        timeout: Duration,
    ) -> Result<FetchSubscription, RegistrationError> {
        let (handle, status) =
            self.register_sibling(timeout.min(super::register::REGISTER_ACK_TIMEOUT));
        let (tx, events) = crossbeam_channel::unbounded();
        #[cfg(feature = "test-hooks")]
        if handle.mock_responses.is_some() {
            return Ok(FetchSubscription {
                handle,
                events,
                mock: Some(tx),
            });
        }
        status?;
        handle
            .request_tx
            .send(BrokerRequest::Subscribe(tx))
            .map_err(|()| RegistrationError::Disconnected)?;
        Ok(FetchSubscription {
            handle,
            events,
            #[cfg(feature = "test-hooks")]
            mock: None,
        })
    }
}

impl FetchSubscription {
    /// Enqueue once. A returned ID does not imply worker assignment.
    pub fn submit(
        &self,
        request: Request,
        start_by: Option<Instant>,
    ) -> Result<FetchId, SendFailed> {
        let id = FetchId::next();
        #[cfg(feature = "test-hooks")]
        if let Some(tx) = &self.mock {
            let at = Instant::now();
            let event = if start_by.is_some_and(|end| at >= end) {
                FetchEvent::NotStarted(id)
            } else {
                tx.send(FetchEvent::Started(id, at))
                    .map_err(|_| SendFailed(id))?;
                FetchEvent::Response(id, self.handle.fetch_blocking(request))
            };
            tx.send(event).map_err(|_| SendFailed(id))?;
            return Ok(id);
        }
        self.handle
            .request_tx
            .send(BrokerRequest::Scheduled(id, request, start_by, None))
            .map_err(|()| SendFailed(id))?;
        Ok(id)
    }

    /// Cancel a waiting or running request on this connection.
    #[must_use]
    pub fn cancel(&self, id: FetchId) -> bool {
        self.handle
            .request_tx
            .send(BrokerRequest::Message(RendererToNetwork::CancelFetch(id)))
            .is_ok()
    }

    /// One FIFO for notices and replies. Empty and disconnected are distinct.
    #[must_use]
    pub fn events(&self) -> &crossbeam_channel::Receiver<FetchEvent> {
        &self.events
    }
}
