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
fn listener_retires_xhr_during_dispatch() {
    for replace in [false, true] {
        let (mut vm, route) = started("GET");
        let retire = vm.inner.create_native_function("retire", |ctx, _, args| {
            let registry = &mut ctx.vm.xhr;
            let id = *registry.rows.keys().next().unwrap();
            registry.clear_document();
            if args.first() == Some(&JsValue::Boolean(true)) {
                // Model reuse of the object slot by a different wrapper.
                registry.serial += 1;
                registry.rows.insert(
                    id,
                    super::Instance {
                        serial: registry.serial,
                        ..Default::default()
                    },
                );
            }
            Ok(JsValue::Undefined)
        });
        vm.set_global("retire", JsValue::Object(retire));
        vm.eval(&format!(
            "x.onreadystatechange = () => {{ events.push('state'); retire({replace}); }};"
        ))
        .unwrap();
        vm.inner.receive_xhr(route, None);
        vm.inner.settle_tasks_and_reactions();
        check(&mut vm, "events.join() === 'state'");
        assert_eq!(vm.inner.xhr.rows.len(), usize::from(replace));
    }
}

#[test]
fn reopening_the_same_wrapper_preserves_the_error_sequence_and_new_send() {
    let (mut vm, route) = started("GET");
    vm.eval(
        r#"
        x.onloadend = () => events.push("loadend");
        x.onreadystatechange = () => {
            if (x.readyState === 4) {
                x.onreadystatechange = null;
                x.open("GET", "/next");
                x.send();
            }
        };
        "#,
    )
    .unwrap();
    vm.inner.receive_xhr(route, None);
    vm.inner.settle_tasks_and_reactions();
    check(
        &mut vm,
        "events.join() === 'error,loadend' && x.readyState === 1",
    );
    assert_eq!(vm.inner.pending_fetches.len(), 1);
    let FetchDestination::Xhr(next) = vm.inner.pending_fetches.values().next().unwrap() else {
        panic!("expected a new XHR send")
    };
    assert_eq!(next.target, route.target);
    assert_ne!(next.send, route.send);
    let row = &vm.inner.xhr.rows[&route.target];
    assert_eq!(row.machine.active_controller(), Some(next.send));
    assert!(row.routes.contains_key(&next.send));
    assert!(!row.routes.contains_key(&route.send));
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

#[test]
fn null_body_uses_received_bytes_for_binary_values() {
    for (method, status) in [("HEAD", 200), ("GET", 204)] {
        for (kind, check_value) in [
            (
                "arraybuffer",
                "x.response instanceof ArrayBuffer && x.response.byteLength===0",
            ),
            ("blob", "x.response instanceof Blob && x.response.size===0"),
        ] {
            let (mut vm, route) = started(method);
            vm.eval(&format!("x.responseType='{kind}'")).unwrap();
            let mut response = reply(None);
            response.status = status;
            vm.inner.receive_xhr(route, Some(response));
            vm.inner.settle_tasks_and_reactions();
            check(&mut vm, check_value);
            check(
                &mut vm,
                "var saved=x.response;try{x.open('TRACE','/')}catch(e){} saved===x.response",
            );
        }
    }
}

#[test]
fn valid_json_null_does_not_pin_the_response() {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    vm.inner.navigation.current_url = "http://example.com/".parse().unwrap();
    vm.eval(
        r#"
        var x=new XMLHttpRequest(),values=[];
        x.responseType="json";
        x.onload=()=>values.push(x.response);
        x.onreadystatechange=()=>{if(values.length && x.readyState===2)x.responseType="blob"};
        x.onloadstart=()=>{x.onloadstart=null;x.open("HEAD","/inner");x.send()};
        x.open("GET","/outer");x.send()
    "#,
    )
    .unwrap();
    let routes: Vec<_> = vm
        .inner
        .pending_fetches
        .drain()
        .map(|(_, d)| {
            let FetchDestination::Xhr(r) = d else {
                panic!()
            };
            r
        })
        .collect();
    vm.inner.pending_fetch_cors.clear();
    for head in [false, true] {
        let route = *routes.iter().find(|r| r.head == head).unwrap();
        vm.inner.receive_xhr(route, Some(reply(Some(b"null"))));
        vm.inner.settle_tasks_and_reactions();
    }
    check(
        &mut vm,
        "values.length===2 && values[0]===null && values[1] instanceof Blob && values[1].size===4",
    );
}

#[test]
fn response_pool_exhaustion_distinguishes_empty() {
    let mut vm = Vm::new();
    vm.inner.strings.simulate_full_pool();
    let intern = super::super::request_response::intern_response_string;
    assert!(intern(&mut vm.inner, &[1234, 2345, 3456], "capacity").is_err());
    assert_eq!(
        intern(&mut vm.inner, &[], "capacity").unwrap(),
        vm.inner.well_known.empty
    );
}

#[test]
fn xhr_json_getter_rejects_exhausted_keys_and_values() {
    for body in [r#""unseen-content-91234""#, r#"{"unseen-key-91234":42}"#] {
        let (mut vm, route) = started("GET");
        vm.eval("x.responseType='json'").unwrap();
        vm.inner
            .receive_xhr(route, Some(reply(Some(body.as_bytes()))));
        vm.inner.settle_tasks_and_reactions();
        vm.inner.strings.intern(body);
        vm.inner.strings.simulate_full_pool();
        check(&mut vm, "x.response===null && x.response===null");
    }
}

#[test]
fn replacement_during_loading_supersedes_close_and_done_once() {
    let (mut vm, route) = started("GET");
    vm.inner.receive_xhr(route, Some(reply(Some(b"payload"))));
    vm.inner.xhr.epoch = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(1));
    assert!(vm.inner.run_next_task());
    assert_eq!(
        vm.inner.xhr.rows[&route.target].machine.state(),
        super::State::Loading
    );
    for _ in 0..2 {
        vm.install_network_handle(std::rc::Rc::new(
            elidex_net::broker::NetworkHandle::mock_with_responses(vec![]),
        ));
    }
    vm.inner.settle_tasks_and_reactions();
    check(
        &mut vm,
        "events.join() === 'error' && x.readyState === 4 && x.responseText === ''",
    );
    assert!(vm.inner.xhr.routes_empty());
}

#[test]
fn replacement_error_cannot_follow_a_reopen_or_document_retirement() {
    for reopen in [true, false] {
        let (mut vm, _) = started("GET");
        vm.install_network_handle(std::rc::Rc::new(
            elidex_net::broker::NetworkHandle::mock_with_responses(vec![]),
        ));
        if reopen {
            vm.eval("x.open('GET','/next'); x.send()").unwrap();
        } else {
            vm.inner.take_and_cancel_pending_fetches();
        }
        vm.inner.settle_tasks_and_reactions();
        check(&mut vm, "events.length === 0 && x.readyState === 1");
        assert_eq!(vm.inner.pending_fetches.len(), usize::from(reopen));
    }
}

#[cfg(feature = "engine")]
#[test]
fn upload_reaches_the_live_send_before_the_response() {
    use elidex_net::{broker::spawn_network_process, NetClient, NetClientConfig, TransportConfig};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::time::{Duration, Instant};
    let broker = spawn_network_process(NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    }));
    for worker in [false, true] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url: url::Url = format!("http://{}/", listener.local_addr().unwrap())
            .parse()
            .unwrap();
        let mut vm = if worker {
            Vm::new_worker(
                String::new(),
                url.clone(),
                true,
                elidex_net::CredentialsMode::SameOrigin,
                elidex_plugin::EngineMode::BrowserCompat,
            )
        } else {
            let mut vm = Vm::new();
            vm.install_host_data(HostData::new());
            vm
        };
        vm.inner.navigation.current_url = url.clone();
        vm.install_network_handle(std::rc::Rc::new(broker.create_renderer_handle()));
        vm.eval(&format!(
            "var x = new XMLHttpRequest(), log=[]; x.open('POST','{url}'); x.timeout=10000;
             x.upload.onload=e=>log.push([e.loaded,e.total,e.lengthComputable].join());
             x.upload.onloadend=()=>log.push('end'); x.send('abc');"
        ))
        .unwrap();
        let (&id, FetchDestination::Xhr(route)) = vm.inner.pending_fetches.iter().next().unwrap()
        else {
            panic!()
        };
        let route = *route;
        let limit = Duration::from_secs(5);
        let deadline = Instant::now() + limit;
        listener.set_nonblocking(true).unwrap();
        let mut peer = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
                {
                    std::thread::yield_now();
                }
                Err(e) => panic!("{e}"),
            }
        };
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(limit)).unwrap();
        let mut input = BufReader::new(&peer);
        for line in input.by_ref().lines() {
            if line.unwrap().is_empty() {
                break;
            }
        }
        let mut buf = [0; 3];
        input.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"abc");
        loop {
            vm.inner.tick_network();
            if vm.eval("log.length===2").unwrap() == JsValue::Boolean(true) {
                check(&mut vm, "log.join()==='3,3,true,end'");
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(vm.inner.pending_fetches.contains_key(&id));
        assert!(vm.inner.pending_fetch_cors.contains_key(&id));
        check(&mut vm, "x.readyState === 1");
        peer.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .unwrap();
        while vm.inner.pending_fetches.contains_key(&id) {
            vm.inner.tick_network();
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        vm.inner.settle_tasks_and_reactions();
        assert!(!vm.inner.pending_fetch_cors.contains_key(&id));
        assert!(vm.inner.xhr.rows[&route.target].routes.is_empty());
        check(&mut vm, "x.status === 204");
    }
    broker.shutdown();
}

mod upload;
