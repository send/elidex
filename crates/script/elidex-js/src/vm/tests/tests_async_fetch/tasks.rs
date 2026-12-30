//! Each delivered answer, and each socket event, is a task of its own
//! (HTML §8.1.7.3 step 2.8): its microtask checkpoint runs before the next
//! one, and nothing is delivered after a dedicated worker's `close()`.

use std::rc::Rc;

use elidex_ecs::EcsDom;
use elidex_net::broker::{NetworkHandle, NetworkToRenderer};
use elidex_net::ws::WsEvent;
use elidex_script_session::SessionCore;

use super::super::super::test_helpers::bind_vm;
use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::super::tests_worker::{eval_str_on, with_worker_vm};
use super::{mock_vm, ok_response};

/// Logs `<name>1;` in the reaction of the fetch, and `<name>2;` in a reaction
/// which that one queues.
fn two_reactions(name: &str, path: &str) -> String {
    format!(
        "fetch('{path}').then(() => {{
             log += '{name}1;';
             Promise.resolve().then(() => {{ log += '{name}2;'; }});
         }});"
    )
}

/// A socket that logs each message.
const SOCKET: &str = "globalThis.socket = new WebSocket('wss://example.com/socket');
    socket.onmessage = (e) => { log += e.data + ';'; };";

/// The first socket of `vm` opens and gets `texts`.
fn socket_events(vm: &Vm, texts: &[&str]) {
    let mut events = vec![WsEvent::Connected {
        protocol: String::new(),
        extensions: String::new(),
    }];
    events.extend(texts.iter().map(|t| WsEvent::TextMessage((*t).to_owned())));
    let handle = vm.inner.network_handle.as_ref().unwrap();
    handle.rebuffer_events(
        events
            .into_iter()
            .map(|event| NetworkToRenderer::WebSocketEvent(0, event))
            .collect(),
    );
}

fn answers(urls: &[&str]) -> Vec<(url::Url, Result<elidex_net::Response, String>)> {
    urls.iter()
        .map(|u| (url::Url::parse(u).unwrap(), Ok(ok_response(u, "ok"))))
        .collect()
}

#[test]
fn the_reactions_of_an_answer_run_before_the_next_answer_settles() {
    let mut vm = mock_vm(answers(&["http://example.com/a", "http://example.com/b"]));
    vm.eval(&format!(
        "globalThis.log = ''; {}{}",
        two_reactions("a", "/a"),
        two_reactions("b", "/b")
    ))
    .unwrap();
    vm.tick_network();
    assert_eq!(eval_str_on(&mut vm, "log"), "a1;a2;b1;b2;");
}

#[test]
#[allow(unsafe_code)]
fn the_reactions_of_an_answer_run_before_the_first_socket_event() {
    let mut vm = mock_vm(answers(&["http://example.com/a"]));
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, document) };
    vm.eval(&format!(
        "globalThis.log = ''; {SOCKET} socket.onopen = () => {{ log += 'open;'; }}; {}",
        two_reactions("a", "/a")
    ))
    .unwrap();
    socket_events(&vm, &["socket"]);

    vm.tick_network();

    assert_eq!(eval_str_on(&mut vm, "log"), "a1;a2;open;socket;");
    vm.unbind();
}

/// What a worker logs in one tick: `script` starts the fetches, and then its
/// socket gets `one` and `two`.
fn worker_log(script: &str) -> String {
    let url = "https://example.com/worker.js";
    with_worker_vm("", url, true, |vm| {
        vm.inner.navigation.current_url = url::Url::parse(url).unwrap();
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(answers(&[
            "https://example.com/a",
            "https://example.com/b",
        ]))));
        vm.eval(&format!("globalThis.log = ''; {SOCKET}{script}"))
            .unwrap();
        socket_events(vm, &["one", "two"]);
        vm.tick_network();
        eval_str_on(vm, "log")
    })
}

#[test]
fn a_closed_worker_gets_no_further_answer_or_socket_event() {
    for (script, expected) in [
        (
            "fetch('/a').then(() => { log += 'a;'; });
             fetch('/b').then(() => { log += 'b;'; });",
            "a;b;one;two;",
        ),
        (
            "fetch('/a').then(() => { log += 'a;'; close(); });
             fetch('/b').then(() => { log += 'b;'; });",
            "a;",
        ),
        ("fetch('/a').then(() => { log += 'a;'; close(); });", "a;"),
        (
            "socket.onmessage = (e) => { log += e.data + ';'; close(); };",
            "one;",
        ),
    ] {
        assert_eq!(worker_log(script), expected, "{script}");
    }
}

#[test]
fn first_reply_can_abort_second_in_the_same_batch() {
    for (abort, expected) in [(false, "a;200;"), (true, "a;reason;")] {
        let mut vm = mock_vm(answers(&["http://example.com/a", "http://example.com/b"]));
        vm.eval(&format!(
            "globalThis.log = '';
             const ctrl = new AbortController();
             fetch('/a').then(() => {{ log += 'a;'; if ({abort}) ctrl.abort('reason'); }});
             fetch('/b', {{signal: ctrl.signal}}).then(
                r => {{ log += r.status + ';'; }},
                e => {{ log += e + ';'; }});"
        ))
        .unwrap();
        vm.tick_network();
        vm.tick_network();
        assert_eq!(eval_str_on(&mut vm, "log"), expected);
        assert!(vm.inner.pending_fetches.is_empty());
        assert!(vm.inner.pending_fetch_cors.is_empty());
        assert!(vm.inner.fetch_signal_back_refs.is_empty());
        assert!(vm.inner.fetch_abort_observers.is_empty());
    }
}

#[test]
fn replaced_handle_cannot_settle_new_request_with_reused_id() {
    let mut vm = mock_vm(answers(&["http://example.com/a"]));
    let old = vm.inner.network_handle.clone().unwrap();
    vm.eval("globalThis.log=''; fetch('/a').catch(e=>{log+=e.name+';';});")
        .unwrap();
    let id = *vm.inner.pending_fetches.keys().next().unwrap();
    vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(answers(&[
        "http://example.com/b",
    ]))));
    vm.eval("fetch('/b').then(r=>{log+=r.url;});").unwrap();
    // FetchId is process-wide. Also synthesize a collision on the retired
    // channel to exercise the handle boundary independently of that counter.
    let new_id = *vm.inner.pending_fetches.keys().next().unwrap();
    assert_ne!(id, new_id);
    old.rebuffer_events(vec![
        NetworkToRenderer::FetchResponse(
            new_id,
            Ok(ok_response("http://example.com/collision", "collision")),
        ),
        NetworkToRenderer::FetchResponse(id, Ok(ok_response("http://example.com/a", "old"))),
    ]);
    vm.tick_network();
    assert_eq!(
        eval_str_on(&mut vm, "log"),
        "TypeError;http://example.com/b"
    );
    assert!(vm.inner.pending_fetches.is_empty());
    assert!(vm.inner.pending_fetch_cors.is_empty());
}

#[test]
#[allow(unsafe_code)]
fn network_tick_preserves_answers_while_the_window_is_unbound() {
    let mut vm = mock_vm(answers(&["http://example.com/a", "http://example.com/b"]));
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, document) };
    vm.eval(&format!(
        "globalThis.log = ''; {}{}",
        two_reactions("a", "/a"),
        two_reactions("b", "/b")
    ))
    .unwrap();
    let JsValue::Object(queue) = vm
        .eval("globalThis.count = 0; () => { Promise.resolve().then(() => { count++; }); }")
        .unwrap()
    else {
        panic!("missing function")
    };
    vm.inner.call(queue, JsValue::Undefined, &[]).unwrap();
    vm.unbind();
    vm.inner.collect_garbage();
    assert!(vm.has_deliveries());
    vm.tick_network();
    assert!(vm.has_deliveries());
    // Read data directly: eval would perform a checkpoint of its own.
    assert!(matches!(vm.get_global("count"), Some(JsValue::Number(0.0))));
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, document) };
    assert!(matches!(vm.get_global("count"), Some(JsValue::Number(0.0))));
    vm.tick_network();
    assert!(matches!(vm.get_global("count"), Some(JsValue::Number(1.0))));
    assert!(!vm.has_deliveries());
    assert_eq!(eval_str_on(&mut vm, "log"), "a1;a2;b1;b2;");
    vm.tick_network();
    assert!(matches!(vm.get_global("count"), Some(JsValue::Number(1.0))));
    assert_eq!(eval_str_on(&mut vm, "log"), "a1;a2;b1;b2;");
    vm.unbind();
}
