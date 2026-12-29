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
        r#"
        x.timeout = -1;
        var a = x.timeout;
        x.timeout = 4294967296;
        var b = x.timeout;
        x.timeout = 1.9;
        a === 4294967295 && b === 0 && x.timeout === 1
    "#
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
        log.join() === "1,start,2,3,4,load,end" && size === 13 &&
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
