//! Opt-in fetch timing and results on a dedicated child connection.
use super::{BrokerRequest, FetchId, NetworkHandle, RendererToNetwork, Request, Response};
use std::time::{Duration, Instant};

/// A registration timeout permits retry. A disconnected broker or ended
/// scope cannot issue this child.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistrationError {
    /// The broker did not acknowledge within the caller's budget.
    Timeout,
    /// The broker is gone or the scope has ended.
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
    /// The start deadline or the observed lifetime expired in the queue. Terminal.
    NotStarted(FetchId),
    /// Response including the complete body, failure, or cancellation.
    Response(FetchId, Result<Response, super::FetchFailure>),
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
        let deadline = Instant::now() + timeout.min(super::register::REGISTER_ACK_TIMEOUT);
        self.start_subscription(deadline)?.wait()
    }

    /// Send one registration without waiting for the broker's reply.
    /// Retries pass the original start deadline. Each attempt gets at most 500 ms.
    pub fn begin_subscribe_fetches(
        &self,
        start_by: Instant,
    ) -> Result<PendingSubscription, RegistrationError> {
        self.start_subscription(
            start_by.min(Instant::now() + super::register::REGISTER_ACK_TIMEOUT),
        )
    }

    fn start_subscription(
        &self,
        deadline: Instant,
    ) -> Result<PendingSubscription, RegistrationError> {
        let parent = (self.client_id != 0).then_some(self.client_id);
        #[cfg(feature = "test-hooks")]
        if self.mock_responses.is_some() {
            let (handle, status) =
                self.register_endpoint(parent, deadline.saturating_duration_since(Instant::now()));
            status?;
            return Ok(PendingSubscription {
                deadline,
                state: Some(Registration::Mock(handle)),
            });
        }
        let pending =
            self.scope
                .begin_issue(&self.control_tx, parent, "subscribe_fetches", deadline)?;
        Ok(PendingSubscription {
            deadline,
            state: Some(Registration::Broker(pending)),
        })
    }
}

enum Registration {
    Broker(super::issuer::PendingIssue),
    #[cfg(feature = "test-hooks")]
    Mock(NetworkHandle),
}

/// One fetch registration. Dropping it withdraws an unfinished request.
#[must_use]
pub struct PendingSubscription {
    deadline: Instant,
    state: Option<Registration>,
}

impl PendingSubscription {
    /// Absolute deadline for this attempt, unchanged across unrelated wakeups.
    #[must_use]
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Register the ack for non-consuming readiness with `Select::ready_deadline`.
    /// Wait only after [`Self::try_finish`] returns `Ok(None)`, up to [`Self::deadline`].
    /// If registration returns `None` (immediate mock or completed attempt), skip the wait.
    /// Drop the select and call `try_finish` again after any wake, even a spurious
    /// one, or if the wait timed out or was skipped.
    pub fn register<'a>(&'a self, select: &mut crossbeam_channel::Select<'a>) -> Option<usize> {
        match self.state.as_ref()? {
            Registration::Broker(issue) => Some(issue.registration.register(select)),
            #[cfg(feature = "test-hooks")]
            Registration::Mock(_) => None,
        }
    }

    /// Only `Ok(None)` needs another turn. A terminal result consumes the attempt.
    pub fn try_finish(&mut self) -> Result<Option<FetchSubscription>, RegistrationError> {
        let handle = match self.state.take().ok_or(RegistrationError::Disconnected)? {
            Registration::Broker(mut issue) => {
                let Some(result) = issue.registration.try_receive() else {
                    self.state = Some(Registration::Broker(issue));
                    return Ok(None);
                };
                issue.endpoint.connect(result?)
            }
            #[cfg(feature = "test-hooks")]
            Registration::Mock(handle) => handle,
        };
        FetchSubscription::install(handle).map(Some)
    }

    fn wait(self) -> Result<FetchSubscription, RegistrationError> {
        let handle = match self.state.ok_or(RegistrationError::Disconnected)? {
            Registration::Broker(issue) => issue.wait()?,
            #[cfg(feature = "test-hooks")]
            Registration::Mock(handle) => handle,
        };
        FetchSubscription::install(handle)
    }
}

/// One image driver owns both the FIFO and the deadline snapshot.
pub struct ImageSubscription(FetchSubscription);

/// A queued operation may be refused when its owner has gone away.
/// This check never grants permission or extends the owner's lifetime.
#[derive(Clone, Debug)]
pub struct StartVeto(std::sync::Weak<dyn Send + Sync>);

impl StartVeto {
    /// Observe a lifetime without acquiring ownership.
    #[must_use]
    pub fn new(lifetime: std::sync::Weak<dyn Send + Sync>) -> Self {
        Self(lifetime)
    }

    /// Whether work that has not yet started must be skipped.
    #[must_use]
    pub fn expired(&self) -> bool {
        self.0.strong_count() == 0
    }
}

/// Images have separate transfer and pool wait deadlines, even without a veto.
#[derive(Debug)]
pub(super) struct ImageStart(Option<StartVeto>);

impl ImageStart {
    #[cfg(test)]
    pub(super) fn live_fixture() -> Self {
        Self(None)
    }

    #[cfg(test)]
    pub(super) fn expired_fixture() -> Self {
        let owner: std::sync::Arc<dyn Send + Sync> = std::sync::Arc::new(());
        Self(Some(StartVeto::new(std::sync::Arc::downgrade(&owner))))
    }

    pub(super) fn expired(&self) -> bool {
        self.0.as_ref().is_some_and(StartVeto::expired)
    }
}

impl ImageSubscription {
    /// Stop after staging a successful response. Return its body and the FIFO release action.
    #[cfg(feature = "test-hooks")]
    #[doc(hidden)]
    pub fn hold_response(&self, id: FetchId) -> impl FnOnce() -> (bytes::Bytes, Box<dyn FnOnce()>) {
        self.0.events.hold(id)
    }

    /// Allow 30 seconds each for pool waits and transfer after assignment.
    pub fn submit(&self, request: Request, start_by: Instant) -> Result<FetchId, SendFailed> {
        self.submit_with_veto(request, start_by, None)
    }

    /// Refuse assignment with the same notice as a missed start deadline
    /// if the observed lifetime ends while the image waits.
    pub fn submit_with_veto(
        &self,
        request: Request,
        start_by: Instant,
        veto: Option<StartVeto>,
    ) -> Result<FetchId, SendFailed> {
        self.0
            .enqueue(request, Some(start_by), Some(ImageStart(veto)))
    }

    /// Cancel an outstanding submission.
    pub fn cancel(&self, id: FetchId) -> bool {
        self.0.cancel(id)
    }

    /// Register for non-consuming readiness.
    pub fn register<'a>(&'a self, select: &mut crossbeam_channel::Select<'a>) -> usize {
        self.0.register(select)
    }

    /// Consume one notice. A previously claimed result costs one turn and returns no event.
    pub fn try_recv(&self) -> Result<Option<FetchEvent>, crossbeam_channel::TryRecvError> {
        Ok(self.0.events.poll_image()?.map(|e| self.0.checked_event(e)))
    }

    /// Claim terminal events for assigned IDs after the FIFO was observed empty.
    #[must_use]
    pub fn take_finished(&mut self, ids: &[FetchId]) -> Vec<FetchEvent> {
        self.0
            .events
            .claim(ids)
            .into_iter()
            .map(|e| self.0.checked_event(e))
            .collect()
    }
}

impl FetchSubscription {
    fn install(handle: NetworkHandle) -> Result<Self, RegistrationError> {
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
                handle.request_tx.send(BrokerRequest::Subscribe(tx))
            })
            .ok_or(RegistrationError::Disconnected)?
            .map_err(|_| RegistrationError::Disconnected)?;
        Ok(FetchSubscription { handle, events })
    }

    /// Enqueue once. A returned ID does not imply worker assignment.
    pub fn submit(
        &self,
        request: Request,
        start_by: Option<Instant>,
    ) -> Result<FetchId, SendFailed> {
        self.enqueue(request, start_by, None)
    }

    /// Transfer exclusive receipt and deadline reconciliation to the image driver.
    #[must_use]
    pub fn into_images(self) -> ImageSubscription {
        ImageSubscription(self)
    }

    fn enqueue(
        &self,
        request: Request,
        start_by: Option<Instant>,
        image: Option<ImageStart>,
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
            let event = if start_by.is_some_and(|end| at >= end)
                || image.as_ref().is_some_and(ImageStart::expired)
            {
                FetchEvent::NotStarted(id)
            } else {
                if tx.send(FetchEvent::Started(id, at)).is_err() {
                    return Ok(id);
                }
                FetchEvent::Response(
                    id,
                    self.handle
                        .fetch_blocking(request)
                        .map_err(super::FetchFailure::Network),
                )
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
                    .send(BrokerRequest::Scheduled(
                        id, request, start_by, None, image, None,
                    ))
                    .inspect_err(|_| self.events.withdraw(id))
            })
            .ok_or(SendFailed(id))?
            .map(|()| id)
            .map_err(|_| SendFailed(id))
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
                matches!(sub.try_recv(),Ok(FetchEvent::Response(key,Err(e))) if key==id && e == crate::broker::FetchFailure::Retired)
            );
        }
        drop(paused);
    }
}

#[cfg(test)]
mod registration_tests;
