//! Opt-in fetch timing and results on a dedicated child connection.
use super::{BrokerRequest, FetchId, NetworkHandle, RendererToNetwork, Request, Response};
use std::time::{Duration, Instant};

/// A registration timeout permits retry. A disconnected broker or ended
/// family cannot issue this child.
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

/// A fetch-only child. Use [`Self::register`] for non-consuming
/// readiness. After queued events, outstanding IDs yield one abort
/// each before the receiver reports disconnection.
pub struct FetchSubscription {
    handle: NetworkHandle,
    events: super::delivery::Deliveries,
}

impl NetworkHandle {
    /// Register a child with a private ordered start and completion stream.
    /// The timeout can shorten the usual registration ceiling.
    pub fn subscribe_fetches(
        &self,
        timeout: Duration,
    ) -> Result<FetchSubscription, RegistrationError> {
        let (handle, status) =
            self.register_endpoint((self.client_id != 0).then_some(self.client_id), timeout);
        status?;
        let (tx, events) = super::delivery::channel();
        handle
            .scope
            .registry()
            .with_client(handle.client_id, |dest| {
                dest.subscriber = Some(tx.clone());
                #[cfg(feature = "test-hooks")]
                if handle.mock_responses.is_some() {
                    return Ok(());
                }
                handle
                    .request_tx
                    .send(BrokerRequest::Subscribe(tx))
                    .map_err(|()| RegistrationError::Disconnected)
            })
            .ok_or(RegistrationError::Disconnected)??;
        Ok(FetchSubscription { handle, events })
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
        let registry = self.handle.scope.registry();
        #[cfg(feature = "test-hooks")]
        if self.handle.mock_responses.is_some() {
            let tx = registry
                .with_client(self.handle.client_id, |dest| {
                    let tx = dest.subscriber.clone()?;
                    self.events.reserve(id);
                    Some(tx)
                })
                .flatten()
                .ok_or(SendFailed(id))?;
            let at = Instant::now();
            let event = if start_by.is_some_and(|end| at >= end) {
                FetchEvent::NotStarted(id)
            } else {
                if tx.send(FetchEvent::Started(id, at)).is_err() {
                    return Ok(id);
                }
                FetchEvent::Response(id, self.handle.fetch_blocking(request))
            };
            // A concurrent retirement may have committed the abort already.
            let _ = tx.send(event);
            return Ok(id);
        }
        registry
            .with_client(self.handle.client_id, |_| {
                self.events.reserve(id);
                self.handle
                    .request_tx
                    .send(BrokerRequest::Scheduled(id, request, start_by, None))
                    .map_err(|()| {
                        self.events.withdraw(id);
                        SendFailed(id)
                    })?;
                Ok(id)
            })
            .unwrap_or(Err(SendFailed(id)))
    }

    /// Cancel a waiting or running request on this connection.
    #[must_use]
    pub fn cancel(&self, id: FetchId) -> bool {
        self.handle
            .request_tx
            .send(BrokerRequest::Message(RendererToNetwork::CancelFetch(id)))
            .is_ok()
    }

    /// Register with a Select for ready or ready_timeout. Read the
    /// event with try_recv after checking the returned index.
    pub fn register<'a>(&'a self, select: &mut crossbeam_channel::Select<'a>) -> usize {
        self.events.register(select)
    }

    fn checked_event(&self, event: FetchEvent) -> FetchEvent {
        match event {
            FetchEvent::Response(id, result) => {
                FetchEvent::Response(id, self.handle.checked_result(result))
            }
            other => other,
        }
    }

    /// Consume the next event, distinguishing empty from disconnected.
    pub fn try_recv(&self) -> Result<FetchEvent, crossbeam_channel::TryRecvError> {
        self.events
            .try_recv()
            .map(|event| self.checked_event(event))
    }

    /// Wait up to the supplied duration for one event.
    pub fn recv_timeout(
        &self,
        timeout: Duration,
    ) -> Result<FetchEvent, crossbeam_channel::RecvTimeoutError> {
        self.events
            .recv_timeout(timeout)
            .map(|event| self.checked_event(event))
    }
}

#[cfg(test)]
mod retry_tests {
    use super::*;
    use crate::broker::{
        issuer::Scope, registry::ClientRegistry, requests::Requests, NetworkProcessControl,
    };
    use std::sync::Arc;

    #[test]
    fn gate_retry_subscription_after_first_timeout() {
        let scope = Scope::new(ClientRegistry::default());
        let (tx, rx) = crossbeam_channel::unbounded();
        let (failed, result) = scope.issue(&Arc::new(tx), None, "timeout", Duration::ZERO);
        assert_eq!(result, Err(RegistrationError::Timeout));
        // Ignore any withdrawal for the first attempt.
        drop(rx.try_iter().collect::<Vec<_>>());
        let broker = std::thread::spawn(move || {
            let mut requests = Requests::new();
            while let Ok(command) = rx.recv() {
                if let NetworkProcessControl::RegisterRenderer {
                    client_id, ack_tx, ..
                } = command
                {
                    ack_tx.send(requests.register(client_id)).unwrap();
                }
            }
        });
        let timeout = Duration::from_secs(2);
        let sibling = failed.create_sibling_handle();
        assert_ne!(sibling.client_id(), 0);
        let sub = failed.subscribe_fetches(timeout).unwrap();
        scope.end();
        assert_eq!(failed.create_sibling_handle().client_id(), 0);
        assert!(failed.subscribe_fetches(timeout).is_err());
        assert!(sub.submit(Request::default(), None).is_err());
        drop((failed, sibling, sub));
        broker.join().unwrap();
    }
}

#[cfg(all(test, feature = "test-hooks"))]
mod consumption_tests {
    use super::*;

    #[test]
    fn gate_success_cannot_escape_between_two_subscription_retirements() {
        let reply = super::super::tests::ok_response();
        let mut second_reply = reply.clone();
        second_reply.url.set_path("/two");
        let parent = NetworkHandle::mock_with_responses(vec![
            (reply.url.clone(), Ok(reply.clone())),
            (second_reply.url.clone(), Ok(second_reply.clone())),
        ]);
        let subscribe = |url| {
            let sub = parent.subscribe_fetches(Duration::from_secs(1)).unwrap();
            let id = sub
                .submit(
                    Request {
                        url,
                        ..Default::default()
                    },
                    None,
                )
                .unwrap();
            assert!(matches!(sub.try_recv(), Ok(FetchEvent::Started(key, _)) if key == id));
            (sub, id)
        };
        let (first, a) = subscribe(reply.url);
        let (second, b) = subscribe(second_reply.url);
        // Hold back the second publisher to model the pause before its sweep.
        let paused = parent
            .scope
            .registry()
            .with_client(second.handle.client_id, |dest| dest.subscriber.take())
            .flatten()
            .unwrap();
        parent.scope.end();
        for (sub, id) in [(&first, a), (&second, b)] {
            assert!(
                matches!(sub.try_recv(),Ok(FetchEvent::Response(key,Err(e))) if key==id && e=="aborted")
            );
        }
        drop(paused);
    }
}
