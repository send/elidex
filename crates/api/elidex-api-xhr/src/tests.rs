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
    let (Action::Start { id, request, timer }, end) = x.inline(c, 10).take().unwrap() else {
        panic!()
    };
    assert!(x.inline(end, 10).take().is_none());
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

fn events(x: &mut Machine, mut step: Step) -> Vec<(Event, State, u64, u64)> {
    let mut log = Vec::new();
    while let Some((action, c)) = step.take() {
        let Action::Dispatch(event, p) = action else {
            panic!("{action:?}")
        };
        assert_eq!(p.length_computable(), p.total != 0);
        log.push((event, x.state(), p.loaded, p.total));
        step = x.inline(c, 15);
    }
    log
}

#[test]
fn open_order_and_rollback() {
    let mut x = Machine::default();
    assert_eq!(x.state(), State::Unsent);
    x.set_with_credentials(true).unwrap();
    let _ = x.set_timeout(30, 0);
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
    assert!(x.inline(c, 11).take().is_none());
    let (new, r, timer) = start(&mut x);
    assert_ne!(new, id);
    assert!(r.with_credentials);
    assert_eq!(timer.unwrap().deadline, 40);
    assert_eq!(r.method, "patch");
    assert!(x
        .complete(id, 11, response(None), vec![1], true)
        .take()
        .is_none());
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
    x.set_request_header("X", b"\r\n\t\x80\xff ", 3, 1).unwrap();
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
        assert!(x.inline(c, 1).take().is_none());
        assert_eq!(
            x.send::<Error>(|| Err(Error::Capacity)).unwrap_err(),
            Error::Capacity
        );
        let (_, c) = x
            .send::<Error>(|| Ok(Some(vec![])))
            .unwrap()
            .take()
            .unwrap();
        let (Action::Start { request, .. }, _) = x.inline(c, 2).take().unwrap() else {
            panic!()
        };
        assert_eq!(request.body, Some(vec![]));
    }
}

impl Machine {
    // Default test schedule: run a queued body immediately after its response.
    fn inline(&mut self, c: Continuation, at: u64) -> Step {
        let step = self.resume(c, at);
        match step.0 {
            Some((Action::QueueBody, task)) => self.resume(task, at),
            _ => step,
        }
    }

    fn complete(
        &mut self,
        id: u64,
        done: u64,
        response: Response,
        body: Vec<u8>,
        report: bool,
    ) -> Step {
        self.receive(
            id,
            Clock {
                now: done,
                done: Some(done),
            },
            response,
            Some(body),
            report,
        )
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
fn progress_and_final_progress_are_separate() {
    use Event::{Load, LoadEnd, Progress as Tick, ReadyStateChange as Change};
    use State::{Done, HeadersReceived as Headers, Loading};
    for (report, bytes, length) in [
        (true, vec![1, 2, 3], Some(1)),
        (false, vec![1], None),
        (true, vec![], Some(0)),
    ] {
        let (mut x, id) = transfer();
        let n = bytes.len() as u64;
        let total = length.unwrap_or(0);
        let step = x.complete(id, 15, response(length), bytes.clone(), report);
        let mut expected = vec![(Change, Headers, 0, 0)];
        let mut state = Headers;
        if n > 0 && report {
            state = Loading;
            expected.extend([(Change, state, 0, 0), (Tick, state, n, total)]);
        }
        expected.extend([
            (Tick, state, n, total),
            (Change, Done, 0, 0),
            (Load, Done, n, total),
            (LoadEnd, Done, n, total),
        ]);
        assert_eq!(events(&mut x, step), expected);
        assert_eq!(x.received(), bytes);
        let r = x.response().unwrap();
        assert_eq!(r.status, 404);
        assert_eq!(r.headers[0].1, [255]);
        assert_eq!(x.set_with_credentials(true), Err(Error::InvalidState));
        assert!(x.abort().take().is_none());
        assert_eq!(x.state(), State::Unsent);
        assert!(x.response().is_none());
    }
}

#[test]
fn reopen_during_callbacks() {
    use Event::{Load, LoadEnd, Progress as Tick, ReadyStateChange as Change};
    use State::{Done, Opened};
    for (index, remaining) in [
        (0, vec![]),
        (1, vec![(Tick, Opened, 0, 1)]),
        (2, vec![]),
        (
            3,
            vec![
                (Change, Done, 0, 0),
                (Load, Done, 1, 1),
                (LoadEnd, Done, 1, 1),
            ],
        ),
        (4, vec![(Load, Opened, 1, 1), (LoadEnd, Opened, 1, 1)]),
        (5, vec![(LoadEnd, Opened, 1, 1)]),
    ] {
        let (mut x, id) = transfer();
        let mut step = x.complete(id, 15, response(Some(1)), vec![1], true);
        for _ in 0..index {
            let (_, c) = step.take().unwrap();
            step = x.inline(c, 15);
        }
        let (_, c) = step.take().unwrap();
        let opened = open(&mut x, "post");
        assert_eq!(events(&mut x, opened), [(Change, Opened, 0, 0)]);
        let next = x.inline(c, 15);
        assert_eq!(events(&mut x, next), remaining, "index {index}");
    }
}

fn now(now: u64) -> Clock {
    Clock { now, done: None }
}

#[test]
fn timeout_uses_done_flag_and_original_start() {
    for (done, expired) in [(19, false), (20, false), (21, true)] {
        let (mut x, id) = transfer();
        let _ = x.set_timeout(10, 11);
        let step = x.complete(id, done, response(None), vec![], false);
        let step = if expired {
            let (Action::Expire(target), c) = step.take().unwrap() else {
                panic!()
            };
            assert_eq!(target, id);
            assert!(x.resume(c, done).take().is_none());
            x.fail(id, now(done), false)
        } else {
            step
        };
        let log = events(&mut x, step);
        assert_eq!(
            log[log.len() - 2].0,
            if expired {
                Event::Failed(Failure::Timeout)
            } else {
                Event::Load
            }
        );
    }
    let (mut x, id) = transfer();
    assert!(matches!(
        x.set_timeout(10, 12).take(),
        Some((Action::Reschedule, _))
    ));
    let first = x.timers().next().unwrap();
    assert!(matches!(
        x.set_timeout(15, 13).take(),
        Some((Action::Reschedule, _))
    ));
    let second = x.timers().next().unwrap();
    assert_eq!(second.deadline, 25);
    assert!(x.fire_timer(first, 21).take().is_none());
    assert!(matches!(
        x.set_timeout(0, 26).take(),
        Some((Action::Expire(_), _))
    ));
    assert!(x.fire_timer(second, 27).take().is_none());
    let step = x.fail(id, now(30), true);
    assert_eq!(events(&mut x, step), failure(Failure::Timeout));
    let _ = open(&mut x, "GET");
    let (next, _, timer) = start(&mut x);
    assert!(timer.is_none());
    let step = x.fail(next, now(19), false);
    assert_eq!(events(&mut x, step), failure(Failure::Network));
}

#[test]
fn abort_and_reentry() {
    let (mut x, id) = transfer();
    let (Action::Stop(old), c) = x.abort().take().unwrap() else {
        panic!()
    };
    assert_eq!(old, id);
    let (_, c) = x.inline(c, 11).take().unwrap();
    let (Action::Dispatch(Event::Failed(Failure::Abort), _), c) = x.inline(c, 11).take().unwrap()
    else {
        panic!()
    };
    let _ = open(&mut x, "get");
    let end = x.inline(c, 11);
    assert_eq!(events(&mut x, end), [(Event::LoadEnd, State::Opened, 0, 0)]);
    assert!(x.fail(id, now(11), true).take().is_none());
    assert!(x.abort().take().is_none());
    assert_eq!(x.state(), State::Opened);
    let (_, c) = x.send::<Error>(|| Ok(None)).unwrap().take().unwrap();
    let step = x.abort();
    assert_eq!(events(&mut x, step), failure(Failure::Abort));
    assert_eq!(x.state(), State::Unsent);
    assert!(x.inline(c, 11).take().is_none());
}

#[test]
fn timeout_change_before_and_after_fetch_done() {
    for done in [Some(14), None] {
        let (mut x, id) = transfer();
        let _ = x.set_timeout(20, 11);
        if let Some(time) = done {
            assert!(x.fetch_done(id, time).take().is_none());
        }
        let action = x.set_timeout(1, 16).take();
        if done.is_some() {
            assert!(action.is_none());
            let step = x.complete(id, 14, response(None), vec![], false);
            assert_eq!(
                events(&mut x, step),
                [
                    (Event::ReadyStateChange, State::HeadersReceived, 0, 0),
                    (Event::Progress, State::HeadersReceived, 0, 0),
                    (Event::ReadyStateChange, State::Done, 0, 0),
                    (Event::Load, State::Done, 0, 0),
                    (Event::LoadEnd, State::Done, 0, 0),
                ]
            );
        } else {
            assert!(matches!(action, Some((Action::Expire(_), _))));
            let step = x.fail(id, now(17), false);
            assert_eq!(events(&mut x, step), failure(Failure::Timeout));
        }
    }
    let (mut x, id) = transfer();
    assert!(matches!(
        x.set_timeout(5, 11).take(),
        Some((Action::Reschedule, _))
    ));
    let timer = x.timers().next().unwrap();
    assert!(matches!(
        x.fire_timer(timer, 15).take(),
        Some((Action::Expire(_), _))
    ));
    assert!(x.set_timeout(0, 16).take().is_none());
    let step = x.fail(id, now(16), true);
    assert_eq!(events(&mut x, step), failure(Failure::Timeout));
}

#[test]
fn chunk_abort() {
    let (mut x, id) = transfer();
    let (_, headers) = x
        .complete(id, 12, response(Some(8)), vec![1], true)
        .take()
        .unwrap();
    let (_, chunk) = x.inline(headers, 12).take().unwrap();
    let aborted = x.abort();
    assert_eq!(events(&mut x, aborted), failure(Failure::Abort));
    let remaining = x.inline(chunk, 12);
    assert_eq!(
        events(&mut x, remaining),
        [(Event::Progress, State::Unsent, 1, 8)]
    );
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
    let (Action::Start { id: a, request, .. }, end) = x.inline(outer, 12).take().unwrap() else {
        panic!()
    };
    assert_eq!(request.url.path(), "/a");
    assert_ne!(a, b);
    assert!(x.inline(end, 12).take().is_none());
    (x, a, b)
}

#[test]
fn loadstart_resend_keeps_both_fetches() {
    use Event::{Load, LoadEnd, Progress as Tick, ReadyStateChange as Change};
    use State::{Done, HeadersReceived as Headers};
    // XHR §3.5.6 steps 6, 11.6 and 11.10: follow the state checks
    // literally. The second start does not cancel the first fetch.
    for reverse in [false, true] {
        let (mut x, a, b) = nested();
        let mut pair = [(a, 1u8), (b, 2u8)];
        if reverse {
            pair.reverse();
        }
        for (n, (id, byte)) in [1, 2].into_iter().zip(pair) {
            let step = x.complete(id, 16, response(Some(1)), vec![byte], false);
            assert_eq!(
                events(&mut x, step),
                [
                    (Change, Headers, 0, 0),
                    (Tick, Headers, n, 1),
                    (Change, Done, 0, 0),
                    (Load, Done, n, 1),
                    (LoadEnd, Done, n, 1)
                ]
            );
            assert!(!x.active_for_gc());
        }
        assert_eq!(x.received(), pair.map(|(_, v)| v));
        assert_eq!(x.retire().count(), 0);
    }
    let (x, a, b) = nested();
    assert_eq!(x.retire().collect::<Vec<_>>(), [b, a]);
    let (mut x, a, b) = nested();
    let _ = x.set_timeout(10, 13);
    let timer = x.timers().find(|t| t.deadline == 20).unwrap();
    assert!(matches!(x.fire_timer(timer,20).take(),Some((Action::Expire(id),_)) if id==a));
    let step = x.fail(a, now(21), false);
    assert_eq!(events(&mut x, step), failure(Failure::Timeout));
    assert!(x.fail(a, now(22), false).take().is_none());
    let step = x.complete(b, 23, response(Some(1)), vec![2], false);
    assert_eq!(
        events(&mut x, step),
        [
            (Change, Headers, 0, 0),
            (Tick, Headers, 1, 1),
            (Change, Done, 0, 0),
            (Load, Done, 1, 1),
            (LoadEnd, Done, 1, 1)
        ]
    );
    assert_eq!(x.retire().count(), 0);
}

#[test]
fn final_progress_resend_retains_controller() {
    let (mut x, id) = transfer();
    let (_, headers) = x
        .complete(id, 14, response(None), vec![], false)
        .take()
        .unwrap();
    let (Action::Dispatch(Event::Progress, _), progress) = x.inline(headers, 14).take().unwrap()
    else {
        panic!()
    };
    let _ = open(&mut x, "GET");
    let (next, _, _) = start(&mut x);
    let (_, done) = x.inline(progress, 15).take().unwrap();
    assert_eq!(x.state(), State::Done);
    let (Action::Dispatch(Event::Load, _), load) = x.inline(done, 15).take().unwrap() else {
        panic!()
    };
    assert!(matches!(x.abort().take(),Some((Action::Stop(n),_)) if n==next));
    let end = x.inline(load, 15);
    assert_eq!(events(&mut x, end), [(Event::LoadEnd, State::Unsent, 0, 0)]);
}

#[test]
fn headers_do_not_imply_fetch_done() {
    let (mut x, id) = transfer();
    let (_, c) = x
        .receive(id, now(15), response(None), Some(vec![1]), false)
        .take()
        .unwrap();
    assert_eq!(x.state(), State::HeadersReceived);
    assert!(matches!(x.set_timeout(1,15).take(),Some((Action::Expire(n),_)) if n==id));
    assert!(x.inline(c, 15).take().is_none());
    assert!(x.fetch_done(id, 16).take().is_none());
    let step = x.fail(id, now(16), false);
    assert_eq!(events(&mut x, step), failure(Failure::Timeout));
    assert!(x.fail(id, now(16), false).take().is_none());
    for body in [None, Some(vec![])] {
        let (mut x, id) = transfer();
        let is_null = body.is_none();
        let (_, c) = x
            .receive(id, now(15), response(None), body, false)
            .take()
            .unwrap();
        let step = x.inline(c, 15);
        let result = if is_null {
            step
        } else {
            assert!(step.take().is_none());
            x.fetch_done(id, 16)
        };
        assert_eq!(
            events(&mut x, result),
            [
                (Event::Progress, State::HeadersReceived, 0, 0),
                (Event::ReadyStateChange, State::Done, 0, 0),
                (Event::Load, State::Done, 0, 0),
                (Event::LoadEnd, State::Done, 0, 0)
            ]
        );
    }
}

#[test]
fn stopped_fetch_errors_do_not_interrupt_resend() {
    for abort in [false, true] {
        for injection in 1..=3 {
            let (mut x, old) = transfer();
            if abort {
                let (Action::Stop(stopped), c) = x.abort().take().unwrap() else {
                    panic!()
                };
                assert_eq!(old, stopped);
                let step = x.inline(c, 10);
                assert_eq!(events(&mut x, step), failure(Failure::Abort));
            }
            let step = open(&mut x, "GET");
            if abort {
                assert_eq!(
                    events(&mut x, step),
                    [(Event::ReadyStateChange, State::Opened, 0, 0)]
                );
            } else {
                let (Action::Stop(stopped), c) = step.take().unwrap() else {
                    panic!()
                };
                assert_eq!(stopped, old);
                assert!(x.inline(c, 11).take().is_none());
            }
            let (id, _, _) = start(&mut x);
            if injection == 1 {
                assert!(x.fail(old, now(12), abort).take().is_none());
            }
            let (Action::Dispatch(Event::ReadyStateChange, p), headers) = x
                .receive(id, now(13), response(Some(1)), Some(vec![7]), true)
                .take()
                .unwrap()
            else {
                panic!()
            };
            assert_eq!(p, Progress::default());
            assert_eq!(x.state(), State::HeadersReceived);
            if injection == 2 {
                assert!(x.fail(old, now(13), abort).take().is_none());
            }
            let (Action::Dispatch(Event::ReadyStateChange, p), chunk) =
                x.inline(headers, 14).take().unwrap()
            else {
                panic!()
            };
            assert_eq!(p, Progress::default());
            assert_eq!(x.state(), State::Loading);
            if injection == 3 {
                assert!(x.fail(old, now(14), abort).take().is_none());
            }
            let step = x.inline(chunk, 14);
            assert_eq!(
                events(&mut x, step),
                [(Event::Progress, State::Loading, 1, 1)]
            );
            let step = x.fetch_done(id, 15);
            assert_eq!(
                events(&mut x, step),
                [
                    (Event::Progress, State::Loading, 1, 1),
                    (Event::ReadyStateChange, State::Done, 0, 0),
                    (Event::Load, State::Done, 1, 1),
                    (Event::LoadEnd, State::Done, 1, 1)
                ]
            );
        }
    }
}

#[test]
fn deadline_is_consumed_by_its_source_even_after_a_new_send() {
    let (mut x, a, b) = nested();
    let _ = x.set_timeout(10, 13);
    let timer = x.timers().find(|t| t.deadline == 20).unwrap();
    assert!(matches!(x.fire_timer(timer,20).take(),Some((Action::Expire(n),_)) if n==a));
    let step = x.fail(a, now(20), false);
    assert_eq!(events(&mut x, step), failure(Failure::Timeout));
    let _ = open(&mut x, "GET");
    let (_, load) = x.send::<Error>(|| panic!()).unwrap().take().unwrap();
    let (Action::Start { id: c, .. }, _) = x.resume(load, 21).take().unwrap() else {
        panic!()
    };
    assert!(matches!(
        x.set_timeout(0, 22).take(),
        Some((Action::Reschedule, _))
    ));
    assert!(x.fire_timer(timer, 23).take().is_none());
    assert!(x.fetch_done(b, 24).take().is_none());
    assert_eq!(x.retire().collect::<Vec<_>>(), [b, c]);
}

#[test]
fn late_reply_expires_current_controller_before_processing() {
    for success in [false, true] {
        let (mut x, a, b) = nested();
        let _ = x.set_timeout(10, 13);
        let step = if success {
            x.receive(b, now(21), response(None), None, false)
        } else {
            x.fail(b, now(21), false)
        };
        let (Action::Expire(target), c) = step.take().unwrap() else {
            panic!()
        };
        assert_eq!(target, a);
        let rest = x.resume(c, 21);
        assert_eq!(events(&mut x, rest), failure(Failure::Timeout));
        assert!(x.fail(a, now(22), false).take().is_none());
        assert!(x.fetch_done(b, 23).take().is_none());
        assert_eq!(x.retire().count(), 0);
    }
}

#[test]
fn notification_end_does_not_cancel_an_unfinished_fetch_deadline() {
    for case in 0..3 {
        let (mut x, a, b) = nested();
        match case {
            0 => {
                let (_, c) = x
                    .receive(b, now(20), response(None), Some(vec![1]), true)
                    .take()
                    .unwrap();
                let (Action::Stop(stopped), opened) = open(&mut x, "GET").take().unwrap() else {
                    panic!()
                };
                assert_eq!(a, stopped);
                let _ = x.resume(opened, 20);
                assert!(x.resume(c, 20).take().is_none());
            }
            1 => {
                let step = x.receive(b, now(20), response(None), None, false);
                assert_eq!(events(&mut x, step).last().unwrap().0, Event::LoadEnd);
                let _ = open(&mut x, "GET");
            }
            _ => {
                let step = x.fail(b, now(20), false);
                assert_eq!(events(&mut x, step), failure(Failure::Network));
                let _ = open(&mut x, "GET");
            }
        }
        let (_, load) = x.send::<Error>(|| panic!()).unwrap().take().unwrap();
        let (Action::Start { id: c, .. }, _) = x.resume(load, 20).take().unwrap() else {
            panic!()
        };
        assert!(matches!(x.set_timeout(1,20).take(),Some((Action::Expire(target),_)) if target==c));
        assert!(x.fetch_done(b, 21).take().is_none());
        let step = x.fail(c, now(21), false);
        assert_eq!(events(&mut x, step), failure(Failure::Timeout));
        assert_eq!(x.retire().count(), 0);
    }
}

#[test]
fn both_header_tasks_can_run_before_either_chunk() {
    use Event::{Progress as Tick, ReadyStateChange as Change};
    use State::{HeadersReceived as Headers, Loading};
    let (mut x, a, b) = nested();
    let mut queue = Vec::new();
    let mut log = Vec::new();
    for (id, byte, total) in [(b, 1, 8), (a, 2, 9)] {
        let (Action::Dispatch(event, progress), continuation) = x
            .receive(id, now(13), response(Some(total)), Some(vec![byte]), true)
            .take()
            .unwrap()
        else {
            panic!()
        };
        log.push((event, x.state(), progress.loaded, progress.total));
        let (Action::QueueBody, task) = x.resume(continuation, 13).take().unwrap() else {
            panic!()
        };
        queue.push(task);
    }
    for task in queue {
        let step = x.resume(task, 14);
        log.extend(events(&mut x, step));
    }
    assert_eq!(
        log,
        [
            (Change, Headers, 0, 0),
            (Change, Headers, 0, 0),
            (Change, Loading, 0, 0),
            (Tick, Loading, 1, 8),
            (Change, Loading, 0, 0),
            (Tick, Loading, 2, 9)
        ]
    );
    assert_eq!(x.received(), [1, 2]);
}
