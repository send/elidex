//! Control independently queued Fetch and reader notifications at the host boundary.
use super::super::fetch::{FetchDestination, FilteredResponse};
use super::{Route, Task};
use crate::vm::{host_data::HostData, value::JsValue, Vm};

fn started(method: &str) -> (Vm, Route) {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    vm.inner.navigation.current_url = "http://example.com/".parse().unwrap();
    vm.eval(&format!(
        r#"
        var x=new XMLHttpRequest(),events=[];
        x.onload=()=>events.push("load");
        x.onerror=()=>events.push("error");
        x.ontimeout=()=>events.push("timeout");
        x.onabort=()=>events.push("abort");
        x.open("{method}","/"); x.timeout=10000; x.send();
    "#
    ))
    .unwrap();
    let (_, FetchDestination::Xhr(route)) = vm.inner.pending_fetches.drain().next().unwrap() else {
        panic!("expected xhr")
    };
    vm.inner.pending_fetch_cors.clear();
    (vm, route)
}

fn reply(body: Option<&'static [u8]>) -> FilteredResponse {
    FilteredResponse {
        status: 200,
        redirected: false,
        response_type: super::super::request_response::ResponseType::Basic,
        status_message: std::borrow::Cow::Borrowed(b"OK"),
        headers: vec![],
        body: body.map(bytes::Bytes::from_static),
        url: Some("http://example.com/".into()),
    }
}

fn check(vm: &mut Vm, expr: &str) {
    assert_eq!(vm.eval(expr).unwrap(), JsValue::Boolean(true), "{expr}");
}

#[test]
fn done_before_close_does_not_release_the_reader() {
    let (mut vm, route) = started("GET");
    vm.inner.receive_xhr(route, Some(reply(Some(b"payload"))));
    assert_eq!(
        vm.inner.xhr.rows[&route.target].machine.state(),
        super::State::HeadersReceived
    );
    vm.inner.pending_tasks.rotate_right(1);
    assert!(vm.inner.run_next_task());
    assert!(vm.inner.timer_queue.is_empty());
    assert_eq!(
        vm.inner.xhr.rows[&route.target].machine.state(),
        super::State::HeadersReceived
    );
    vm.inner.settle_tasks_and_reactions();
    check(
        &mut vm,
        "x.responseText === 'payload' && events.join() === 'load'",
    );
    assert!(vm.inner.xhr.rows[&route.target].routes.is_empty());
}

#[test]
fn reader_failure_after_done() {
    let (mut vm, route) = started("GET");
    vm.inner.receive_xhr(route, Some(reply(Some(b""))));
    vm.inner.pending_tasks.clear();
    vm.inner.run_xhr_task(Task::Done(route));
    vm.inner.run_xhr_task(Task::BodyError(route));
    check(
        &mut vm,
        "events.join() === 'error' && x.status === 0 && x.readyState === 4",
    );
}

#[test]
fn null_body_finishes_in_the_response_task() {
    for (method, body, state) in [
        ("HEAD", Some(&b"ignored"[..]), 4),
        ("GET", None, 4),
        ("GET", Some(&b""[..]), 2),
    ] {
        let (mut vm, route) = started(method);
        vm.inner.receive_xhr(route, Some(reply(body)));
        check(&mut vm, &format!("x.readyState === {state}"));
        vm.inner.settle_tasks_and_reactions();
        check(&mut vm, "events.join() === 'load' && x.responseText === ''");
    }
}

#[test]
fn stale_timer_and_public_clears_cannot_cancel_a_new_wait() {
    let (mut vm, route) = started("GET");
    let old = vm.inner.xhr.rows[&route.target]
        .machine
        .timers()
        .next()
        .unwrap();
    vm.eval("x.timeout=0").unwrap();
    assert!(vm.inner.timer_queue.is_empty());
    vm.eval("x.timeout=20000; clearTimeout(0); clearInterval(1)")
        .unwrap();
    vm.inner.fire_xhr_timer(route, old);
    check(&mut vm, "events.length === 0 && x.readyState === 1");
    let deadline = vm.inner.next_timer_deadline().unwrap();
    let _ = vm.inner.drain_timers(deadline);
    check(&mut vm, "events.length === 0");
    vm.inner.receive_xhr(route, None);
    vm.inner.settle_tasks_and_reactions();
    check(&mut vm, "events.join() === 'timeout'");
}

#[test]
fn aborting_during_loading_invalidates_the_old_close() {
    let (mut vm, route) = started("GET");
    vm.eval("x.onreadystatechange=()=>{if(x.readyState===3)x.abort()}")
        .unwrap();
    vm.inner.receive_xhr(route, Some(reply(Some(b"payload"))));
    vm.inner.xhr.epoch = Some(
        std::time::Instant::now()
            .checked_sub(std::time::Duration::from_millis(100))
            .unwrap(),
    );
    vm.inner.settle_tasks_and_reactions();
    check(
        &mut vm,
        "events.join() === 'abort' && x.readyState === 0 && x.responseText === ''",
    );
    assert!(vm.inner.timer_queue.is_empty());
}

#[test]
fn nested_sends_keep_one_response_object_until_open() {
    for reverse in [false, true] {
        for interleaved in [false, true] {
            let mut vm = Vm::new();
            vm.install_host_data(HostData::new());
            vm.inner.navigation.current_url = "http://example.com/".parse().unwrap();
            vm.eval(
                r#"
                var x=new XMLHttpRequest(),values=[];
                x.responseType="arraybuffer";
                x.onload=()=>values.push(x.response);
                x.onloadstart=()=>{
                    x.onloadstart=null;
                    x.open("GET","/inner"); x.send();
                };
                x.open("GET","/outer"); x.send();
            "#,
            )
            .unwrap();
            let mut routes: Vec<_> = vm
                .inner
                .pending_fetches
                .drain()
                .map(|(_, destination)| {
                    let FetchDestination::Xhr(route) = destination else {
                        panic!("XHR only")
                    };
                    route
                })
                .collect();
            vm.inner.pending_fetch_cors.clear();
            assert_eq!(routes.len(), 2);
            routes.sort_by_key(|r| r.send);
            if reverse {
                routes.reverse();
            }
            for route in routes {
                vm.inner.receive_xhr(route, Some(reply(Some(b"A"))));
                if !interleaved {
                    vm.inner.settle_tasks_and_reactions();
                }
            }
            vm.inner.settle_tasks_and_reactions();
            check(
                &mut vm,
                "values.length===2 && values[0]===values[1] && values[0].byteLength===1",
            );
            check(&mut vm, "x.open('GET','/new'); x.response===null");
        }
    }
}
