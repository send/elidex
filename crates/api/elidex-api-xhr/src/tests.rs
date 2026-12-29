use super::*;

fn url() -> Url {
    Url::parse("https://example.test/a").unwrap()
}

fn open(x: &mut Machine, method: &str) -> Step {
    x.open(
        Global::ActiveWindow,
        method,
        || Some(url()),
        Open::TwoArguments,
        true,
    )
    .unwrap()
}

fn start(x: &mut Machine) -> (u64, Request, Option<Timer>) {
    let (first, c) = x.send::<Error>(|| Ok(None)).unwrap().take().unwrap();
    assert!(matches!(first, Action::Dispatch(Event::LoadStart, p) if p==Progress::default()));
    assert_eq!(x.state(), State::Opened);
    let (Action::Start { id, request, timer }, end) = x.resume(c, 10).take().unwrap() else {
        panic!()
    };
    assert!(x.resume(end, 10).take().is_none());
    (id, request, timer)
}

fn response(length: Option<u64>) -> Response {
    Response {
        status: 404,
        reason: b"Not Found".to_vec(),
        headers: vec![("X".into(), vec![255])],
        url: url(),
        length,
    }
}

fn events(x: &mut Machine, step: Step) -> Vec<(Event, State, u64, u64)> {
    events_at(x, step, 10)
}

fn events_at(x: &mut Machine, mut step: Step, at: u64) -> Vec<(Event, State, u64, u64)> {
    let mut log = Vec::new();
    while let Some((action, c)) = step.take() {
        let Action::Dispatch(event, p) = action else {
            panic!("{action:?}")
        };
        assert_eq!(p.length_computable(), p.total != 0);
        log.push((event, x.state(), p.loaded, p.total));
        step = x.resume(c, at);
    }
    log
}

#[test]
fn open_order_and_rollback() {
    let mut x = Machine::default();
    assert_eq!(x.state(), State::Unsent);
    x.set_with_credentials(true).unwrap();
    let _ = x.set_timeout(30);
    let _ = open(&mut x, "GET");
    let (id, _, _) = start(&mut x);
    for (global, method, error) in [
        (Global::InactiveWindow, "bad method", Error::InvalidState),
        (Global::Worker, "", Error::Syntax),
        (Global::Worker, "trAcE", Error::Security),
    ] {
        assert_eq!(
            x.open(global, method, || panic!(), Open::TwoArguments, true)
                .unwrap_err(),
            error
        );
    }
    let sync = Open::Explicit {
        asynchronous: false,
        username: None,
        password: None,
    };
    for (global, error) in [
        (Global::ActiveWindow, Error::InvalidAccess),
        (Global::Worker, Error::SynchronousUnsupported),
    ] {
        assert_eq!(
            x.open(global, "GET", || None, sync, false).unwrap_err(),
            Error::Syntax
        );
        assert_eq!(
            x.open(global, "GET", || Some(url()), sync, false)
                .unwrap_err(),
            error
        );
    }
    let (Action::Stop(old), c) = open(&mut x, "patch").take().unwrap() else {
        panic!()
    };
    assert_eq!(old, id);
    assert!(x.resume(c, 11).take().is_none());
    let (new, r, timer) = start(&mut x);
    assert_ne!(new, id);
    assert!(r.with_credentials);
    assert_eq!(timer.unwrap().deadline, 40);
    assert_eq!(r.method, "patch");
    assert!(x.receive(id, response(None), false).take().is_none());
    assert_eq!(x.retire().collect::<Vec<_>>(), [new]);
}

#[test]
fn settings_parser_and_credentials() {
    for (global, query) in [
        (Global::ActiveWindow, "q=%E9"),
        (Global::Worker, "q=%C3%A9"),
    ] {
        let mut x = Machine::default();
        let options = Open::Explicit {
            asynchronous: true,
            username: Some("me"),
            password: Some("pw"),
        };
        let _ = x
            .open(
                global,
                "Egg",
                || url().join(&format!("/?{query}")).ok(),
                options,
                true,
            )
            .unwrap();
        let (_, r, _) = start(&mut x);
        assert_eq!(r.url.query(), Some(query));
        assert_eq!(r.url.username(), "me");
        assert_eq!(r.url.password(), Some("pw"));
        assert_eq!(r.method, "Egg");
    }
    for raw in ["", "https://example.test/a", "data:,ok"] {
        let mut x = Machine::default();
        let _ = x
            .open(
                Global::Worker,
                "get",
                || url().join(raw).ok(),
                Open::TwoArguments,
                true,
            )
            .unwrap();
        assert_eq!(start(&mut x).1.url, url().join(raw).unwrap());
    }
}

#[test]
fn byte_headers_and_atomic_limits() {
    let mut x = Machine::default();
    assert_eq!(
        x.set_request_header("", b"", 0, 0),
        Err(Error::InvalidState)
    );
    let _ = open(&mut x, "post");
    for name in ["Cookie", "sEc-x", "Proxy-x", "X-HTTP-Method-Override"] {
        x.set_request_header(name, b"GET, trace", 0, 0).unwrap();
    }
    for invalid in [b"a\nb", b"a\rb", b"a\0b"] {
        assert_eq!(x.set_request_header("x", invalid, 5, 1), Err(Error::Syntax));
    }
    x.set_request_header("X", b"\r\n\reservation\x80\xff ", 3, 1)
        .unwrap();
    assert_eq!(x.set_request_header("x", b"z", 5, 1), Err(Error::Capacity));
    assert_eq!(x.set_request_header("y", b"", 5, 1), Err(Error::Capacity));
    x.set_request_header("x", b"", 5, 1).unwrap();
    x.set_request_header("Z", b"", 6, 2).unwrap();
    x.set_request_header("z", b"", 8, 2).unwrap();
    let (_, r, _) = start(&mut x);
    assert_eq!(
        r.headers,
        vec![
            ("X".into(), b"\x80\xff, ".to_vec()),
            ("Z".into(), b", ".to_vec())
        ]
    );
    assert_eq!(
        x.set_request_header(" ", b"", 10, 3),
        Err(Error::InvalidState)
    );
    assert_eq!(x.set_with_credentials(true), Err(Error::InvalidState));
}

#[test]
fn body_extraction_and_loadstart_reentry() {
    for method in ["get", "head"] {
        let mut x = Machine::default();
        let _ = open(&mut x, method);
        let (_, c) = x.send::<Error>(|| panic!()).unwrap().take().unwrap();
        let _ = open(&mut x, "post");
        assert!(x.resume(c, 1).take().is_none());
        assert_eq!(
            x.send::<Error>(|| Err(Error::Capacity)).unwrap_err(),
            Error::Capacity
        );
        let (_, c) = x
            .send::<Error>(|| Ok(Some(vec![])))
            .unwrap()
            .take()
            .unwrap();
        let (Action::Start { request, .. }, _) = x.resume(c, 2).take().unwrap() else {
            panic!()
        };
        assert_eq!(request.body, Some(vec![]));
    }
}

fn failure(why: Failure) -> [(Event, State, u64, u64); 3] {
    [
        (Event::ReadyStateChange, State::Done, 0, 0),
        (Event::Failed(why), State::Done, 0, 0),
        (Event::LoadEnd, State::Done, 0, 0),
    ]
}

fn transfer() -> (Machine, u64) {
    let mut x = Machine::default();
    let opened = open(&mut x, "get");
    assert_eq!(
        events(&mut x, opened),
        [(Event::ReadyStateChange, State::Opened, 0, 0)]
    );
    let (id, _, _) = start(&mut x);
    (x, id)
}

#[test]
fn abort_and_reentry() {
    let (mut x, id) = transfer();
    let (Action::Stop(old), c) = x.abort().take().unwrap() else {
        panic!()
    };
    assert_eq!(old, id);
    let (_, c) = x.resume(c, 11).take().unwrap();
    let (Action::Dispatch(Event::Failed(Failure::Abort), _), c) = x.resume(c, 11).take().unwrap()
    else {
        panic!()
    };
    let _ = open(&mut x, "get");
    let end = x.resume(c, 11);
    assert_eq!(
        events_at(&mut x, end, 11),
        [(Event::LoadEnd, State::Opened, 0, 0)]
    );
    assert!(x.fail(id, true).take().is_none());
    assert!(x.abort().take().is_none());
    assert_eq!(x.state(), State::Opened);
    let (_, c) = x.send::<Error>(|| Ok(None)).unwrap().take().unwrap();
    let step = x.abort();
    assert_eq!(events_at(&mut x, step, 11), failure(Failure::Abort));
    assert_eq!(x.state(), State::Unsent);
    assert!(x.resume(c, 11).take().is_none());
}

fn nested() -> (Machine, u64, u64) {
    use Event::{LoadStart, ReadyStateChange};
    let mut x = Machine::default();
    let opened = open(&mut x, "GET");
    assert_eq!(
        events(&mut x, opened),
        [(ReadyStateChange, State::Opened, 0, 0)]
    );
    assert!(!x.active_for_gc());
    let (Action::Dispatch(LoadStart, p), outer) =
        x.send::<Error>(|| panic!()).unwrap().take().unwrap()
    else {
        panic!()
    };
    assert_eq!(p, Progress::default());
    assert!(x.active_for_gc());
    assert!(x
        .open(
            Global::ActiveWindow,
            "GET",
            || Some(url().join("/b").unwrap()),
            Open::TwoArguments,
            true
        )
        .unwrap()
        .take()
        .is_none());
    let (b, req, _) = start(&mut x);
    assert_eq!(req.url.path(), "/b");
    let (Action::Start { id: a, request, .. }, end) = x.resume(outer, 12).take().unwrap() else {
        panic!()
    };
    assert_eq!(request.url.path(), "/a");
    assert_ne!(a, b);
    assert!(x.resume(end, 12).take().is_none());
    (x, a, b)
}

fn dispatched(step: Step, event: Event) -> Continuation {
    let (Action::Dispatch(actual, _), c) = step.take().unwrap() else {
        panic!()
    };
    assert_eq!(actual, event);
    c
}

fn read(x: &mut Machine, id: u64, length: Option<u64>) {
    let c = dispatched(
        x.receive(id, response(length), false),
        Event::ReadyStateChange,
    );
    assert_eq!(x.state(), State::HeadersReceived);
    let (Action::ReadBody(actual), end) = x.resume(c, 15).take().unwrap() else {
        panic!()
    };
    assert_eq!(actual, id);
    assert!(x.resume(end, 15).take().is_none());
}

fn resend(x: &mut Machine, now: u64) -> u64 {
    let mut step = open(x, "GET");
    while let Some((action, c)) = step.take() {
        assert!(matches!(
            action,
            Action::Stop(_) | Action::Dispatch(Event::ReadyStateChange, _)
        ));
        step = x.resume(c, now);
    }
    let c = dispatched(x.send::<Error>(|| Ok(None)).unwrap(), Event::LoadStart);
    let (Action::Start { id, .. }, end) = x.resume(c, now).take().unwrap() else {
        panic!()
    };
    assert!(x.resume(end, now).take().is_none());
    id
}

fn timer(x: &Machine, id: u64) -> Timer {
    x.timers().find(|reservation| reservation.id == id).unwrap()
}

fn terminate(x: &mut Machine, source: Timer, target: u64, at: u64) {
    let (Action::Terminate(id), end) = x.fire_timer(source).take().unwrap() else {
        panic!()
    };
    assert_eq!(id, target);
    assert!(x.resume(end, at).take().is_none());
}

#[test]
fn progress_and_final_progress_are_separate() {
    use Event::{Load, LoadEnd, Progress as Tick, ReadyStateChange as Change};
    use State::{Done, HeadersReceived, Loading};
    for (at, bytes, length) in [
        (60, vec![1, 2, 3], Some(1)),
        (59, vec![1], None),
        (60, vec![], Some(0)),
    ] {
        let (mut x, id) = transfer();
        read(&mut x, id, length);
        let n = bytes.len() as u64;
        let total = length.unwrap_or(0);
        let mut state = HeadersReceived;
        if n > 0 {
            let step = x.chunk(id, bytes.clone(), at);
            if at == 60 {
                state = Loading;
                assert_eq!(
                    events_at(&mut x, step, at),
                    [(Change, state, 0, 0), (Tick, state, n, total)]
                );
            } else {
                assert!(step.take().is_none());
            }
        }
        x.fetch_done(id);
        assert_eq!(x.state(), state);
        let step = x.end_body(id);
        assert_eq!(
            events_at(&mut x, step, at),
            [
                (Tick, state, n, total),
                (Change, Done, 0, 0),
                (Load, Done, n, total),
                (LoadEnd, Done, n, total)
            ]
        );
        assert_eq!(x.received(), bytes);
        assert_eq!(x.response().unwrap().headers[0].1, [255]);
        x.release(id);
        assert!(x.abort().take().is_none());
        assert_eq!(x.state(), State::Unsent);
    }
}

#[test]
fn chunk_notification_survives_abort_or_open() {
    for abort in [true, false] {
        let (mut x, id) = transfer();
        read(&mut x, id, Some(1));
        let c = dispatched(x.chunk(id, vec![1], 60), Event::ReadyStateChange);
        let step = if abort {
            x.abort()
        } else {
            open(&mut x, "GET")
        };
        let (Action::Stop(old), after_stop) = step.take().unwrap() else {
            panic!()
        };
        assert_eq!(old, id);
        let step = x.resume(after_stop, 60);
        let log = events_at(&mut x, step, 60);
        if abort {
            assert_eq!(log, failure(Failure::Abort));
        }
        let step = x.resume(c, 60);
        let state = x.state();
        assert_eq!(
            events_at(&mut x, step, 60),
            [(Event::Progress, state, u64::from(abort), 1)]
        );
        assert!(x.end_body(id).take().is_none());
    }
}

#[test]
fn final_progress_resend_retains_controller() {
    let (mut x, id) = transfer();
    read(&mut x, id, None);
    let c = dispatched(x.end_body(id), Event::Progress);
    let new = resend(&mut x, 20);
    let c = dispatched(x.resume(c, 20), Event::ReadyStateChange);
    let c = dispatched(x.resume(c, 20), Event::Load);
    let (Action::Stop(old), after_stop) = x.abort().take().unwrap() else {
        panic!()
    };
    assert_eq!(old, new);
    assert!(x.resume(after_stop, 20).take().is_none());
    assert_eq!(x.state(), State::Unsent);
    let step = x.resume(c, 20);
    assert_eq!(
        events_at(&mut x, step, 20),
        [(Event::LoadEnd, State::Unsent, 0, 0)]
    );
}

#[test]
fn overlapping_reads_keep_their_lengths_and_share_received_bytes() {
    for reverse in [true, false] {
        let (mut x, a, b) = nested();
        let (first, second) = if reverse { (a, b) } else { (b, a) };
        read(&mut x, first, Some(2));
        read(&mut x, second, Some(3));
        for (id, n, total) in [(first, 1, 2), (second, 2, 3)] {
            let step = x.chunk(id, vec![1], 70);
            assert_eq!(
                events_at(&mut x, step, 70),
                [
                    (Event::ReadyStateChange, State::Loading, 0, 0),
                    (Event::Progress, State::Loading, n, total)
                ]
            );
        }
        for id in [first, second] {
            let step = x.end_body(id);
            assert_eq!(
                events_at(&mut x, step, 71)[2],
                (Event::Load, State::Done, 2, 3)
            );
            x.fetch_done(id);
            x.release(id);
        }
        assert_eq!(x.retire().count(), 0);
    }
}

#[test]
fn timeout_waits_for_a_real_failure() {
    for done_first in [true, false] {
        let (mut x, id) = transfer();
        let c = dispatched(
            x.receive(id, response(None), false),
            Event::ReadyStateChange,
        );
        assert!(matches!(
            x.set_timeout(1).take(),
            Some((Action::Reschedule, _))
        ));
        let reservation = timer(&x, id);
        assert_eq!(reservation.deadline, 11);
        assert!(matches!(
            x.resume(c, 20).take(),
            Some((Action::ReadBody(_), _))
        ));
        if done_first {
            x.fetch_done(id);
            assert!(x.fire_timer(reservation).take().is_none());
            let step = x.body_error(id);
            assert_eq!(events_at(&mut x, step, 21), failure(Failure::Network));
        } else {
            terminate(&mut x, reservation, id, 20);
            assert_eq!(x.state(), State::HeadersReceived);
            let step = x.body_error(id);
            assert_eq!(events_at(&mut x, step, 21), failure(Failure::Timeout));
        }
    }
}

#[test]
fn a_deadline_only_consumes_its_source() {
    for restart in [true, false] {
        let (mut x, a, b) = nested();
        let _ = x.set_timeout(100);
        let old = timer(&x, b);
        terminate(&mut x, old, a, 110);
        assert_eq!(x.timers().collect::<Vec<_>>(), [timer(&x, a)]);
        let c = dispatched(x.fail(a, true), Event::ReadyStateChange);
        let c = dispatched(x.resume(c, 110), Event::Failed(Failure::Timeout));
        if restart {
            let new = resend(&mut x, 110);
            let _ = x.set_timeout(0);
            assert!(x.fire_timer(old).take().is_none());
            let _ = x.set_timeout(100);
            assert_eq!(x.timers().collect::<Vec<_>>(), [timer(&x, new)]);
        }
        let c = dispatched(x.resume(c, 110), Event::LoadEnd);
        assert!(x.resume(c, 110).take().is_none());
        if !restart {
            let step = x.receive(b, response(None), true);
            assert_eq!(events_at(&mut x, step, 111)[3].0, Event::Load);
            assert_eq!(x.response().unwrap().status, 404);
        }
    }
}

#[test]
fn leaving_headers_does_not_set_done() {
    let (mut x, a, b) = nested();
    let c = dispatched(x.receive(b, response(None), false), Event::ReadyStateChange);
    let new = resend(&mut x, 20);
    let _ = x.set_timeout(1);
    assert!(x.resume(c, 20).take().is_none());
    assert!(x.fail(a, false).take().is_none());
    let reservation = timer(&x, b);
    terminate(&mut x, reservation, new, 20);
    assert_eq!(x.retire().count(), 2);
}

#[test]
fn delayed_deadlines_use_the_controller_at_delivery() {
    for success in [true, false] {
        let (mut x, a, b) = nested();
        let _ = x.set_timeout(10);
        let reservation = timer(&x, b);
        let step = if success {
            x.receive(a, response(None), true)
        } else {
            x.fail(a, false)
        };
        let log = events_at(&mut x, step, 23);
        assert_eq!(
            log[log.len() - 2].0,
            if success {
                Event::Load
            } else {
                Event::Failed(Failure::Network)
            }
        );
        let current = if success { a } else { resend(&mut x, 23) };
        terminate(&mut x, reservation, current, 23);
        assert!(x.fire_timer(reservation).take().is_none());
    }
}

#[test]
fn a_late_timer_after_loadstart_targets_the_outer_send() {
    let mut x = Machine::default();
    let _ = x.set_timeout(10);
    let _ = open(&mut x, "GET");
    let outer = dispatched(x.send::<Error>(|| Ok(None)).unwrap(), Event::LoadStart);
    let b = resend(&mut x, 10);
    let reservation = timer(&x, b);
    let (Action::Start { id: a, .. }, _) = x.resume(outer, 31).take().unwrap() else {
        panic!()
    };
    assert_ne!(a, b);
    terminate(&mut x, reservation, a, 31);
}

#[test]
fn close_reads_the_current_response_after_done() {
    let (mut x, a, b) = nested();
    read(&mut x, b, Some(1));
    assert!(x.chunk(b, vec![1], 20).take().is_none());
    x.fetch_done(b);
    let mut later = response(Some(3));
    later.status = 201;
    let c = dispatched(x.receive(a, later, false), Event::ReadyStateChange);
    assert!(matches!(
        x.resume(c, 21).take(),
        Some((Action::ReadBody(_), _))
    ));
    let step = x.end_body(b);
    assert_eq!(
        events_at(&mut x, step, 22)[2],
        (Event::Load, State::Done, 1, 3)
    );
    assert_eq!(x.response().unwrap().status, 201);
}

#[test]
fn close_handles_the_error_of_a_reopened_request() {
    let (mut x, _, b) = nested();
    read(&mut x, b, None);
    let c = dispatched(x.chunk(b, vec![1], 60), Event::ReadyStateChange);
    let c = dispatched(x.resume(c, 60), Event::Progress);
    let _ = resend(&mut x, 60);
    assert!(x.resume(c, 60).take().is_none());
    let step = x.end_body(b);
    assert_eq!(events_at(&mut x, step, 61), failure(Failure::Network));
}

#[test]
fn shortening_in_headers_or_load_keeps_null_body_completion_inline() {
    for headers in [true, false] {
        let (mut x, id) = transfer();
        let c = dispatched(x.receive(id, response(None), true), Event::ReadyStateChange);
        if headers {
            let _ = x.set_timeout(1);
        }
        let c = dispatched(x.resume(c, 20), Event::Progress);
        let c = dispatched(x.resume(c, 20), Event::ReadyStateChange);
        let c = dispatched(x.resume(c, 20), Event::Load);
        if !headers {
            let _ = x.set_timeout(1);
        }
        let c = dispatched(x.resume(c, 20), Event::LoadEnd);
        assert!(x.resume(c, 20).take().is_none());
        let reservation = timer(&x, id);
        terminate(&mut x, reservation, id, 20);
        x.fetch_done(id);
        x.release(id);
        assert_eq!(x.response().unwrap().status, 404);
        assert_eq!(x.state(), State::Done);
    }
}

#[test]
fn stopped_fetch_errors_do_not_interrupt_resend() {
    for abort in [false, true] {
        for injection in 1..=3 {
            let (mut x, old) = transfer();
            if abort {
                let (Action::Stop(_), c) = x.abort().take().unwrap() else {
                    panic!()
                };
                let step = x.resume(c, 11);
                assert_eq!(events_at(&mut x, step, 11), failure(Failure::Abort));
            }
            let id = resend(&mut x, 12);
            if injection >= 2 {
                read(&mut x, id, Some(1));
            }
            if injection == 3 {
                let step = x.chunk(id, vec![1], 62);
                assert_eq!(events_at(&mut x, step, 62).len(), 2);
            }
            let state = x.state();
            assert!(x.fail(old, false).take().is_none());
            assert_eq!(x.state(), state);
            assert!(x.active_for_gc());
            assert_eq!(x.response().is_some(), injection >= 2);
            assert_eq!(x.retire().collect::<Vec<_>>(), [id]);
        }
    }
}

#[test]
fn replacement_invalidates_even_a_matching_deadline() {
    let (mut x, id) = transfer();
    let _ = x.set_timeout(20);
    let old = timer(&x, id);
    let _ = x.set_timeout(0);
    assert!(x.timers().next().is_none());
    let _ = x.set_timeout(20);
    assert!(x.fire_timer(old).take().is_none());
    assert_eq!(timer(&x, id).deadline, 30);
    let step = x.fail(id, true);
    assert_eq!(events_at(&mut x, step, 30), failure(Failure::Abort));
}

#[test]
fn reopening_during_final_events_keeps_the_original_totals() {
    for during_load in [false, true] {
        let (mut x, id) = transfer();
        read(&mut x, id, Some(3));
        assert!(x.chunk(id, vec![1], 20).take().is_none());
        let c = dispatched(x.end_body(id), Event::Progress);
        let c = dispatched(x.resume(c, 20), Event::ReadyStateChange);
        let c = if during_load {
            dispatched(x.resume(c, 20), Event::Load)
        } else {
            c
        };
        let (Action::Stop(_), after_stop) = open(&mut x, "post").take().unwrap() else {
            panic!()
        };
        let step = x.resume(after_stop, 20);
        assert_eq!(
            events_at(&mut x, step, 20),
            [(Event::ReadyStateChange, State::Opened, 0, 0)]
        );
        let step = x.resume(c, 20);
        let expected = [
            (Event::Load, State::Opened, 1, 3),
            (Event::LoadEnd, State::Opened, 1, 3),
        ];
        assert_eq!(
            events_at(&mut x, step, 20),
            expected[usize::from(during_load)..]
        );
    }
}
