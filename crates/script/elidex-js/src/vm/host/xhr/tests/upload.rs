use super::{check, HostData, Vm};

fn window() -> Vm {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    vm.inner.navigation.current_url = "http://example.com/".parse().unwrap();
    vm
}

#[test]
fn xhr_upload_prototype_survives_without_an_instance() {
    let mut vm = window();
    vm.eval("XMLHttpRequestUpload.prototype.marker=42; XMLHttpRequestUpload=null;")
        .unwrap();
    vm.inner.collect_garbage();
    check(&mut vm, "new XMLHttpRequest().upload.marker===42");
}

#[test]
fn xhr_upload_identity_and_brand() {
    let mut vm = window();
    check(
        &mut vm,
        "var x=new XMLHttpRequest(); typeof x.upload === 'object' && x.upload !== null",
    );
    vm.eval("var u=x.upload, hits=0; u.onprogress=()=>hits++; x.open('POST','/');")
        .unwrap();
    vm.inner.collect_garbage();
    check(
        &mut vm,
        r#"
        u.dispatchEvent(new Event('progress'));
        x.open('GET','/');
        hits===1 && u===x.upload && u!==new XMLHttpRequest().upload &&
        u instanceof XMLHttpRequestUpload && u instanceof XMLHttpRequestEventTarget &&
        Object.prototype.toString.call(u)==='[object XMLHttpRequestUpload]' &&
        Object.getPrototypeOf(XMLHttpRequestUpload)===XMLHttpRequestEventTarget
    "#,
    );
    for expression in [
        "new XMLHttpRequestUpload()",
        "XMLHttpRequestUpload()",
        "XMLHttpRequest.prototype.abort.call(u)",
        "Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype,'onreadystatechange').get.call(u)",
        "Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype,'upload').get.call(u)",
        "Object.getOwnPropertyDescriptor(XMLHttpRequestEventTarget.prototype,'onload').get.call(Object.create(u))",
    ] {
        check(&mut vm,&format!("try {{ {expression}; false }} catch(e) {{ e instanceof TypeError }}"));
    }
    vm.eval("u=null; XMLHttpRequestUpload=null;").unwrap();
    vm.inner.collect_garbage();
    check(&mut vm,"x.upload.dispatchEvent(new Event('progress')); hits===2 && new XMLHttpRequest().upload instanceof EventTarget");
}

#[test]
fn xhr_upload_preflight_for_simple_post() {
    use elidex_net::{broker::spawn_network_process, NetClient, NetClientConfig, TransportConfig};
    use std::io::{BufRead, BufReader, Write};
    use std::time::{Duration, Instant};
    let broker = spawn_network_process(NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    }));
    for (registration, expected, allow) in [
        (
            "x.upload.addEventListener('other',()=>{});",
            "OPTIONS",
            true,
        ),
        (
            "x.upload.onerror=()=>events.push('error');",
            "OPTIONS",
            false,
        ),
        (
            "x.upload.onload=()=>{}; x.upload.onload=null;",
            "POST",
            true,
        ),
        ("x.onloadstart=()=>{x.upload.onload=()=>{}};", "POST", true),
    ] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let mut vm = window();
        vm.install_network_handle(std::rc::Rc::new(broker.create_renderer_handle()));
        vm.eval(&format!("var x=new XMLHttpRequest(), events=[]; x.open('POST','{url}'); {registration} x.send('abc');")).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut methods = Vec::new();
        while !vm.inner.pending_fetches.is_empty() {
            assert!(Instant::now() < deadline);
            vm.inner.tick_network();
            match listener.accept() {
                Ok((mut peer, _)) => {
                    peer.set_nonblocking(false).unwrap();
                    peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                    let mut lines = BufReader::new(&peer).lines();
                    let line = lines.next().unwrap().unwrap();
                    let method = line.split_whitespace().next().unwrap();
                    if methods.is_empty() {
                        assert_eq!(method, expected);
                    }
                    methods.push(method.to_owned());
                    for line in lines {
                        if line.unwrap().is_empty() {
                            break;
                        }
                    }
                    let cors = if allow {
                        "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST\r\n"
                    } else {
                        ""
                    };
                    write!(
                        peer,
                        "HTTP/1.1 204 No Content\r\n{cors}Connection: close\r\n\r\n"
                    )
                    .unwrap();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::yield_now(),
                Err(e) => panic!("{e}"),
            }
        }
        if !allow {
            assert_eq!(methods, ["OPTIONS"]);
            check(
                &mut vm,
                "x.status===0 && x.readyState===4 && events.join()==='error'",
            );
        } else {
            if expected == "OPTIONS" {
                assert_eq!(methods, ["OPTIONS", "POST"]);
            } else {
                assert_eq!(methods, ["POST"]);
            }
            check(&mut vm, "x.status===204");
        }
    }
    broker.shutdown();
}

use super::{FetchDestination, JsValue};
use elidex_net::broker::{NetworkHandle, UploadProgress};
use std::rc::Rc;

fn mock() -> (Vm, Rc<NetworkHandle>) {
    let mut vm = window();
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    vm.install_network_handle(handle.clone());
    (vm, handle)
}

#[test]
fn xhr_upload_listener_snapshot() {
    for (setup, body, expected) in [
        ("x.upload.onload=()=>{};", "null", false),
        ("x.upload.onload=()=>{};", "''", true),
        ("x.upload.addEventListener('custom',f,true);", "'a'",true),
        ("x.upload.addEventListener('custom',f); x.upload.removeEventListener('custom',f);", "'a'",false),
        ("x.upload.addEventListener('custom',f,{once:true}); x.upload.dispatchEvent(new Event('custom'));", "'a'",false),
        ("var c=new AbortController(); x.upload.addEventListener('custom',f,{signal:c.signal}); c.abort();", "'a'",false),
        ("x.onloadstart=()=>{x.upload.onload=f};", "'a'",false),
        ("x.upload.onload=f; x.onloadstart=()=>{x.upload.onload=null};", "'a'",true),
        ("", "{toString(){x.upload.onload=f; return 'a'}}",true),
    ] {
        let (mut vm,handle)=mock();
        vm.eval(&format!("var x=new XMLHttpRequest(),f=()=>{{}}; x.open('POST','/'); {setup} x.send({body})")).unwrap();
        let requests=handle.drain_recorded_requests();
        assert_eq!(requests.len(),1);
        assert_eq!(requests[0].use_cors_preflight,expected,"{setup} {body}");
    }
}

#[test]
fn nested_upload_response_waits_for_end() {
    let (mut vm, _) = mock();
    let drain = vm.inner.create_native_function("drain", |ctx, _, _| {
        ctx.vm.tick_network();
        assert!(ctx.vm.pending_fetches.is_empty());
        assert!(!ctx.vm.pending_tasks.iter().any(|task| matches!(
            task,
            crate::vm::host::pending_tasks::PendingTask::Xhr(super::Task::Done(_))
        )));
        Ok(JsValue::Undefined)
    });
    vm.set_global("drain", JsValue::Object(drain));
    vm.eval(
        r#"
        var x=new XMLHttpRequest(), log=[];
        x.open("POST","/");
        x.upload.onprogress=()=>{log.push("progress"); drain()};
        x.upload.onload=()=>log.push("load");
        x.upload.onloadend=()=>log.push("end");
        x.upload.onerror=()=>log.push("upload error");
        x.onerror=()=>log.push("error");
        x.send("abc");
    "#,
    )
    .unwrap();
    let (&key, FetchDestination::Xhr(route)) = vm.inner.pending_fetches.iter().next().unwrap()
    else {
        panic!()
    };
    let route = *route;
    vm.inner.xhr.epoch = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
    vm.inner.receive_upload(
        route,
        key,
        UploadProgress {
            sent: 3,
            complete: true,
        },
    );
    check(&mut vm, "log.join()==='progress,progress,load,end,error'");
    vm.inner.settle_tasks_and_reactions();
    assert!(vm.inner.xhr.routes_empty());
}

#[test]
fn xhr_upload_abort_in_terminal_progress_continues_the_sequence() {
    let (mut vm, _) = mock();
    vm.eval(r#"
        var x=new XMLHttpRequest(), log=[];
        x.open("POST","/");
        for(const name of ["loadstart","progress","abort","load","loadend"]) {
            x.upload.addEventListener(name,e=>log.push([e.type,e.loaded,e.total,e.lengthComputable].join()));
        }
        x.onabort=()=>log.push("xhr");
        x.upload.onprogress=()=>x.abort();
        x.send("");
    "#).unwrap();
    let (&key, FetchDestination::Xhr(route)) = vm.inner.pending_fetches.iter().next().unwrap()
    else {
        panic!()
    };
    vm.inner.receive_upload(
        *route,
        key,
        UploadProgress {
            sent: 0,
            complete: true,
        },
    );
    check(&mut vm,"log.join('|')==='loadstart,0,0,false|progress,0,0,false|xhr|load,0,0,false|loadend,0,0,false'");
}

#[test]
fn xhr_upload_failure_order_and_early_abort() {
    for abort in [true, false] {
        let (mut vm, handle) = mock();
        vm.eval(
            r#"
            var x=new XMLHttpRequest(), log=[], u=x.upload;
            x.open('POST','/');
            x.onloadstart=()=>log.push('start');
            x.onreadystatechange=()=>log.push(x.readyState);
            for(const name of ['abort','error','loadend']) {
                u.addEventListener(name,e=>log.push('u'+e.type+e.loaded+e.total));
                x.addEventListener(name,e=>log.push(e.type));
            }
        "#,
        )
        .unwrap();
        if abort {
            vm.eval("u.onloadstart=()=>{ log.push('u'); x.abort() }; x.send('a')")
                .unwrap();
            assert!(handle.drain_recorded_requests().is_empty());
            check(
                &mut vm,
                "log.join()==='start,u,4,uabort00,uloadend00,abort,loadend' && x.readyState===0",
            );
        } else {
            vm.eval("u.onloadstart=()=>log.push('u'); x.send('a')")
                .unwrap();
            vm.inner.tick_network();
            check(
                &mut vm,
                "log.join()==='start,u,4,uerror00,uloadend00,error,loadend'",
            );
        }
    }
}

#[test]
fn xhr_upload_null_body_in_nested_sends() {
    for reverse in [true, false] {
        let (mut vm, handle) = mock();
        vm.eval(
            r#"
            var x=new XMLHttpRequest(), log=[];
            x.open('POST','/outer');
            x.onloadstart=()=>{
                x.onloadstart=null;
                x.upload.onload=e=>log.push(e.total);
                x.open('POST','/inner'); x.send('a');
            };
            x.send(null);
        "#,
        )
        .unwrap();
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].use_cors_preflight);
        assert!(!requests[1].use_cors_preflight);
        let mut routes: Vec<_> = vm
            .inner
            .pending_fetches
            .iter()
            .map(|(&key, d)| {
                let FetchDestination::Xhr(r) = d else {
                    panic!()
                };
                (key, *r)
            })
            .collect();
        routes.sort_by_key(|(_, r)| r.send);
        if reverse {
            routes.reverse();
        }
        for (key, r) in routes {
            vm.inner.receive_upload(
                r,
                key,
                UploadProgress {
                    sent: usize::from(r.send == 2),
                    complete: true,
                },
            );
        }
        check(
            &mut vm,
            if reverse {
                "log.join()==='1,0'"
            } else {
                "log.join()==='0,1'"
            },
        );
    }
}

#[test]
fn xhr_upload_rechecks_before_end() {
    for close in [false, true] {
        let (mut vm, _) = mock();
        let retire = vm.inner.create_native_function("retire", |ctx, _, args| {
            if args.first() == Some(&JsValue::Boolean(true)) {
                ctx.vm.worker_closing.set();
            } else {
                ctx.vm
                    .install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![])));
            }
            Ok(JsValue::Undefined)
        });
        vm.set_global("retire", JsValue::Object(retire));
        vm.eval(&format!(
            r#"
            var x=new XMLHttpRequest(), log=[];
            x.open("POST","/");
            x.upload.onprogress=()=>{{ log.push("progress"); retire({close}); }};
            x.upload.onload=()=>log.push("load");
            x.upload.onloadend=()=>log.push("end");
            x.upload.onerror=()=>log.push("error");
            x.send("abc");
        "#
        ))
        .unwrap();
        let (&key, FetchDestination::Xhr(route)) = vm.inner.pending_fetches.iter().next().unwrap()
        else {
            panic!()
        };
        let route = *route;
        vm.inner.xhr.epoch = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
        vm.inner.receive_upload(
            route,
            key,
            UploadProgress {
                sent: 3,
                complete: true,
            },
        );
        check(&mut vm, "log.join()==='progress'");
        if !close {
            vm.inner.settle_tasks_and_reactions();
            check(&mut vm, "log.join()==='progress,error,end'");
        }
    }
}

#[test]
fn xhr_upload_timeout_before_and_after_completion() {
    for complete in [false, true] {
        let (mut vm, _) = mock();
        vm.eval(
            r#"
            var x=new XMLHttpRequest(), log=[];
            x.open('POST','/'); x.timeout=10000;
            x.upload.ontimeout=()=>log.push('upload timeout');
            x.upload.onload=()=>log.push('load');
            x.upload.onloadend=()=>log.push('end');
            x.ontimeout=()=>log.push('timeout');
            x.send("abc");
        "#,
        )
        .unwrap();
        let (&key, FetchDestination::Xhr(route)) = vm.inner.pending_fetches.iter().next().unwrap()
        else {
            panic!()
        };
        let route = *route;
        if complete {
            vm.inner.receive_upload(
                route,
                key,
                UploadProgress {
                    sent: 3,
                    complete: true,
                },
            );
        }
        let timer = vm.inner.xhr.rows[&route.target]
            .machine
            .timers()
            .next()
            .unwrap();
        vm.inner.fire_xhr_timer(route, timer);
        vm.inner.tick_network();
        check(
            &mut vm,
            if complete {
                "log.join()==='load,end,timeout'"
            } else {
                "log.join()==='upload timeout,end,timeout'"
            },
        );
    }
}

#[test]
fn upload_only_listener_does_not_keep_xhr_alive() {
    let (mut vm, _) = mock();
    vm.eval("var x=new XMLHttpRequest(), u=x.upload; u.onload=()=>{}; x.open('POST','/'); x.send('abc'); x=null;").unwrap();
    vm.inner.collect_garbage();
    assert!(vm.inner.xhr.rows.is_empty());
    assert!(vm.inner.pending_fetches.is_empty());
    check(&mut vm, "typeof u.onload==='function'");
}

#[test]
fn xhr_upload_owner_retired_during_progress() {
    use elidex_net::broker::{spawn_network_process, NetworkRoot};
    thread_local! {
        static OWNER: std::cell::RefCell<Option<NetworkRoot>> = const { std::cell::RefCell::new(None) };
    }
    let broker = spawn_network_process(elidex_net::NetClient::default());
    for wait in [false, true] {
        let mut vm = window();
        let (owner, client) = broker.create_root();
        OWNER.with(|slot| slot.replace(Some(owner)));
        vm.install_network_handle(Rc::new(client));
        let retire = vm.inner.create_native_function("retire", |ctx, _, args| {
            if args.first() == Some(&JsValue::Boolean(true)) {
                let (key, FetchDestination::Xhr(route)) =
                    ctx.vm.pending_fetches.drain().next().unwrap()
                else {
                    panic!()
                };
                ctx.vm.pending_fetch_cors.remove(&key);
                ctx.vm.receive_xhr(route, Some(super::reply(Some(b"old"))));
            }
            OWNER.with(|slot| slot.borrow().as_ref().unwrap().end());
            Ok(JsValue::Undefined)
        });
        vm.set_global("retire", JsValue::Object(retire));
        vm.eval(&format!(
            r#"
            var x=new XMLHttpRequest(), log=[];
            x.open("POST","http://127.0.0.1:1/");
            x.upload.onprogress=()=>{{ log.push("progress"); if(log.length===1) retire({wait}); }};
            x.upload.onload=()=>log.push("load");
            x.upload.onloadend=()=>log.push("end");
            x.onload=()=>log.push("response");
            x.send("abc");
        "#
        ))
        .unwrap();
        let (&key, FetchDestination::Xhr(route)) = vm.inner.pending_fetches.iter().next().unwrap()
        else {
            panic!()
        };
        let route = *route;
        vm.inner.xhr.epoch = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
        vm.inner.receive_upload(
            route,
            key,
            UploadProgress {
                sent: 3,
                complete: true,
            },
        );
        check(&mut vm, "log.join()==='progress'");
        if wait {
            assert!(vm.inner.xhr.routes_empty());
        }
        OWNER.with(|slot| slot.take());
    }
    broker.shutdown();
}

#[test]
fn xhr_upload_http_handoff_of_outer_null_post() {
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
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut vm = window();
    vm.inner.navigation.current_url = format!("http://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    vm.install_network_handle(Rc::new(broker.create_renderer_handle()));
    vm.eval(
        r#"
        var x=new XMLHttpRequest(), log=[];
        x.open('POST','/outer');
        x.onloadstart=()=>{
            x.onloadstart=null;
            x.upload.onloadend=e=>log.push([e.loaded,e.total,e.lengthComputable].join());
            x.open('POST','/inner'); x.send('a');
        };
        x.send(null);
    "#,
    )
    .unwrap();
    let limit = Duration::from_secs(5);
    let deadline = Instant::now() + limit;
    let mut paths = Vec::new();
    while !vm.inner.pending_fetches.is_empty() {
        assert!(Instant::now() < deadline);
        vm.inner.tick_network();
        match listener.accept() {
            Ok((mut peer, _)) => {
                peer.set_nonblocking(false).unwrap();
                peer.set_read_timeout(Some(limit)).unwrap();
                let mut reader = BufReader::new(&peer);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(line.starts_with("POST "));
                let path = line.split_whitespace().nth(1).unwrap();
                for field in reader.by_ref().lines() {
                    if field.unwrap().is_empty() {
                        break;
                    }
                }
                if path == "/inner" {
                    let mut byte = [0];
                    reader.read_exact(&mut byte).unwrap();
                    assert_eq!(&byte, b"a");
                }
                paths.push(path.to_owned());
                peer.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                    .unwrap();
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::yield_now(),
            Err(e) => panic!("{e}"),
        }
    }
    paths.sort();
    assert_eq!(paths, ["/inner", "/outer"]);
    check(&mut vm, "log.sort().join('|')==='0,0,false|1,1,true'");
    drop(vm);
    broker.shutdown();
}

#[test]
fn xhr_upload_deferred_success_and_abort() {
    for abort in [false, true] {
        let mut vm = window();
        let url = vm.inner.navigation.current_url.clone();
        let response = elidex_net::Response {
            status: 200,
            headers: Vec::new(),
            body: bytes::Bytes::from_static(b"reply"),
            url: url.clone(),
            version: elidex_net::HttpVersion::H1,
            url_list: vec![url.clone()],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
            checked_cors: None,
        };
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            url,
            Ok(response),
        )])));
        let drain = vm.inner.create_native_function("drain", |ctx, _, _| {
            ctx.vm.tick_network();
            assert!(ctx.vm.pending_fetches.is_empty());
            assert!(ctx.vm.pending_tasks.is_empty());
            Ok(JsValue::Undefined)
        });
        vm.set_global("drain", JsValue::Object(drain));
        vm.eval(&format!(
            r#"
            var x=new XMLHttpRequest(), log=[];
            x.open('POST','/');
            x.upload.onprogress=()=>{{
                log.push('progress');
                if(log.length===1) {{ drain(); if({abort}) x.abort(); }}
            }};
            x.upload.onload=()=>log.push('load');
            x.upload.onabort=()=>log.push('abort');
            x.onload=()=>log.push(x.responseText);
            x.send('abc');
        "#
        ))
        .unwrap();
        let (&key, FetchDestination::Xhr(route)) = vm.inner.pending_fetches.iter().next().unwrap()
        else {
            panic!()
        };
        let route = *route;
        vm.inner.xhr.epoch = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
        vm.inner.receive_upload(
            route,
            key,
            UploadProgress {
                sent: 3,
                complete: true,
            },
        );
        if abort {
            assert!(vm.inner.pending_tasks.is_empty());
        }
        vm.inner.settle_tasks_and_reactions();
        assert!(vm.inner.xhr.routes_empty());
        check(
            &mut vm,
            if abort {
                "log.join()==='progress,abort' && x.status===0"
            } else {
                "log.join()==='progress,progress,load,reply' && x.status===200"
            },
        );
    }
}
