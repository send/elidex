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

#[derive(Debug, Default)]
pub(super) enum Flight {
    #[default]
    Starting,
    Running {
        start: u64,
        revision: u64,
    },
    Expired,
    Delivering,
}

impl Flight {
    pub(super) fn running(&self) -> bool {
        matches!(self, Self::Running { .. })
    }
}

impl Machine {
    pub(super) fn stop(&mut self) -> Option<u64> {
        self.flight
            .take()
            .and_then(|f| f.running().then_some(self.generation))
    }

    fn timer(&self) -> Option<Timer> {
        let Flight::Running { start, revision } = *self.flight.as_ref()? else {
            return None;
        };
        (self.timeout != 0).then(|| Timer {
            id: self.generation,
            revision,
            deadline: start.saturating_add(u64::from(self.timeout)),
        })
    }

    fn overdue(&self, clock: Clock) -> bool {
        self.timer().is_some_and(|timer| match clock.done {
            Some(done) => done > timer.deadline,
            None => clock.now >= timer.deadline,
        })
    }

    fn expire(&mut self) -> Step {
        self.flight = Some(Flight::Expired);
        Step::new(Action::Expire(self.generation), Next::End)
    }

    /// XHR §3.5.3. Check the previous deadline before overwriting the value.
    pub fn set_timeout(&mut self, value: u32, clock: Clock) -> Step {
        let elapsed = self.overdue(clock);
        self.timeout = value;
        if elapsed {
            return self.expire();
        }
        let Some(Flight::Running { revision, .. }) = &mut self.flight else {
            return Step::idle();
        };
        *revision = revision.wrapping_add(1);
        if clock.done.is_some() {
            self.flight = Some(Flight::Delivering);
            return Step::new(Action::Schedule(None), Next::End);
        }
        if self.overdue(clock) {
            return self.expire();
        }
        Step::new(Action::Schedule(self.timer()), Next::End)
    }

    pub fn fire_timer(&mut self, timer: Timer, clock: Clock) -> Step {
        if self.timer() == Some(timer) && self.overdue(clock) {
            self.expire()
        } else {
            Step::idle()
        }
    }

    /// XHR §3.5.6 handle errors. An expired deadline wins over cancellation.
    pub fn fail(&mut self, id: u64, clock: Clock, aborted: bool) -> Step {
        if id != self.generation || self.flight.is_none() {
            return Step::idle();
        }
        let why = if matches!(self.flight, Some(Flight::Expired)) || self.overdue(clock) {
            Failure::Timeout
        } else if aborted {
            Failure::Abort
        } else {
            Failure::Network
        };
        self.flight = None;
        self.clear_response();
        self.state = State::Done;
        Self::error_events(why, false)
    }

    pub(super) fn error_events(why: Failure, reset: bool) -> Step {
        Step::event(
            Event::ReadyStateChange,
            Next::Result(Event::Failed(why), Progress::default(), reset),
        )
    }

    /// Deliver a complete filtered response. The caller reports whether
    /// processBodyChunk passes the roughly 50 ms progress check.
    pub fn complete(
        &mut self,
        id: u64,
        done: u64,
        response: Response,
        bytes: Vec<u8>,
        report_chunk: bool,
    ) -> Step {
        if id != self.generation
            || self.state != State::Opened
            || !matches!(
                self.flight,
                Some(Flight::Running { .. } | Flight::Delivering | Flight::Expired)
            )
        {
            return Step::idle();
        }
        let clock = Clock {
            now: done,
            done: Some(done),
        };
        if matches!(self.flight, Some(Flight::Expired)) || self.overdue(clock) {
            return self.fail(id, clock, false);
        }
        self.flight = Some(Flight::Delivering);
        self.response = Some(response);
        self.state = State::HeadersReceived;
        Step::event(Event::ReadyStateChange, Next::Body(id, bytes, report_chunk))
    }

    fn current(&self, id: u64) -> bool {
        self.generation == id && matches!(self.flight, Some(Flight::Delivering))
    }

    fn total(&self) -> u64 {
        self.response.as_ref().and_then(|r| r.length).unwrap_or(0)
    }

    fn finish(&self, id: u64) -> Step {
        if !self.current(id) {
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

    /// Consume exactly one continuation after dispatch. End-of-body steps
    /// 7–11 do not retest the generation after the final progress event.
    pub fn resume(&mut self, continuation: Continuation, now: u64) -> Step {
        match continuation.0 {
            Next::Opened(id, true) if id == self.generation => {
                Step::event(Event::ReadyStateChange, Next::End)
            }
            Next::Start(id)
                if id == self.generation && matches!(self.flight, Some(Flight::Starting)) =>
            {
                let Some(request) = self.request.take() else {
                    return Step::idle();
                };
                self.flight = Some(Flight::Running {
                    start: now,
                    revision: 0,
                });
                Step::new(
                    Action::Start {
                        id,
                        request,
                        timer: self.timer(),
                    },
                    Next::End,
                )
            }
            Next::Body(id, bytes, report) if self.current(id) => {
                self.received = bytes;
                if report && !self.received.is_empty() {
                    self.state = State::Loading;
                    Step::event(
                        Event::ReadyStateChange,
                        Next::ChunkProgress(id, self.total()),
                    )
                } else {
                    self.finish(id)
                }
            }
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
                self.flight = None;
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
            Next::End | Next::Opened(..) | Next::Start(_) | Next::Body(..) => Step::idle(),
        }
    }
}
