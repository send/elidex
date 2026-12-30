//! XHR §3.5.3 and §3.5.6. All times are monotonic milliseconds.
use crate::{Action, Continuation, Event, Failure, Machine, Next, Progress, Response, State, Step};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timer {
    pub id: u64,
    revision: u64,
    pub deadline: u64,
}

#[derive(Debug)]
pub(super) struct Flight {
    pub(super) id: u64,
    start: Option<u64>,
    revision: u64,
    pub(super) upload: crate::upload::Upload,
    reader: Option<Reader>,
    done: bool,
    consumed: bool,
}

// Values captured by processBodyChunk (XHR §3.5.6 step 11.9).
#[derive(Debug)]
struct Reader {
    total: u64,
    last: u64,
}

impl Flight {
    fn timer(&self, timeout: u32) -> Option<Timer> {
        let start = self.start?;
        (timeout != 0 && !self.consumed && !self.done).then(|| Timer {
            id: self.id,
            revision: self.revision,
            deadline: start.saturating_add(u64::from(timeout)),
        })
    }
}

impl Machine {
    fn index(&self, id: u64) -> Option<usize> {
        self.flights.iter().position(|f| f.id == id)
    }

    // Elidex policy for open() and abort(): discard that fetch's late replies.
    // Fetch response handover step 5 can still deliver a cancellation error.
    // XHR §3.5.6 step 11.9.1 does not check which send it belongs to, so
    // applying it literally could terminate a subsequent send.
    pub(super) fn stop(&mut self) -> Option<u64> {
        let id = self.controller.take()?;
        let index = self.index(id)?;
        self.flights.swap_remove(index);
        Some(id)
    }

    /// Only the current send can be failed by loss of its transport.
    /// Older flights may still own independent Fetch completion tasks.
    #[must_use]
    pub fn active_controller(&self) -> Option<u64> {
        self.controller.filter(|_| self.sending)
    }

    /// Host bookkeeping after the last Fetch task, including done and
    /// any reader tasks. No XHR event or controller change is implied.
    pub fn release(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            self.flights.swap_remove(i);
        }
    }

    /// XHR §3.5.6 steps 11.10–12. The host reports the time after submission,
    /// before any response, reader or timer task can run.
    pub fn submitted(&mut self, id: u64, now: u64) -> Option<Timer> {
        let index = self.index(id)?;
        let flight = &mut self.flights[index];
        if flight.start.is_some() {
            return None;
        }
        flight.start = Some(now);
        flight.upload.last = now;
        flight.timer(self.timeout)
    }

    pub fn timers(&self) -> impl Iterator<Item = Timer> + '_ {
        self.flights.iter().filter_map(|f| f.timer(self.timeout))
    }

    /// XHR §3.5.3. The host replaces timers relative to each original
    /// start. Even an already elapsed deadline runs in a later task.
    pub fn set_timeout(&mut self, value: u32) -> Step {
        let had_timer = self.timers().next().is_some();
        self.timeout = value;
        for f in &mut self.flights {
            f.revision = f.revision.wrapping_add(1);
        }
        if had_timer || self.timers().next().is_some() {
            Step::new(Action::Reschedule, Next::End)
        } else {
            Step::idle()
        }
    }

    /// XHR §3.5.6 step 11.12. Elidex serializes the parallel wait as a
    /// timer task. Consume only its source, targeting the current controller.
    pub fn fire_timer(&mut self, timer: Timer) -> Step {
        let Some(source) = self
            .flights
            .iter_mut()
            .find(|f| f.timer(self.timeout) == Some(timer))
        else {
            return Step::idle();
        };
        source.consumed = true;
        self.timed_out = true;
        self.controller
            .map_or_else(Step::idle, |id| Step::new(Action::Terminate(id), Next::End))
    }

    /// Fetch response handover 4.3.1. Reader tasks are independent.
    pub fn fetch_done(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            self.flights[i].done = true;
        }
    }

    /// XHR §3.5.6 step 11.9.1–3, network error response.
    pub fn fail(&mut self, id: u64, aborted: bool) -> Step {
        if self.index(id).is_none() {
            return Step::idle();
        }
        self.clear_response();
        self.handle_errors(aborted).unwrap_or_else(Step::idle)
    }

    /// XHR §3.5.6 handle errors 1–4 and request error steps.
    fn handle_errors(&mut self, aborted: bool) -> Option<Step> {
        if !self.sending {
            return None;
        }
        let why = if self.timed_out {
            Failure::Timeout
        } else if aborted {
            Failure::Abort
        } else if self.response.is_none() {
            Failure::Network
        } else {
            return None;
        };
        self.request_error();
        Some(Self::error_events(why, false))
    }

    pub(super) fn error_events(why: Failure, reset: bool) -> Step {
        Step::event(Event::ReadyStateChange, Next::UploadError(why, reset))
    }

    /// XHR §3.5.6 steps 11.9.1–5. A null body ends in this same task.
    pub fn receive(&mut self, id: u64, response: Response, null_body: bool) -> Step {
        if self.index(id).is_none() {
            return Step::idle();
        }
        self.response = Some(crate::CurrentResponse {
            metadata: response,
            null_body,
        });
        if let Some(step) = self.handle_errors(false) {
            return step;
        }
        self.state = State::HeadersReceived;
        Step::event(Event::ReadyStateChange, Next::Body(id, null_body))
    }

    fn total(&self) -> u64 {
        self.response().and_then(|r| r.length).unwrap_or(0)
    }

    /// XHR §3.5.6 step 11.9.10. Only deliver after ReadBody.
    pub fn chunk(&mut self, id: u64, bytes: Vec<u8>, now: u64) -> Step {
        let amount = bytes.len();
        #[cfg(test)]
        let amount = self.reservation_override.unwrap_or(amount);
        let Some(reader) = self
            .flights
            .iter_mut()
            .find(|f| f.id == id)
            .and_then(|f| f.reader.as_mut())
        else {
            return Step::idle();
        };
        if self.received.is_empty() {
            self.received = bytes;
        } else {
            if self.received.try_reserve(amount).is_err() {
                return Step::new(Action::Capacity, Next::CapacityFailure);
            }
            self.received.extend(bytes);
        }
        // Elidex uses 50 ms, measured from fetch start for the first report.
        if now.saturating_sub(reader.last) < 50 {
            return Step::idle();
        }
        reader.last = now;
        if self.state == State::HeadersReceived {
            self.state = State::Loading;
        }
        Step::event(Event::ReadyStateChange, Next::ChunkProgress(reader.total))
    }

    /// XHR §3.5.6 step 11.9.12.
    pub fn body_error(&mut self, id: u64) -> Step {
        self.fail(id, false)
    }

    /// XHR §3.5.6 step 11.9.11 and handle response end-of-body 1–6.
    pub fn end_body(&mut self, id: u64) -> Step {
        if self.index(id).is_none() {
            return Step::idle();
        }
        if let Some(step) = self.handle_errors(false) {
            return step;
        }
        if self.response.is_none() {
            return Step::idle();
        }
        let progress = Progress {
            loaded: self.received.len() as u64,
            total: self.total(),
        };
        Step::new(
            Action::Dispatch(Event::Progress, progress),
            Next::Done(progress),
        )
    }

    // XHR §3.5.6 request error steps 6–8 read shared flags after readystatechange.
    fn upload_error(&mut self, why: Failure, reset: bool) -> Step {
        let incomplete = !std::mem::replace(&mut self.upload.complete, true);
        if incomplete && self.upload.listener {
            Step::new(
                Action::DispatchUpload(Event::Failed(why), Progress::default()),
                Next::UploadErrorEnd(why, reset),
            )
        } else {
            self.resume(Continuation(Next::Result(
                Event::Failed(why),
                Progress::default(),
                reset,
            )))
        }
    }

    /// Consume exactly one continuation after dispatch. End-of-body steps
    /// 7–11 do not retest the generation after the final progress event.
    pub fn resume(&mut self, continuation: Continuation) -> Step {
        match continuation.0 {
            Next::Opened(true) => Step::event(Event::ReadyStateChange, Next::End),
            Next::UploadStart(id, request) => {
                let total = request.body.as_ref().map_or(0, |body| body.len() as u64);
                let start = Next::Start(id, request);
                if self.upload.listener && !self.upload.complete {
                    Step::new(
                        Action::DispatchUpload(Event::LoadStart, Progress { loaded: 0, total }),
                        start,
                    )
                } else {
                    self.resume(Continuation(start))
                }
            }
            Next::UploadLoad(p) => {
                Step::new(Action::DispatchUpload(Event::Load, p), Next::UploadEnd(p))
            }
            Next::UploadEnd(p) => Step::new(Action::DispatchUpload(Event::LoadEnd, p), Next::End),
            Next::UploadError(why, reset) => self.upload_error(why, reset),
            Next::UploadErrorEnd(why, reset) => Step::new(
                Action::DispatchUpload(Event::LoadEnd, Progress::default()),
                Next::Result(Event::Failed(why), Progress::default(), reset),
            ),
            // XHR §3.5.6 step 11.6 checks state and send only. A nested
            // send may already have started its own independent request.
            Next::Start(id, request) if self.state == State::Opened && self.sending => {
                let f = Flight {
                    id,
                    start: None,
                    revision: 0,
                    done: false,
                    consumed: false,
                    upload: crate::upload::Upload::new(request.body.as_deref()),
                    reader: None,
                };
                let amount = 1;
                #[cfg(test)]
                let amount = self.reservation_override.unwrap_or(amount);
                if self.flights.try_reserve(amount).is_err() {
                    self.request_error();
                    return Step::new(Action::Capacity, Next::StartFailed);
                }
                self.controller = Some(id);
                self.flights.push(f);
                Step::new(Action::Start { id, request }, Next::End)
            }
            Next::CapacityFailure => {
                self.clear_response();
                self.handle_errors(false).unwrap_or_else(Step::idle)
            }
            Next::StartFailed => Self::error_events(Failure::Network, false),
            // XHR §3.5.6 steps 11.9.6–9 and 13.
            Next::Body(id, null_body) => {
                if self.state != State::HeadersReceived {
                    return Step::idle();
                }
                if null_body {
                    return self.end_body(id);
                }
                let Some(i) = self.index(id) else {
                    return Step::idle();
                };
                let Some(start) = self.flights[i].start else {
                    return Step::idle();
                };
                self.flights[i].reader = Some(Reader {
                    total: self.total(),
                    last: start,
                });
                Step::new(Action::ReadBody(id), Next::End)
            }
            Next::ChunkProgress(total) => {
                let progress = Progress {
                    loaded: self.received.len() as u64,
                    total,
                };
                Step::new(Action::Dispatch(Event::Progress, progress), Next::End)
            }
            Next::Done(progress) => {
                self.state = State::Done;
                self.sending = false;
                Step::event(
                    Event::ReadyStateChange,
                    Next::Result(Event::Load, progress, false),
                )
            }
            Next::Result(event, progress, reset) => Step::new(
                Action::Dispatch(event, progress),
                Next::LoadEnd(progress, reset),
            ),
            Next::LoadEnd(progress, reset) => Step::new(
                Action::Dispatch(Event::LoadEnd, progress),
                if reset { Next::Reset } else { Next::End },
            ),
            Next::Reset => {
                self.reset_done();
                Step::idle()
            }
            Next::AbortEvents => Self::error_events(Failure::Abort, true),
            Next::End | Next::Opened(..) | Next::Start(..) => Step::idle(),
        }
    }
}
