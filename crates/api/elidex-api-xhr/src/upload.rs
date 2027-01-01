//! XHR §3.5.6 steps 11.7–8. A nested network visit can supply the next
//! input while the host is still dispatching events from the current one.
use crate::{Action, Event, Machine, Next, Progress, Step};

#[derive(Clone, Copy, Debug)]
pub struct UploadInput {
    pub sent: u64,
    pub complete: bool,
    pub now: u64,
}

#[derive(Debug)]
pub enum UploadNext {
    Progress(UploadInput),
    Response,
    Idle,
}

#[derive(Debug, Default)]
pub(super) struct UploadFlags {
    pub(super) listener: bool,
    pub(super) complete: bool,
}

#[derive(Debug, Default)]
pub(super) struct Upload {
    position: Progress,
    pub(super) last: u64,
    ended: bool,
    busy: bool,
    pending: Option<UploadInput>,
    response: bool,
}

impl Upload {
    pub(super) fn new(body: Option<&[u8]>) -> Self {
        Self {
            position: Progress {
                loaded: 0,
                total: body.map_or(0, |bytes| bytes.len() as u64),
            },
            ..Self::default()
        }
    }
}

impl Machine {
    fn upload_mut(&mut self, id: u64) -> Option<&mut Upload> {
        self.flights
            .iter_mut()
            .find(|f| f.id == id)
            .map(|f| &mut f.upload)
    }

    /// Return None for a retired, finished or already dispatching send.
    /// For Some, the host must call finish_upload_input after both stages.
    pub fn begin_upload(&mut self, id: u64, input: UploadInput) -> Option<Step> {
        let listening = self.upload.listener;
        let u = self.upload_mut(id)?;
        if u.ended {
            return None;
        }
        if u.busy {
            // The transport supplies monotonically increasing cumulative positions.
            u.pending = Some(input);
            return None;
        }
        u.busy = true;
        if input.sent > u.position.loaded {
            u.position.loaded = input.sent;
            let previous = std::mem::replace(&mut u.last, input.now);
            if listening && input.now.saturating_sub(previous) >= 50 {
                return Some(Step::new(
                    Action::DispatchUpload(Event::Progress, u.position),
                    Next::End,
                ));
            }
        }
        Some(Step::idle())
    }

    /// Step 11.8, after the host revalidates the route following step 11.7.
    pub fn end_upload(&mut self, id: u64) -> Step {
        let Some(u) = self.upload_mut(id).filter(|u| u.busy && !u.ended) else {
            return Step::idle();
        };
        u.ended = true;
        let p = u.position;
        self.upload.complete = true;
        if self.upload.listener {
            Step::new(
                Action::DispatchUpload(Event::Progress, p),
                Next::UploadLoad(p),
            )
        } else {
            Step::idle()
        }
    }

    /// The host retains the actual response, including a network error.
    #[must_use]
    pub fn defer_response(&mut self, id: u64) -> bool {
        let Some(u) = self.upload_mut(id).filter(|u| u.busy) else {
            return false;
        };
        u.response = true;
        true
    }

    #[must_use]
    pub fn finish_upload_input(&mut self, id: u64, accept_progress: bool) -> UploadNext {
        let Some(u) = self.upload_mut(id) else {
            return UploadNext::Idle;
        };
        u.busy = false;
        if let Some(input) = u.pending.take().filter(|_| accept_progress && !u.ended) {
            UploadNext::Progress(input)
        } else if std::mem::take(&mut u.response) {
            UploadNext::Response
        } else {
            UploadNext::Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Body, Error, Failure, Global, Open};

    fn start(bytes: &[u8]) -> (Machine, u64) {
        let mut m = Machine::default();
        let _ = m
            .open(
                Global::ActiveWindow,
                "POST",
                || Some("https://example.org/".parse().unwrap()),
                Open::TwoArguments,
            )
            .unwrap();
        let step = m
            .send_with_upload::<Error>(|| {
                Ok(Some((
                    Body {
                        bytes: bytes.to_vec(),
                        content_type: None,
                        text: false,
                    },
                    true,
                )))
            })
            .unwrap();
        let (Action::Dispatch(Event::LoadStart, _), c) = step.take().unwrap() else {
            panic!()
        };
        let (Action::DispatchUpload(Event::LoadStart, p), c) = m.resume(c).take().unwrap() else {
            panic!()
        };
        assert_eq!(p.total, bytes.len() as u64);
        let (Action::Start { id, request }, _) = m.resume(c).take().unwrap() else {
            panic!()
        };
        assert!(request.use_cors_preflight);
        m.submitted(id, 700);
        (m, id)
    }

    #[test]
    fn upload_clock_counts_each_positive_increment() {
        let (mut m, id) = start(b"abc");
        for (now, sent) in [(49, 1), (51, 2), (90, 2), (101, 3)] {
            let step = m
                .begin_upload(
                    id,
                    UploadInput {
                        sent,
                        now: 700 + now,
                        complete: sent == 3,
                    },
                )
                .unwrap();
            assert_eq!(step.take().is_some(), now == 101);
            if sent == 3 {
                assert!(m.defer_response(id));
                finish_sequence(&mut m, id, 3);
            } else {
                assert!(matches!(m.finish_upload_input(id, true), UploadNext::Idle));
            }
        }
        let (_, c) = m.fail(id, false).take().unwrap();
        assert!(matches!(
            m.resume(c).take(),
            Some((Action::Dispatch(Event::Failed(Failure::Network), _), _))
        ));
    }

    fn finish_sequence(m: &mut Machine, id: u64, bytes: u64) {
        let mut step = m.end_upload(id);
        for expected in [Event::Progress, Event::Load, Event::LoadEnd] {
            let (Action::DispatchUpload(event, p), c) = step.take().unwrap() else {
                panic!()
            };
            assert_eq!((event, p.loaded, p.total), (expected, bytes, bytes));
            step = m.resume(c);
        }
        assert!(step.take().is_none());
        assert!(matches!(
            m.finish_upload_input(id, true),
            UploadNext::Response
        ));
        assert!(!m.defer_response(id));
    }

    #[test]
    fn pending_empty_end_precedes_response() {
        let (mut m, id) = start(b"");
        let input = UploadInput {
            sent: 0,
            complete: true,
            now: 701,
        };
        assert!(m.begin_upload(id, input).unwrap().take().is_none());
        assert!(m.defer_response(id));
        finish_sequence(&mut m, id, 0);
    }

    fn pending_end_and_response() -> (Machine, u64) {
        let (mut m, id) = start(b"ab");
        let input = UploadInput {
            sent: 1,
            complete: false,
            now: 750,
        };
        let (Action::DispatchUpload(Event::Progress, p), c) =
            m.begin_upload(id, input).unwrap().take().unwrap()
        else {
            panic!()
        };
        assert_eq!(p.loaded, 1);
        let last = UploadInput {
            sent: 2,
            complete: true,
            now: 751,
        };
        assert!(m.begin_upload(id, last).is_none());
        assert!(m.defer_response(id));
        assert!(m.resume(c).take().is_none());
        (m, id)
    }

    #[test]
    fn rejecting_pending_progress_still_delivers_the_response_once() {
        let (mut m, id) = pending_end_and_response();
        assert!(matches!(
            m.finish_upload_input(id, false),
            UploadNext::Response
        ));
        assert!(matches!(m.finish_upload_input(id, false), UploadNext::Idle));
    }

    #[test]
    fn nested_end_and_response_wait_for_first_progress() {
        let (mut m, id) = pending_end_and_response();
        let UploadNext::Progress(next) = m.finish_upload_input(id, true) else {
            panic!()
        };
        assert!(next.complete);
        assert!(m.begin_upload(id, next).unwrap().take().is_none());
        finish_sequence(&mut m, id, 2);
        assert!(matches!(m.finish_upload_input(id, true), UploadNext::Idle));
    }
}
