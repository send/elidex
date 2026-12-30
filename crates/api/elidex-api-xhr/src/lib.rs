//! Engine-independent asynchronous XMLHttpRequest (XHR §3.4–3.5).
//! Run one action, drop all borrows during dispatch, then resume its owned
//! continuation on the same machine. Retire a realm by dropping its machine
//! and continuations after cancelling the active transfer.

mod request;
mod response;
pub use response::ResponseValue;
mod transfer;
mod upload;
pub use request::Body;
pub use request::{Global, Headers, Open, Request};
use transfer::Flight;
pub use transfer::Timer;
pub use upload::{UploadInput, UploadNext};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum State {
    #[default]
    Unsent,
    Opened,
    HeadersReceived,
    Loading,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidState,
    Syntax,
    Security,
    InvalidAccess,
    /// InvalidAccessError with "Synchronous XMLHttpRequest is not supported."
    SynchronousUnsupported,
    Capacity,
}

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub reason: Vec<u8>,
    pub url: Url,
    pub headers: Headers,
    /// Already extracted by Fetch, independent of decoded body size.
    pub length: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Network,
    Abort,
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    ReadyStateChange,
    LoadStart,
    Progress,
    Load,
    Failed(Failure),
    LoadEnd,
}

/// XHR §5.1. Only positive totals are computable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub loaded: u64,
    pub total: u64,
}

impl Progress {
    #[must_use]
    pub fn length_computable(self) -> bool {
        self.total > 0
    }
}

#[derive(Debug)]
pub enum Action {
    Dispatch(Event, Progress),
    DispatchUpload(Event, Progress),
    Start {
        id: u64,
        request: Request,
    },
    /// Cancel any timer together with its controller.
    Stop(u64),
    /// Begin delivering separate chunk and close/error tasks (Fetch §2.2.4).
    ReadBody(u64),
    /// Allocation failed. Report capacity and resume to process the error.
    Capacity,
    /// Replace all reservations, including disarming them.
    Reschedule,
    /// Terminate without synthesizing a failure. Fetch owns subsequent tasks.
    Terminate(u64),
}

#[derive(Debug)]
pub struct Continuation(Next);

#[derive(Debug)]
enum Next {
    End,
    Opened(bool),
    UploadStart(u64, Request),
    Start(u64, Request),
    UploadError(Failure, bool),
    UploadErrorEnd(Failure, bool),
    UploadLoad(Progress),
    UploadEnd(Progress),
    Body(u64, bool),
    CapacityFailure,
    StartFailed,
    ChunkProgress(u64),
    Done(Progress),
    Result(Event, Progress, bool),
    LoadEnd(Progress, bool),
    AbortEvents,
    Reset,
}

#[must_use]
#[derive(Debug, Default)]
pub struct Step(Option<(Action, Continuation)>);

impl Step {
    fn new(action: Action, next: Next) -> Self {
        Self(Some((action, Continuation(next))))
    }
    fn event(event: Event, next: Next) -> Self {
        Self::new(Action::Dispatch(event, Progress::default()), next)
    }
    fn idle() -> Self {
        Self(None)
    }
    #[must_use]
    pub fn take(self) -> Option<(Action, Continuation)> {
        self.0
    }
}

#[derive(Debug)]
struct CurrentResponse {
    metadata: Response,
    null_body: bool,
}

#[derive(Debug, Default)]
pub struct Machine {
    state: State,
    generation: u64,
    request: Option<Request>,
    header_bytes: usize,
    header_index: std::collections::HashMap<String, usize>,
    credentials: bool,
    timeout: u32,
    controller: Option<u64>,
    sending: bool,
    upload: upload::UploadFlags,
    timed_out: bool,
    flights: Vec<Flight>,
    response: Option<CurrentResponse>,
    response_type: &'static str,
    override_mime: Option<elidex_plugin::MimeType>,
    received: Vec<u8>,
    // Tests inject usize::MAX to exercise actual try_reserve failures.
    #[cfg(test)]
    reservation_override: Option<usize>,
}

impl Machine {
    /// XHR §3.5.6 request error steps 1–3.
    fn request_error(&mut self) {
        self.state = State::Done;
        self.sending = false;
        self.clear_response();
    }

    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }
    /// XHR §3.2. The binding also checks for the specified listeners.
    #[must_use]
    pub fn active_for_gc(&self) -> bool {
        match self.state {
            State::Opened => self.sending,
            State::HeadersReceived | State::Loading => true,
            State::Unsent | State::Done => false,
        }
    }
    #[must_use]
    pub fn timeout(&self) -> u32 {
        self.timeout
    }
    #[must_use]
    pub fn with_credentials(&self) -> bool {
        self.credentials
    }
    #[must_use]
    pub fn response(&self) -> Option<&Response> {
        self.response.as_ref().map(|current| &current.metadata)
    }
    #[must_use]
    pub fn received(&self) -> &[u8] {
        &self.received
    }

    /// XHR §3.5.4.
    pub fn set_with_credentials(&mut self, value: bool) -> Result<(), Error> {
        if !matches!(self.state, State::Unsent | State::Opened) || self.sending {
            return Err(Error::InvalidState);
        }
        self.credentials = value;
        Ok(())
    }

    fn editable(&mut self) -> Result<&mut Request, Error> {
        if self.state != State::Opened || self.sending {
            return Err(Error::InvalidState);
        }
        self.request.as_mut().ok_or(Error::InvalidState)
    }

    /// XHR §3.5.6 steps 1–11. The binding extracts a body only when requested.
    pub fn send<E: From<Error>>(
        &mut self,
        extract: impl FnOnce() -> Result<Option<Vec<u8>>, E>,
    ) -> Result<Step, E> {
        self.send_body(|| {
            extract().map(|body| {
                body.map(|bytes| Body {
                    bytes,
                    content_type: None,
                    text: false,
                })
            })
        })
    }

    /// XHR §3.5.6 steps 1–4 precede loadstart and any reentrancy.
    pub fn send_body<E: From<Error>>(
        &mut self,
        extract: impl FnOnce() -> Result<Option<Body>, E>,
    ) -> Result<Step, E> {
        self.send_with_upload(|| extract().map(|body| body.map(|body| (body, false))))
    }

    /// XHR §3.5.6 steps 3–6. Sample upload listeners after extracting a non-null body.
    pub fn send_with_upload<E: From<Error>>(
        &mut self,
        extract: impl FnOnce() -> Result<Option<(Body, bool)>, E>,
    ) -> Result<Step, E> {
        let credentials = self.credentials;
        let request = self.editable()?;
        if !matches!(request.method.as_str(), "GET" | "HEAD") {
            if let Some((body, listening)) = extract()? {
                request.use_cors_preflight = listening;
                request.apply_body(body);
            }
        }
        request.with_credentials = credentials;
        // XHR §3.5.6 step 6 fixes req before loadstart can reenter.
        let request = self.request.take().ok_or(Error::InvalidState)?;
        self.upload.listener = request.use_cors_preflight;
        self.upload.complete = request.body.is_none();
        self.header_index.clear();
        self.timed_out = false;
        self.sending = true;
        Ok(Step::event(
            Event::LoadStart,
            Next::UploadStart(self.generation, request),
        ))
    }

    /// XHR §3.5.7. The final DONE check follows the synchronous error events.
    pub fn abort(&mut self) -> Step {
        let stop = self.stop();
        if self.sending || matches!(self.state, State::HeadersReceived | State::Loading) {
            self.request_error();
            if let Some(id) = stop {
                return Step::new(Action::Stop(id), Next::AbortEvents);
            }
            return Self::error_events(Failure::Abort, true);
        }
        self.reset_done();
        stop.map_or_else(Step::idle, |id| Step::new(Action::Stop(id), Next::End))
    }

    fn reset_done(&mut self) {
        if self.state == State::Done {
            self.state = State::Unsent;
            self.clear_response();
        }
    }

    fn clear_response(&mut self) {
        // XHR request error steps replace the response, but a pending
        // processBodyChunk still reads the received bytes until open().
        self.response = None;
    }

    /// Tear down without dispatching script.
    pub fn retire(self) -> impl Iterator<Item = u64> {
        self.flights.into_iter().map(|flight| flight.id)
    }
}

#[cfg(test)]
mod tests;
