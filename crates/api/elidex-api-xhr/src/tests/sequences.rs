//! XHR §3.5.6. One chronological log includes host effects and synchronous
//! reentry. A paused event resumes only after its listener's effects.
use super::*;
use Event::{Failed, Load, LoadEnd, LoadStart, Progress as Tick, ReadyStateChange as Change};
use State::{Done, HeadersReceived as Headers, Loading, Opened, Unsent};

#[derive(Debug, PartialEq)]
enum Entry {
    Notify(Event, State, u64, u64),
    Start(u64, String, String, Option<u64>),
    Stop(u64),
    Read(u64),
    Schedule(Vec<(u64, u64)>),
    Terminate(u64),
    Capacity,
}
use Entry::{Capacity, Notify, Read, Schedule, Start, Stop, Terminate};

const A: u64 = 1;
const B: u64 = 2;
const C: u64 = 3;
const OPEN: Entry = Notify(Change, Opened, 0, 0);
const BEGIN: Entry = Notify(LoadStart, Opened, 0, 0);
const HEADERS: Entry = Notify(Change, Headers, 0, 0);
const LOADING: Entry = Notify(Change, Loading, 0, 0);
const DONE: Entry = Notify(Change, Done, 0, 0);
const END: Entry = Notify(LoadEnd, Done, 0, 0);

#[derive(Default)]
struct Trace {
    x: Machine,
    at: u64,
    log: Vec<Entry>,
}

impl Trace {
    fn record(&mut self, step: Step, pause: Option<Event>) -> Option<Continuation> {
        let mut next = step;
        while let Some((action, c)) = next.take() {
            let entry = match action {
                Action::Dispatch(event, p) => Notify(event, self.x.state(), p.loaded, p.total),
                Action::DispatchUpload(..) => panic!("no upload listeners in this sequence"),
                Action::Start { id, request } => Start(
                    id,
                    request.method,
                    request.url.path().to_owned(),
                    self.x.submitted(id, self.at).map(|t| t.deadline),
                ),
                Action::Stop(id) => Stop(id),
                Action::ReadBody(id) => Read(id),
                Action::Terminate(id) => Terminate(id),
                Action::Capacity => Capacity,
                Action::Reschedule => {
                    Schedule(self.x.timers().map(|t| (t.id, t.deadline)).collect())
                }
            };
            let paused = matches!(entry,Notify(e,..) if Some(e)==pause);
            self.log.push(entry);
            if paused {
                return Some(c);
            }
            next = self.x.resume(c);
        }
        None
    }

    fn run(&mut self, step: Step) {
        assert!(self.record(step, None).is_none());
    }
    fn resume(&mut self, c: Continuation) {
        let step = self.x.resume(c);
        self.run(step);
    }
    fn begin(&mut self, path: &str, method: &str) -> Step {
        let step = self
            .x
            .open(
                Global::ActiveWindow,
                method,
                || Some(url().join(path).unwrap()),
                Open::TwoArguments,
            )
            .unwrap();
        self.run(step);
        self.x.send::<Error>(|| Ok(None)).unwrap()
    }
    fn go(&mut self, path: &str) {
        let step = self.begin(path, "GET");
        self.run(step);
    }
    fn timeout(&mut self, value: u32) {
        let step = self.x.set_timeout(value);
        self.run(step);
    }
    fn fire(&mut self, token: Timer) {
        assert!(self.at >= token.deadline);
        let step = self.x.fire_timer(token);
        self.run(step);
    }
    fn receive(&mut self, id: u64, null: bool, status: u16) -> Step {
        let mut reply = response(Some(1));
        reply.status = status;
        self.x.receive(id, reply, null)
    }
    fn headers(&mut self, id: u64) {
        let step = self.receive(id, false, 200);
        self.run(step);
    }
    fn chunk(&mut self, id: u64) {
        let step = self.x.chunk(id, vec![1], self.at);
        self.run(step);
    }
    fn close(&mut self, id: u64) {
        let step = self.x.end_body(id);
        self.run(step);
    }
    fn done(&mut self, id: u64) {
        self.x.fetch_done(id);
        assert!(self.x.timers().all(|t| t.id != id));
    }
    fn single() -> Self {
        let mut trace = Self {
            at: 10,
            ..Self::default()
        };
        trace.go("/a");
        trace
    }
    fn pair(method: &str, timeout: u32, outer_at: u64) -> Self {
        let mut trace = Self {
            at: 10,
            ..Self::default()
        };
        trace.timeout(timeout);
        let start = trace.begin("/a", method);
        let outer = trace.record(start, Some(LoadStart)).unwrap();
        trace.go("/b");
        trace.at = outer_at;
        trace.resume(outer);
        trace
    }
}

fn get(id: u64, path: &str, deadline: Option<u64>) -> Entry {
    Start(id, "GET".into(), path.into(), deadline)
}
fn single() -> Vec<Entry> {
    vec![OPEN, BEGIN, get(A, "/a", None)]
}
fn pair(method: &str, timeout: u64, outer_at: u64) -> Vec<Entry> {
    vec![
        OPEN,
        BEGIN,
        BEGIN,
        get(B, "/b", (timeout != 0).then_some(10 + timeout)),
        Start(
            A,
            method.into(),
            "/a".into(),
            (timeout != 0).then_some(outer_at + timeout),
        ),
    ]
}
fn finish(state: State, loaded: u64) -> [Entry; 4] {
    [
        Notify(Tick, state, loaded, 1),
        DONE,
        Notify(Load, Done, loaded, 1),
        Notify(LoadEnd, Done, loaded, 1),
    ]
}
fn failed(reason: Failure) -> [Entry; 3] {
    [DONE, Notify(Failed(reason), Done, 0, 0), END]
}

#[test]
fn abort_during_loading() {
    let mut trace = Trace::single();
    trace.headers(A);
    trace.at = 60;
    let step = trace.x.chunk(A, vec![1], 60);
    let c = trace.record(step, Some(Change)).unwrap();
    let abort = trace.x.abort();
    trace.run(abort);
    trace.resume(c);
    let mut expected = single();
    expected.extend([HEADERS, Read(A), LOADING, Stop(A)]);
    expected.extend(failed(Failure::Abort));
    expected.push(Notify(Tick, Unsent, 1, 1));
    assert_eq!(trace.log, expected);
}

#[test]
fn reopen_on_final_progress_then_abort_on_load() {
    let mut trace = Trace::single();
    let step = trace.x.receive(A, response(Some(0)), false);
    trace.run(step);
    let close = trace.x.end_body(A);
    let c = trace.record(close, Some(Tick)).unwrap();
    trace.go("/slow");
    let step = trace.x.resume(c);
    let load = trace.record(step, Some(Load)).unwrap();
    let abort = trace.x.abort();
    trace.run(abort);
    trace.resume(load);
    let mut expected = single();
    expected.extend([
        HEADERS,
        Read(A),
        Notify(Tick, Headers, 0, 0),
        Stop(A),
        OPEN,
        BEGIN,
        get(B, "/slow", None),
        DONE,
        Notify(Load, Done, 0, 0),
        Stop(B),
        Notify(LoadEnd, Unsent, 0, 0),
    ]);
    assert_eq!(trace.log, expected);
}

#[test]
fn nested_sends_complete_in_either_order() {
    for order in [[A, B], [B, A]] {
        for interleaved in [false, true] {
            let mut trace = Trace::pair("GET", 0, 12);
            let mut expected = pair("GET", 0, 12);
            trace.at = 70;
            if interleaved {
                for id in order {
                    trace.headers(id);
                    expected.extend([HEADERS, Read(id)]);
                }
            }
            for (index, id) in order.into_iter().enumerate() {
                if !interleaved {
                    trace.headers(id);
                    expected.extend([HEADERS, Read(id)]);
                }
                trace.chunk(id);
                let n = index as u64 + 1;
                expected.extend([LOADING, Notify(Tick, Loading, n, 1)]);
                if !interleaved {
                    trace.done(id);
                    trace.close(id);
                    expected.extend(finish(Loading, n));
                }
            }
            if interleaved {
                for (id, state) in [(order[0], Loading), (order[1], Done)] {
                    trace.done(id);
                    trace.close(id);
                    expected.extend(finish(state, 2));
                }
            }
            assert_eq!(trace.log, expected);
        }
    }
}

#[test]
fn shorten_while_receiving_headers() {
    for done_first in [true, false] {
        let mut trace = Trace::single();
        trace.at = 20;
        let step = trace.receive(A, false, 200);
        let c = trace.record(step, Some(Change)).unwrap();
        trace.timeout(1);
        trace.resume(c);
        let token = timer(&trace.x, A);
        if done_first {
            trace.done(A);
        }
        trace.fire(token);
        let error = trace.x.body_error(A);
        trace.run(error);
        let mut expected = single();
        expected.extend([HEADERS, Schedule(vec![(A, 11)]), Read(A)]);
        if !done_first {
            expected.push(Terminate(A));
        }
        expected.extend(failed(if done_first {
            Failure::Network
        } else {
            Failure::Timeout
        }));
        assert_eq!(trace.log, expected);
    }
}

#[test]
fn header_budget_counts_the_name_and_original_bytes() {
    let mut trace = Trace::default();
    let step = open(&mut trace.x, "GET");
    trace.run(step);
    assert_eq!(
        trace.x.set_request_header("X", &[255], 1, 1),
        Err(Error::Capacity)
    );
    assert!(trace.x.request.as_ref().unwrap().headers.is_empty());
    assert_eq!(trace.x.header_bytes, 0);
    trace.x.set_request_header("X", &[255], 2, 1).unwrap();
    assert_eq!(
        trace.x.request.as_ref().unwrap().headers,
        [("X".into(), vec![255])]
    );
    assert_eq!(trace.log, [OPEN]);
}

#[test]
fn expired_source_cannot_fire_again_or_lose_its_response() {
    for restart in [true, false] {
        let mut trace = Trace::pair("GET", 100, 12);
        trace.at = 110;
        let token = timer(&trace.x, B);
        trace.fire(token);
        assert_eq!(trace.x.timers().collect::<Vec<_>>(), [timer(&trace.x, A)]);
        let step = trace.x.fail(A, false);
        let c = trace.record(step, Some(Failed(Failure::Timeout))).unwrap();
        let mut expected = pair("GET", 100, 12);
        expected.extend([
            Terminate(A),
            DONE,
            Notify(Failed(Failure::Timeout), Done, 0, 0),
        ]);
        if restart {
            trace.go("/c");
            trace.timeout(0);
            expected.extend([
                Stop(A),
                OPEN,
                BEGIN,
                get(C, "/c", Some(210)),
                Schedule(vec![]),
                Notify(LoadEnd, Opened, 0, 0),
            ]);
        } else {
            expected.push(END);
        }
        trace.resume(c);
        trace.at = 111;
        trace.fire(token);
        if !restart {
            trace.headers(B);
            trace.chunk(B);
            trace.close(B);
            assert_eq!(trace.x.response().unwrap().status, 200);
            expected.extend([HEADERS, Read(B), LOADING, Notify(Tick, Loading, 1, 1)]);
            expected.extend(finish(Loading, 1));
        }
        trace.done(B);
        assert_eq!(trace.log, expected);
    }
}

#[test]
fn leaving_the_response_callback_keeps_the_wait_alive() {
    let mut trace = Trace::pair("GET", 0, 12);
    trace.at = 20;
    let step = trace.receive(B, false, 200);
    let c = trace.record(step, Some(Change)).unwrap();
    trace.go("/c");
    trace.timeout(1);
    trace.resume(c);
    trace.fire(timer(&trace.x, B));
    let mut expected = pair("GET", 0, 12);
    expected.extend([
        HEADERS,
        Stop(A),
        OPEN,
        BEGIN,
        get(C, "/c", None),
        Schedule(vec![(B, 11), (C, 21)]),
        Terminate(C),
    ]);
    assert_eq!(trace.log, expected);
}

#[test]
fn only_timeout_would_resend_after_a_delayed_timer() {
    for success in [false, true] {
        let method = if success { "HEAD" } else { "GET" };
        let mut trace = Trace::pair(method, 10, 12);
        trace.at = if success { 21 } else { 23 };
        let mut expected = pair(method, 10, 12);
        let step = if success {
            expected.push(HEADERS);
            expected.extend(finish(Headers, 0));
            trace.receive(A, true, 200)
        } else {
            expected.extend(failed(Failure::Network));
            trace.x.fail(A, false)
        };
        if let Some(c) = trace.record(step, Some(Failed(Failure::Timeout))) {
            trace.go("/c");
            trace.resume(c);
        }
        trace.fire(timer(&trace.x, B));
        expected.push(Terminate(A));
        assert_eq!(trace.log, expected);
    }
}

#[test]
fn deadline_delivered_after_the_outer_start() {
    let mut trace = Trace::pair("GET", 10, 31);
    trace.fire(timer(&trace.x, B));
    let mut expected = pair("GET", 10, 31);
    expected.push(Terminate(A));
    assert_eq!(trace.log, expected);
}

#[test]
fn another_response_between_done_and_close() {
    let mut trace = Trace::pair("GET", 0, 12);
    trace.headers(B);
    trace.chunk(B);
    trace.done(B);
    let step = trace.receive(A, false, 201);
    trace.run(step);
    trace.close(B);
    let mut expected = pair("GET", 0, 12);
    expected.extend([HEADERS, Read(B), HEADERS, Read(A)]);
    expected.extend(finish(Headers, 1));
    assert_eq!(trace.log, expected);
    assert_eq!(trace.x.response().unwrap().status, 201);
}

#[test]
fn close_after_progress_listener_starts_a_third_send() {
    let mut trace = Trace::pair("GET", 0, 12);
    trace.headers(B);
    trace.at = 60;
    let step = trace.x.chunk(B, vec![1], 60);
    let c = trace.record(step, Some(Tick)).unwrap();
    trace.go("/c");
    trace.resume(c);
    trace.close(B);
    let mut expected = pair("GET", 0, 12);
    expected.extend([
        HEADERS,
        Read(B),
        LOADING,
        Notify(Tick, Loading, 1, 1),
        Stop(A),
        OPEN,
        BEGIN,
        get(C, "/c", None),
    ]);
    expected.extend(failed(Failure::Network));
    assert_eq!(trace.log, expected);
}

#[test]
fn head_completes_inline_while_the_other_response_is_pending() {
    for listener in [Change, Load] {
        let mut trace = Trace::pair("HEAD", 0, 12);
        trace.at = 22;
        let step = trace.receive(A, true, 200);
        let c = trace.record(step, Some(listener)).unwrap();
        trace.timeout(1);
        trace.resume(c);
        assert_eq!(trace.x.state(), Done);
        trace.fire(timer(&trace.x, A));
        let mut expected = pair("HEAD", 0, 12);
        expected.push(HEADERS);
        let index = expected.len() + if listener == Change { 0 } else { 3 };
        expected.extend(finish(Headers, 0));
        expected.insert(index, Schedule(vec![(B, 11), (A, 13)]));
        expected.push(Terminate(A));
        assert_eq!(trace.log, expected);
        assert_eq!(trace.x.response().unwrap().status, 200);
    }
}

#[test]
fn allocation_failure_keeps_open_atomic() {
    let mut trace = Trace::single();
    trace.x.reservation_override = Some(usize::MAX);
    assert_eq!(
        trace
            .x
            .open(
                Global::ActiveWindow,
                "CUSTOM",
                || Some(url()),
                Open::TwoArguments
            )
            .unwrap_err(),
        Error::Capacity
    );
    assert_eq!(trace.x.controller, Some(A));
    assert!(trace.x.active_for_gc());
    assert_eq!(trace.log, single());
}

#[test]
fn allocation_failures_report_capacity_before_network_error() {
    for during_body in [false, true] {
        let (trace, mut expected) = if during_body {
            let mut trace = Trace::single();
            trace.headers(A);
            trace.chunk(A);
            trace.x.reservation_override = Some(usize::MAX);
            trace.chunk(A);
            assert_eq!(trace.x.received(), [1]);
            let mut expected = single();
            expected.extend([HEADERS, Read(A)]);
            (trace, expected)
        } else {
            let mut trace = Trace::default();
            let step = trace.begin("/a", "GET");
            trace.x.reservation_override = Some(usize::MAX);
            trace.run(step);
            (trace, vec![OPEN, BEGIN])
        };
        expected.push(Capacity);
        expected.extend(failed(Failure::Network));
        assert_eq!(trace.log, expected);
        assert!(trace.x.response().is_none());
    }
}
