//! XHR §3.5.3 and §3.5.6. All times are monotonic milliseconds.
use crate::{Action, Continuation, Event, Failure, Machine, Next, Progress, Response, State, Step};

/// done is the Fetch finale task's flag-setting time, not transport completion.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    pub now: u64,
    pub done: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timer {
    id: u64,
    revision: u64,
    pub deadline: u64,
}

#[derive(Debug)]
pub(super) struct Flight {
    pub(super) id: u64,
    start: u64,
    revision: u64,
    phase: Phase,
    done: bool,
    consumed: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Phase {
    Pending,
    Reading,
    Finished,
    AwaitingDone,
    Expired,
}

impl Flight {
    fn timer(&self, timeout: u32) -> Option<Timer> {
        (timeout != 0 && !self.consumed && !self.done && self.phase != Phase::Expired).then(|| {
            Timer {
                id: self.id,
                revision: self.revision,
                deadline: self.start.saturating_add(u64::from(timeout)),
            }
        })
    }

    fn overdue(&self, timeout: u32, clock: Clock) -> bool {
        self.timer(timeout).is_some_and(|timer| match clock.done {
            Some(done) => done > timer.deadline,
            None => clock.now >= timer.deadline,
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
        let flight = self.flights.swap_remove(index);
        (!flight.done && flight.phase != Phase::Expired).then_some(id)
    }

    /// Replace all reservations after a timeout change.
    pub fn timers(&self) -> impl Iterator<Item = Timer> + '_ {
        self.flights.iter().filter_map(|f| f.timer(self.timeout))
    }

    // XHR §3.5.6 step 11.12.2 targets the object's current controller,
    // even if the elapsed deadline belongs to a different send.
    fn expire(&mut self) -> Option<u64> {
        self.timed_out = true;
        let i = self.index(self.controller?)?;
        let f = &mut self.flights[i];
        if f.phase == Phase::Expired || f.done {
            return None;
        }
        f.phase = Phase::Expired;
        Some(f.id)
    }

    // A deadline belongs to its source even when it terminates another
    // controller. Only a single expiry is possible per invocation of send.
    fn consume_due(&mut self, now: u64) -> bool {
        let mut elapsed = false;
        for f in &mut self.flights {
            if f.timer(self.timeout).is_some_and(|t| now >= t.deadline) {
                f.consumed = true;
                elapsed = true;
            }
        }
        elapsed
    }

    fn observe(&mut self, i: usize, clock: Clock) -> Option<u64> {
        let expired = self.flights[i].overdue(self.timeout, clock);
        let stop = if expired {
            self.flights[i].consumed = true;
            self.expire()
        } else {
            None
        };
        self.flights[i].done |= clock.done.is_some();
        stop
    }

    /// XHR §3.5.3. Report Fetch done through fetch_done before calling this.
    pub fn set_timeout(&mut self, value: u32, now: u64) -> Step {
        let had_timer = self.timers().next().is_some();
        let elapsed = self.consume_due(now);
        self.timeout = value;
        for f in &mut self.flights {
            f.revision = f.revision.wrapping_add(1);
        }
        if self.consume_due(now) || elapsed {
            if let Some(target) = self.expire() {
                return Step::new(Action::Expire(target), Next::End);
            }
        }
        if had_timer || self.timers().next().is_some() {
            Step::new(Action::Reschedule, Next::End)
        } else {
            Step::idle()
        }
    }

    pub fn fire_timer(&mut self, timer: Timer, now: u64) -> Step {
        if now >= timer.deadline && self.timers().any(|t| t == timer) && self.consume_due(now) {
            if let Some(target) = self.expire() {
                return Step::new(Action::Expire(target), Next::End);
            }
        }
        Step::idle()
    }

    fn end_processing(&mut self, i: usize) {
        if self.flights[i].done {
            self.flights.swap_remove(i);
        } else {
            self.flights[i].phase = Phase::Finished;
        }
    }

    /// XHR §3.5.6 handle errors. Consume each network error only once.
    pub fn fail(&mut self, id: u64, clock: Clock, aborted: bool) -> Step {
        let Some(i) = self.index(id) else {
            return Step::idle();
        };
        if let Some(target) = self.observe(i, clock) {
            return Step::new(Action::Expire(target), Next::Failed(id, aborted));
        }
        self.network_error(id, aborted)
    }

    fn network_error(&mut self, id: u64, aborted: bool) -> Step {
        let Some(i) = self.index(id) else {
            return Step::idle();
        };
        if self.flights[i].phase == Phase::Finished {
            return Step::idle();
        }
        if self.flights[i].phase == Phase::Expired {
            self.flights.swap_remove(i);
        } else {
            self.end_processing(i);
        }
        self.clear_response();
        if !self.sending {
            return Step::idle();
        }
        let why = if self.timed_out {
            Failure::Timeout
        } else if aborted {
            Failure::Abort
        } else {
            Failure::Network
        };
        self.sending = false;
        self.state = State::Done;
        Self::error_events(why, false)
    }

    pub(super) fn error_events(why: Failure, reset: bool) -> Step {
        Step::event(
            Event::ReadyStateChange,
            Next::Result(Event::Failed(why), Progress::default(), reset),
        )
    }

    /// XHR §3.5.6 step 11.9. A null body ends immediately after
    /// HEADERS_RECEIVED. Even an empty non-null body has a separate finale.
    pub fn receive(
        &mut self,
        id: u64,
        clock: Clock,
        response: Response,
        bytes: Option<Vec<u8>>,
        report_chunk: bool,
    ) -> Step {
        let Some(i) = self.index(id) else {
            return Step::idle();
        };
        if let Some(target) = self.observe(i, clock) {
            return Step::new(
                Action::Expire(target),
                Next::Incoming(id, response, bytes, report_chunk),
            );
        }
        self.incoming(id, response, bytes, report_chunk)
    }

    fn incoming(
        &mut self,
        id: u64,
        response: Response,
        bytes: Option<Vec<u8>>,
        report_chunk: bool,
    ) -> Step {
        let Some(i) = self.index(id) else {
            return Step::idle();
        };
        if self.flights[i].phase != Phase::Pending {
            return Step::idle();
        }
        self.response = Some(response);
        if self.timed_out && self.sending {
            return self.network_error(id, false);
        }
        self.flights[i].phase = Phase::Reading;
        self.state = State::HeadersReceived;
        Step::event(Event::ReadyStateChange, Next::Body(id, bytes, report_chunk))
    }

    /// Fetch finale 4.3.1 and 4.4. This input is distinct from response arrival.
    pub fn fetch_done(&mut self, id: u64, done: u64) -> Step {
        let Some(i) = self.index(id) else {
            return Step::idle();
        };
        if self.flights[i].done {
            return Step::idle();
        }
        let stop = self.observe(
            i,
            Clock {
                now: done,
                done: Some(done),
            },
        );
        let finish = self.flights[i].phase == Phase::AwaitingDone;
        if self.flights[i].phase == Phase::Finished {
            self.flights.swap_remove(i);
        }
        if let Some(target) = stop {
            return Step::new(
                Action::Expire(target),
                if finish { Next::Finish(id) } else { Next::End },
            );
        }
        if finish {
            self.finish(id)
        } else {
            Step::idle()
        }
    }

    fn total(&self) -> u64 {
        self.response.as_ref().and_then(|r| r.length).unwrap_or(0)
    }

    fn finish(&mut self, id: u64) -> Step {
        self.finish_response(id, false)
    }

    fn finish_response(&mut self, id: u64, null_body: bool) -> Step {
        let Some(i) = self.index(id) else {
            return Step::idle();
        };
        let f = &mut self.flights[i];
        if f.phase == Phase::Expired {
            return Step::idle();
        }
        if !f.done && !null_body {
            f.phase = Phase::AwaitingDone;
            return Step::idle();
        }
        if self.timed_out && self.sending {
            return self.network_error(id, false);
        }
        self.end_processing(i);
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

    fn chunk(&mut self, id: u64, bytes: Vec<u8>, total: u64, report: bool) -> Step {
        let Some(i) = self.index(id) else {
            return Step::idle();
        };
        if self.flights[i].phase != Phase::Reading {
            return Step::idle();
        }
        let nonempty = !bytes.is_empty();
        if self.received.is_empty() {
            self.received = bytes;
        } else {
            if self.received.try_reserve(bytes.len()).is_err() {
                return Step::new(Action::Capacity, Next::Failed(id, false));
            }
            self.received.extend(bytes);
        }
        if report && nonempty {
            if self.state == State::HeadersReceived {
                self.state = State::Loading;
            }
            Step::event(Event::ReadyStateChange, Next::ChunkProgress(id, total))
        } else {
            self.finish(id)
        }
    }

    /// Consume exactly one continuation after dispatch. End-of-body steps
    /// 7–11 do not retest the generation after the final progress event.
    pub fn resume(&mut self, continuation: Continuation, now: u64) -> Step {
        match continuation.0 {
            Next::Opened(id, true) if id == self.generation => {
                Step::event(Event::ReadyStateChange, Next::End)
            }
            // XHR §3.5.6 step 11.6 checks state and send only. A nested
            // send may already have started its own independent request.
            Next::Start(id, request) if self.state == State::Opened && self.sending => {
                let f = Flight {
                    id,
                    start: now,
                    revision: 0,
                    done: false,
                    consumed: false,
                    phase: Phase::Pending,
                };
                let timer = f.timer(self.timeout);
                if self.flights.try_reserve(1).is_err() {
                    self.sending = false;
                    self.clear_response();
                    self.state = State::Done;
                    return Step::new(Action::Capacity, Next::StartFailed);
                }
                self.controller = Some(id);
                self.flights.push(f);
                Step::new(Action::Start { id, request, timer }, Next::End)
            }
            Next::Incoming(id, response, bytes, report) => {
                self.incoming(id, response, bytes, report)
            }
            Next::Failed(id, aborted) => self.network_error(id, aborted),
            Next::StartFailed => Self::error_events(Failure::Network, false),
            Next::Body(id, bytes, report) => {
                let Some(i) = self.index(id) else {
                    return Step::idle();
                };
                if self.flights[i].phase != Phase::Reading {
                    return Step::idle();
                }
                if self.state != State::HeadersReceived {
                    self.end_processing(i);
                    return Step::idle();
                }
                if let Some(bytes) = bytes {
                    Step::new(
                        Action::QueueBody,
                        Next::Chunk(id, bytes, self.total(), report),
                    )
                } else {
                    self.finish_response(id, true)
                }
            }
            Next::Chunk(id, bytes, total, report) => self.chunk(id, bytes, total, report),
            Next::ChunkProgress(id, total) => {
                let progress = Progress {
                    loaded: self.received.len() as u64,
                    total,
                };
                Step::new(
                    Action::Dispatch(Event::Progress, progress),
                    Next::Finish(id),
                )
            }
            Next::Finish(id) => self.finish(id),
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
