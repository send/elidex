//! XMLHttpRequest §3. Exercise the actual JS entry points and broker tasks.
#![cfg(all(feature = "engine", feature = "compat-webapi"))]
use super::super::{host_data::HostData, Vm};
use super::tests_abort::eval_bool;
use super::tests_async_fetch::{drain, mock_vm, ok_response};

const URL: &str = "http://example.com/resource";

fn fixture() -> Vm {
    let mut response = ok_response(URL, r#"{"answer":42}"#);
    response.headers.extend([
        ("content-length".into(), "13".into()),
        ("set-cookie".into(), "private=value".into()),
        ("x-check".into(), "one".into()),
        ("x-check".into(), "two".into()),
    ]);
    let mut vm = mock_vm(vec![(response.url.clone(), Ok(response))]);
    vm.install_host_data(HostData::new());
    vm
}

fn finish(vm: &mut Vm) {
    drain(vm);
    vm.inner.settle_tasks_and_reactions();
    assert!(vm.inner.pending_fetches.is_empty());
    assert!(vm.inner.pending_fetch_cors.is_empty());
    assert!(vm.inner.timer_queue.is_empty());
}

#[test]
fn xhr_interfaces_and_conversions() {
    let mut vm = fixture();
    assert!(eval_bool(
        &mut vm,
        r#"
        var x = new XMLHttpRequest();
        var d = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, "DONE");
        x instanceof XMLHttpRequestEventTarget && x instanceof EventTarget &&
        x.readyState === 0 && x.status === 0 && x.responseText === "" &&
        x.open.length === 2 && x.send.length === 0 && x.DONE === 4 &&
        XMLHttpRequest.DONE === 4 && d.enumerable && !d.writable && !d.configurable
    "#
    ));
    assert!(eval_bool(
        &mut vm,
        r#"
        function errorName(f){try {f()} catch(e){return e.name}}
        var count = 0, arg = {toString(){count++;return "GET"}};
        errorName(()=>new XMLHttpRequestEventTarget()) === "TypeError" &&
        errorName(()=>x.open.call({},arg,"/")) === "TypeError" && count === 0 &&
        errorName(()=>x.open("GET","/",undefined)) === "InvalidAccessError" &&
        errorName(()=>x.open("TRACE","/")) === "SecurityError" &&
        errorName(()=>x.setRequestHeader("a","\u0100")) === "TypeError" &&
        errorName(()=>x.send()) === "InvalidStateError"
    "#
    ));
    assert!(eval_bool(
        &mut vm,
        r"
        x.timeout = -1;
        var a = x.timeout;
        x.timeout = 4294967296;
        var b = x.timeout;
        x.timeout = 1.9;
        a === 4294967295 && b === 0 && x.timeout === 1
    "
    ));
}

#[test]
fn xhr_text_events_and_filtered_headers() {
    let mut vm = fixture();
    assert!(eval_bool(
        &mut vm,
        r#"
        var x = new XMLHttpRequest(), log = [], size = 0;
        x.onreadystatechange = () => log.push(x.readyState);
        x.onloadstart = () => log.push("start");
        x.addEventListener("load", e => {
            if(e.lengthComputable && e.total === e.loaded && e.target === x) size=e.loaded;
            log.push("load");
        });
        x.onloadend = () => log.push("end");
        x.open("GET","/resource");
        x.timeout=60000;
        x.send();
        log.join() === "1,start"
    "#
    ));
    finish(&mut vm);
    assert!(eval_bool(
        &mut vm,
        r#"
        ["1,start,2,3,4,load,end","1,start,2,4,load,end"].includes(log.join()) && size === 13 &&
        x.responseURL === "http://example.com/resource" &&
        x.status === 200 && x.response === '{"answer":42}' &&
        x.responseText === x.response && x.getResponseHeader("X-CHECK") === "one, two" &&
        x.getResponseHeader("Set-Cookie") === null &&
        x.getAllResponseHeaders().indexOf("private") === -1
    "#
    ));
}

#[test]
fn xhr_response_cache_traces_its_value() {
    for (kind, check) in [
        ("json", "x.response.answer === 42"),
        ("blob", "x.response.size === 13"),
        ("arraybuffer", "x.response.byteLength === 13"),
    ] {
        let mut vm = fixture();
        vm.eval(&format!("var x = new XMLHttpRequest(); x.open('GET','/resource'); x.responseType='{kind}'; x.send()")).unwrap();
        finish(&mut vm);
        assert!(eval_bool(&mut vm, check), "{kind}");
        vm.eval("x.response.marker=17").unwrap();
        vm.inner.collect_garbage();
        assert!(eval_bool(
            &mut vm,
            "x.response.marker === 17 && x.response === x.response"
        ));
        assert!(eval_bool(
            &mut vm,
            r#"
            x.responseType="unknown";
            var threw = false;
            try { x.responseType = "text"; } catch(e) { threw = e.name === "InvalidStateError"; }
            x.open("GET","/next");
            threw && x.response === null
        "#
        ));
    }
}

#[test]
fn xhr_abort_and_reopen_in_listener() {
    let mut vm = fixture();
    vm.eval(
        r#"
        var x = new XMLHttpRequest(), log=[];
        x.onabort = () => log.push(x.readyState);
        x.onloadend = () => log.push("end");
        x.open("GET","/resource"); x.timeout=60000; x.send(); x.abort();
    "#,
    )
    .unwrap();
    finish(&mut vm);
    assert!(eval_bool(
        &mut vm,
        "log.join() === '4,end' && x.readyState === 0"
    ));
    let mut vm = fixture();
    vm.eval(
        r#"
        var x = new XMLHttpRequest(), count = 0;
        x.onreadystatechange = () => {if(x.readyState === 2) x.open("GET","/next")};
        x.onloadend = () => count++;
        x.open("GET","/resource"); x.send();
    "#,
    )
    .unwrap();
    finish(&mut vm);
    assert!(eval_bool(
        &mut vm,
        "count === 0 && x.readyState === 1 && x.status === 0"
    ));
}

#[test]
fn xhr_listener_lifetime() {
    for (listener, expected) in [("load", 1), ("loadstart", 0)] {
        let mut vm = fixture();
        vm.eval(&format!(
            r#"
            var seen=0;
            function mark(){{seen++}}
            var x=new XMLHttpRequest();
            x.addEventListener("{listener}", mark);
            x.open("GET","/resource"); x.send(); x=null;
        "#
        ))
        .unwrap();
        vm.inner.collect_garbage();
        assert_eq!(vm.inner.xhr.keys().count(), expected, "{listener}");
        finish(&mut vm);
        assert!(eval_bool(&mut vm, "seen === 1"));
        vm.inner.collect_garbage();
        assert_eq!(vm.inner.xhr.keys().count(), 0);
    }
}

#[test]
fn xhr_exposure_and_worker_url() {
    use elidex_net::CredentialsMode;
    use elidex_plugin::EngineMode;
    let absent =
        "typeof XMLHttpRequest === 'undefined' && typeof XMLHttpRequestEventTarget === 'undefined'";
    for mode in [EngineMode::BrowserCore, EngineMode::App] {
        assert!(eval_bool(&mut Vm::new_with_mode(mode), absent));
    }
    let mut sw = Vm::new_service_worker(
        "https://example.com/".parse().unwrap(),
        "https://example.com/sw.js".parse().unwrap(),
        true,
        CredentialsMode::SameOrigin,
        EngineMode::BrowserCompat,
    );
    assert!(eval_bool(&mut sw, absent));
    let mut vm = Vm::new_worker(
        String::new(),
        "https://example.com/app/main.js".parse().unwrap(),
        true,
        CredentialsMode::SameOrigin,
        EngineMode::BrowserCompat,
    );
    let r = ok_response("https://example.com/app/data", "worker");
    vm.install_network_handle(std::rc::Rc::new(
        elidex_net::broker::NetworkHandle::mock_with_responses(vec![(r.url.clone(), Ok(r))]),
    ));
    assert!(eval_bool(
        &mut vm,
        r#"
        var x=new XMLHttpRequest();
        x.open("GET","data"); x.responseType="document"; x.send();
        !("responseXML" in x) && x.responseType === ""
    "#
    ));
    finish(&mut vm);
    assert!(eval_bool(
        &mut vm,
        "x.responseType='document'; x.responseType='unknown'; x.responseText === 'worker'"
    ));
}

#[test]
fn xhr_request_body_and_credentials() {
    for (open, body, expected) in [
        (
            "'http://user:password@example.com/resource'",
            "'abc'",
            "abc",
        ),
        (
            "'/resource',true,'usr','pwd'",
            "new Uint8Array([1,65,66,3]).subarray(1,3)",
            "AB",
        ),
        ("'/resource'", "new URLSearchParams('a=é')", "a=%C3%A9"),
        ("'/resource'", "new Blob(['text'])", "text"),
        ("'/resource'", "new Uint8Array([65,66]).buffer", "AB"),
    ] {
        let mut vm = Vm::new();
        vm.install_host_data(HostData::new());
        vm.inner.navigation.current_url = URL.parse().unwrap();
        let mut r = ok_response(URL, "challenge");
        r.status = 401;
        r.headers
            .push(("www-authenticate".into(), "Basic realm=\"test\"".into()));
        let handle = std::rc::Rc::new(elidex_net::broker::NetworkHandle::mock_with_responses(
            vec![(r.url.clone(), Ok(r))],
        ));
        vm.install_network_handle(handle.clone());
        vm.eval(&format!(
            r#"
            var x=new XMLHttpRequest();
            x.open("POST",{open}); x.withCredentials=true;
            x.setRequestHeader("Content-Type","text/plain;charset=ascii");
            x.setRequestHeader("X-Test","a"); x.setRequestHeader("x-test","b");
            x.send({body});
        "#
        ))
        .unwrap();
        finish(&mut vm);
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.url.as_str(), URL);
        assert_eq!(request.body.as_ref(), expected.as_bytes());
        assert_eq!(request.credentials, elidex_net::CredentialsMode::Include);
        let field = |name: &str| {
            request
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(field("authorization"), None);
        assert_eq!(field("x-test"), Some("a, b"));
        assert_eq!(
            field("content-type"),
            Some(
                if body == "'abc'" || body.starts_with("new URLSearchParams") {
                    "text/plain;charset=UTF-8"
                } else {
                    "text/plain;charset=ascii"
                }
            )
        );
        assert!(eval_bool(
            &mut vm,
            "x.status === 401 && x.responseURL === 'http://example.com/resource'"
        ));
    }
}

#[test]
fn xhr_disconnected_client_is_asynchronous() {
    let mut vm = super::tests_abort::new_vm();
    assert!(eval_bool(
        &mut vm,
        r#"
        var x=new XMLHttpRequest(),log=[];
        x.onerror=e=>log.push(e.loaded,e.total);
        x.onloadend=()=>log.push("end");
        x.open("GET","http://example.com/"); x.send();
        log.length===0 && x.readyState===1
    "#
    ));
    finish(&mut vm);
    assert!(eval_bool(
        &mut vm,
        "log.join() === '0,0,end' && x.status === 0 && x.readyState===4"
    ));
}

#[test]
fn xhr_active_listener_roots_and_release() {
    for event in [
        "readystatechange",
        "progress",
        "abort",
        "error",
        "load",
        "timeout",
        "loadend",
    ] {
        let mut vm = fixture();
        vm.eval(&format!(
            r#"
            var x=new XMLHttpRequest();
            x.open("GET","/resource");
            x.on{event}=function(){{}};
            x.send(); x=null;
        "#
        ))
        .unwrap();
        vm.inner.collect_garbage();
        assert_eq!(vm.inner.xhr.keys().count(), 1, "{event}");
        finish(&mut vm);
        vm.inner.collect_garbage();
        assert_eq!(vm.inner.xhr.keys().count(), 0, "{event}");
    }
}

#[test]
fn xhr_gc_during_reader_and_handle_swap() {
    for swap in [false, true] {
        let mut vm = fixture();
        vm.eval(&format!("var swap={swap}")).unwrap();
        vm.eval(
            r#"
            var calls=0,x=new XMLHttpRequest();
            x.onreadystatechange=()=>{
                if(x.readyState===2){
                    x.onreadystatechange=null;
                    if(!swap) x.onload=null;
                    x=null;
                }
            };
            x.open("GET","/resource");
            x.onload=()=>calls++;
            x.timeout=60000; x.send();
        "#,
        )
        .unwrap();
        vm.tick_network();
        assert!(!vm.inner.pending_tasks.is_empty());
        if swap {
            vm.install_network_handle(std::rc::Rc::new(
                elidex_net::broker::NetworkHandle::mock_with_responses(vec![]),
            ));
        }
        vm.inner.collect_garbage();
        // XHR §3.2 retains the load listener until the error task runs.
        assert_eq!(vm.inner.xhr.keys().count(), usize::from(swap));
        finish(&mut vm);
        vm.inner.collect_garbage();
        assert_eq!(vm.inner.xhr.keys().count(), 0);
        assert!(eval_bool(&mut vm, "calls===0"));
    }
}

#[test]
fn xhr_and_fetch_cancellation_are_independent() {
    let mut vm = fixture();
    vm.eval(
        r#"
        var x=new XMLHttpRequest(), body="";
        x.open("GET","/unrelated"); x.send();
        fetch("/resource").then(r=>r.text()).then(t=>body=t);
        x.abort();
    "#,
    )
    .unwrap();
    finish(&mut vm);
    assert!(eval_bool(
        &mut vm,
        r#"x.readyState===0 && body==='{"answer":42}'"#
    ));
}

#[test]
fn xhr_cross_origin_wildcard_is_not_a_credentialed_response() {
    for credentials in [false, true] {
        let mut r = ok_response("http://elsewhere.example/item", "payload");
        r.headers
            .push(("access-control-allow-origin".into(), "*".into()));
        r.headers.extend([
            ("access-control-expose-headers".into(), "*".into()),
            ("x-marker".into(), "visible".into()),
            ("set-cookie".into(), "secret".into()),
        ]);
        let mut vm = mock_vm(vec![(r.url.clone(), Ok(r))]);
        vm.install_host_data(HostData::new());
        vm.eval(&format!(
            r#"
            var x=new XMLHttpRequest();
            x.open("GET","http://elsewhere.example/item");
            x.withCredentials={credentials};
            x.send();
        "#
        ))
        .unwrap();
        finish(&mut vm);
        assert!(eval_bool(
            &mut vm,
            if credentials {
                "x.status===0 && x.responseText===''"
            } else {
                "x.status===200 && x.responseText==='payload' && x.getResponseHeader('x-marker')==='visible' && x.getResponseHeader('set-cookie')===null"
            }
        ));
    }
}

#[test]
fn xhr_response_checkpoint_precedes_reader() {
    let mut vm = fixture();
    vm.eval(
        r#"
        var x=new XMLHttpRequest(),log=[];
        x.onreadystatechange=()=>{
            if(x.readyState===2) Promise.resolve().then(()=>log.push(x.readyState));
        };
        x.onload=()=>log.push(x.readyState);
        x.open("GET","/resource"); x.send();
    "#,
    )
    .unwrap();
    finish(&mut vm);
    assert!(eval_bool(&mut vm, "log.join()==='2,4'"));
}

fn pump(vm: &mut Vm, worker: bool) {
    if worker {
        vm.inner.pump_once();
    } else {
        vm.inner.deliver_arrivals();
    }
}

fn realm(worker: bool) -> Vm {
    if worker {
        Vm::new_worker(
            String::new(),
            URL.parse().unwrap(),
            true,
            elidex_net::CredentialsMode::SameOrigin,
            elidex_plugin::EngineMode::BrowserCompat,
        )
    } else {
        let mut vm = Vm::new();
        vm.install_host_data(HostData::new());
        vm.inner.navigation.current_url = URL.parse().unwrap();
        vm
    }
}

#[test]
fn xhr_pumps_deliver_checkpoints_and_release_routes() {
    for worker in [false, true] {
        for failure in [false, true] {
            let mut vm = realm(worker);
            vm.inner.xhr.done_first = true;
            vm.inner.xhr.reader_failure = failure;
            let a = ok_response(URL, "data");
            let b = ok_response("http://example.com/second", "second");
            vm.install_network_handle(std::rc::Rc::new(
                elidex_net::broker::NetworkHandle::mock_with_responses(vec![
                    (a.url.clone(), Ok(a)),
                    (b.url.clone(), Ok(b)),
                ]),
            ));
            vm.eval(r#"
                var events=[],x=new XMLHttpRequest(),y=new XMLHttpRequest();
                x.open("GET","/resource"); x.responseType="arraybuffer"; x.timeout=10000;
                x.onreadystatechange=()=>{if(x.readyState===2){
                    events.push("a");
                    x.timeout=1;
                    Promise.resolve().then(()=>events.push("micro"));
                }};
                y.open("HEAD","/second");
                y.onload=()=>{events.push("b");globalThis.checkpoint=events.join()};
                x.onerror=()=>events.push("error");
                x.ontimeout=()=>events.push("timeout");
                x.onload=()=>events.push(x.response instanceof ArrayBuffer && x.response.byteLength===4?"load":"bad");
                x.send();y.send();
            "#).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(3));
            pump(&mut vm, worker);
            if worker {
                let checkpoint = vm.inner.strings.intern("a,micro,b");
                assert_eq!(
                    vm.get_global("checkpoint"),
                    Some(super::super::value::JsValue::String(checkpoint))
                );
                assert!(!vm.inner.pending_tasks.is_empty());
                assert!(!vm.inner.xhr.routes_empty());
                assert!(vm.inner.next_timer_deadline().unwrap() <= std::time::Instant::now());
                pump(&mut vm, true);
            }
            let expected = if failure { "error" } else { "load" };
            assert!(eval_bool(&mut vm,&format!("events.join()==='a,micro,b,{expected}' && x.readyState===4 && y.readyState===4")), "worker={worker} failure={failure} {:?}",vm.eval("events.join()"));
            assert!(vm.inner.pending_fetches.is_empty());
            assert!(vm.inner.pending_fetch_cors.is_empty());
            assert!(vm.inner.next_timer_deadline().is_none());
            assert!(vm.inner.xhr.routes_empty());
        }
    }
}

#[test]
fn xhr_pumps_wake_for_disconnect_without_other_work() {
    for worker in [false, true] {
        let mut vm = realm(worker);
        assert!(!vm.has_deliveries());
        vm.eval("var x=new XMLHttpRequest(),errors=[];x.onerror=()=>errors.push('error');x.onloadend=()=>errors.push('end');x.open('GET','/resource');x.send();if(errors.length)throw Error('sync')").unwrap();
        assert!(vm.has_deliveries());
        assert!(vm.inner.next_timer_deadline().is_none());
        pump(&mut vm, worker);
        if worker {
            pump(&mut vm, true);
        }
        assert!(!vm.has_deliveries());
        assert!(eval_bool(
            &mut vm,
            "errors.join()==='error,end' && x.status===0 && x.readyState===4"
        ));
        assert!(vm.inner.xhr.routes_empty());
    }
}

#[test]
fn xhr_missing_setter_arguments_and_header_groups() {
    let mut vm = fixture();
    assert!(eval_bool(
        &mut vm,
        r#"
        var x=new XMLHttpRequest();
        x.timeout=42;x.withCredentials=true;x.responseType="blob";
        for(const key of ["timeout","withCredentials","responseType"]){
            const d=Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype,key);
            if(d.get.length!==0||d.set.length!==1) throw Error(key);
            d.set.call(x);
        }
        var h=new Headers([["Z",""],["_","a"],["z","b"],["Set-Cookie","one"],["set-cookie","two"]]);
        var entries=[]; h.forEach((v,k)=>entries.push(k+":"+v));
        x.timeout===0 && !x.withCredentials && x.responseType==="blob" &&
        h.get("z")===", b" && h.get("set-cookie")==="one, two" &&
        entries.join("|")==="_:a|set-cookie:one|set-cookie:two|z:, b"
    "#
    ));
}

#[test]
fn xhr_and_fetch_share_file_body() {
    for call in [
        "x.send(file)",
        "fetch('/resource',{method:'POST',body:file})",
    ] {
        let mut vm = realm(false);
        let r = ok_response(URL, "ok");
        let handle = std::rc::Rc::new(elidex_net::broker::NetworkHandle::mock_with_responses(
            vec![(r.url.clone(), Ok(r))],
        ));
        vm.install_network_handle(handle.clone());
        vm.eval(
            r#"
            var file=new File(["payload"],"name",{type:"text/custom"});
            file.toString=()=>{throw Error("File conversion")};
            var x=new XMLHttpRequest();
            x.open("POST","/resource");
        "#,
        )
        .unwrap();
        vm.eval(call).unwrap();
        finish(&mut vm);
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].body.as_ref(), b"payload");
        assert!(requests[0]
            .headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("content-type") && v == "text/custom"));
    }
    for method in ["HEAD", "GET"] {
        let mut vm = fixture();
        vm.eval(&format!(
            "var x=new XMLHttpRequest(); x.open('{method}','/resource')"
        ))
        .unwrap();
        assert!(eval_bool(
            &mut vm,
            r#"
            var thrown=false;
            try{x.send({toString(){throw 42}})}catch(e){thrown=e===42}
            var file=new File(["abc"],"test");
            file.toString=()=>{throw 43};x.send(file);thrown
        "#
        ));
        finish(&mut vm);
    }
}

#[test]
fn xhr_handler_changes_conversion_reentry_and_json_errors() {
    let mut vm = fixture();
    vm.eval(
        r#"
        var x=new XMLHttpRequest(), log=[];
        x.addEventListener("load",()=>log.push("before"));
        x.onload=()=>log.push("old");
        x.addEventListener("load",()=>log.push("after"));
        x.onload=()=>{log.push("new");throw 1};
        x.onloadend=()=>log.push("removed");
        x.onloadend=null;
        x.open("GET","/first");
        x.send({toString(){x.open("GET","/resource");return "ignored"}});
    "#,
    )
    .unwrap();
    finish(&mut vm);
    assert!(eval_bool(
        &mut vm,
        "log.join()==='before,new,after' && x.status===200"
    ));
    for worker in [true, false] {
        let mut vm = realm(worker);
        let r = ok_response(URL, "{broken");
        vm.install_network_handle(std::rc::Rc::new(
            elidex_net::broker::NetworkHandle::mock_with_responses(vec![(r.url.clone(), Ok(r))]),
        ));
        vm.eval(
            r#"
            var x=new XMLHttpRequest(),log=[];
            x.open("GET","/resource");x.responseType="json";
            x.onreadystatechange=()=>{
                if(x.readyState===2||x.readyState===4){
                    log.push(x.response===null);
                    try{x.responseText}catch(e){log.push(e.name)}
                    try{x.overrideMimeType("text/plain");log.push("ok")}catch(e){log.push(e.name)}
                }
            };
            x.send()
        "#,
        )
        .unwrap();
        finish(&mut vm);
        assert!(eval_bool(
            &mut vm,
            "log.join()==='true,InvalidStateError,ok,true,InvalidStateError,InvalidStateError'"
        ));
    }
}

#[test]
fn xhr_form_data_and_empty_bodies() {
    for (body, mime) in [
        ("null", None),
        ("''", Some("text/plain")),
        ("form", Some("multipart/form-data; boundary=")),
    ] {
        let mut vm = realm(false);
        let handle = std::rc::Rc::new(elidex_net::broker::NetworkHandle::mock_with_responses(
            vec![],
        ));
        vm.install_network_handle(handle.clone());
        vm.eval(&format!("var form=new FormData();form.append('field','value');var x=new XMLHttpRequest();x.open('POST','/resource');x.send({body})")).unwrap();
        let requests = handle.drain_recorded_requests();
        let request = &requests[0];
        let content_type = request
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.as_str());
        if let Some(prefix) = mime {
            assert!(content_type.unwrap().starts_with(prefix));
        } else {
            assert!(content_type.is_none());
        }
        if body == "form" {
            assert!(std::str::from_utf8(&request.body)
                .unwrap()
                .contains("name=\"field\"\r\n\r\nvalue"));
        } else {
            assert!(request.body.is_empty());
        }
    }
}

#[test]
fn xhr_interface_member_order() {
    for worker in [false, true] {
        let mut vm = realm(worker);
        assert!(eval_bool(
            &mut vm,
            r#"
            var ctor=Object.getOwnPropertyNames(XMLHttpRequest),proto=Object.getOwnPropertyNames(XMLHttpRequest.prototype);
            ctor.indexOf("prototype")<ctor.indexOf("UNSENT") &&
            proto.slice(proto.indexOf("open"),proto.indexOf("abort")+1).join()==="open,setRequestHeader,send,abort" &&
            proto.indexOf("DONE")<proto.indexOf("constructor")
        "#
        ));
    }
}

#[test]
fn xhr_collection_during_conversion_and_notification() {
    let mut vm = super::tests_read_cache::vm();
    vm.install_host_data(HostData::new());
    vm.inner.navigation.current_url = URL.parse().unwrap();
    let r = ok_response(URL, "response");
    vm.install_network_handle(std::rc::Rc::new(
        elidex_net::broker::NetworkHandle::mock_with_responses(vec![(r.url.clone(), Ok(r))]),
    ));
    vm.eval(
        r#"
        var result="";
        (function(){
            let x=new XMLHttpRequest();
            x.open("GET","/resource");
            x.onload=()=>{collect();result=x.responseText};
            x.send({toString(){collect();return "ignored"}});
        })();
    "#,
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(vm.inner.xhr.keys().count(), 1);
    finish(&mut vm);
    assert!(eval_bool(&mut vm, "result==='response'"));
    vm.inner.collect_garbage();
    assert_eq!(vm.inner.xhr.keys().count(), 0);
    vm.eval("globalThis.live=new XMLHttpRequest();live.open('GET','/');live.send()")
        .unwrap();
    assert_eq!(vm.inner.xhr.keys().count(), 1);
    vm.teardown_document();
    assert_eq!(vm.inner.xhr.keys().count(), 0);
}

#[test]
fn xhr_handle_replacement_fails_active_send() {
    for received in [false, true] {
        let mut vm = fixture();
        vm.eval(
            r#"
            var events=[], x=new XMLHttpRequest();
            x.open("GET","/resource");
            x.timeout=60000;
            x.onreadystatechange=()=>events.push(x.readyState);
            x.onerror=()=>events.push("error");
            x.onload=()=>events.push("load");
            x.onloadend=()=>events.push("end");
            x.send();
        "#,
        )
        .unwrap();
        if received {
            // eval would also run the queued reader. Check HEADERS_RECEIVED
            // in the event log after the replacement instead.
            vm.tick_network();
            assert!(!vm.inner.pending_tasks.is_empty());
        }
        vm.install_network_handle(std::rc::Rc::new(
            elidex_net::broker::NetworkHandle::mock_with_responses(vec![]),
        ));
        assert!(vm.inner.timer_queue.is_empty());
        finish(&mut vm);
        assert!(eval_bool(
            &mut vm,
            "x.readyState===4 && x.status===0 && x.responseText===''"
        ));
        let expected = if received {
            "2,4,error,end"
        } else {
            "4,error,end"
        };
        assert!(eval_bool(
            &mut vm,
            &format!("events.join(',')==='{expected}'")
        ));
        assert!(vm.inner.xhr.routes_empty());
    }
}

#[test]
#[allow(unsafe_code)]
fn xhr_delivers_once_after_window_rebind() {
    use super::super::{test_helpers::bind_vm, value::JsValue};
    use elidex_ecs::EcsDom;
    use elidex_script_session::SessionCore;

    for (received, replace) in [(false, false), (true, false), (true, true)] {
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let mut vm = fixture();
        // SAFETY: the session and DOM outlive both bindings and are only
        // accessed through the VM until unbind.
        unsafe { bind_vm(&mut vm, &mut session, &mut dom, document) };
        vm.eval(
            r#"
            globalThis.events = "";
            var x = new XMLHttpRequest();
            x.open("GET", "/resource");
            x.onprogress = () => events += "p";
            x.onload = () => events += "load";
            x.onerror = () => events += "error";
            x.onloadend = () => events += "end";
            x.send();
            "#,
        )
        .unwrap();
        if received {
            vm.tick_network();
            assert!(!vm.inner.pending_tasks.is_empty());
        }
        vm.unbind();
        if replace {
            vm.install_network_handle(std::rc::Rc::new(
                elidex_net::broker::NetworkHandle::mock_with_responses(vec![]),
            ));
        }
        vm.inner.collect_garbage();
        vm.tick_network();
        vm.inner.deliver_arrivals();
        vm.inner.settle_tasks_and_reactions();
        // Read without eval, which would run a checkpoint.
        let empty = vm.inner.strings.intern("");
        assert_eq!(vm.get_global("events"), Some(JsValue::String(empty)));
        if received {
            assert!(!vm.inner.pending_tasks.is_empty());
        } else {
            assert!(vm.has_deliveries());
        }
        // SAFETY: same live session and DOM as above.
        unsafe { bind_vm(&mut vm, &mut session, &mut dom, document) };
        vm.inner.deliver_arrivals();
        finish(&mut vm);
        let expected = if replace {
            "events === 'errorend' && x.status === 0"
        } else {
            "/^p+loadend$/.test(events) && x.status === 200"
        };
        assert!(eval_bool(&mut vm, expected));
        vm.inner.deliver_arrivals();
        assert!(eval_bool(&mut vm, expected));
        assert!(vm.inner.xhr.routes_empty());
        vm.unbind();
    }
}
