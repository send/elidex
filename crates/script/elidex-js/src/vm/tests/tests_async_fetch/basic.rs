//! Fetch §2.2.6 basic filtered responses.

use super::{drain, ok_response, NetworkHandle, Rc, Vm};
use crate::vm::host::service_worker::marshal::response_to_sw_response;
use crate::vm::value::JsValue;

fn fetch_basic(vm: &mut Vm) {
    let url = url::Url::parse("https://example.com/data").unwrap();
    vm.inner.navigation.current_url = url.clone();
    let mut response = ok_response(url.as_str(), "ok");
    response.status_message = std::borrow::Cow::Borrowed(b"\x80\xff");
    response.headers.extend([
        ("Set-Cookie".into(), "a=b".into()),
        ("X-Test".into(), "yes".into()),
        ("sET-coOkie2".into(), "c=d".into()),
    ]);
    vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
        url,
        Ok(response),
    )])));
    vm.eval(
        r"
        function basic(r) {
            let names = [];
            r.headers.forEach((_, key) => names.push(key));
            return r.statusText.length === 2 && r.statusText.charCodeAt(0) === 128 &&
                r.statusText.charCodeAt(1) === 255 && r.type === 'basic' && r.headers.get('x-test') === 'yes' &&
                r.headers.get('set-cookie') === null && !r.headers.has('Set-Cookie2') &&
                names.join(',') === 'content-type,x-test';
        }
        fetch('https://example.com/data').then(r => {
            globalThis.result = r;
            globalThis.correct = basic(r) && basic(r.clone());
        });
    ",
    )
    .unwrap();
    drain(vm);
    assert_eq!(vm.get_global("correct"), Some(JsValue::Boolean(true)));
}

#[test]
fn basic_filtered_response_in_window_and_workers() {
    let credentials = elidex_net::CredentialsMode::SameOrigin;
    let mode = elidex_plugin::EngineMode::BrowserCompat;
    let script = url::Url::parse("https://example.com/worker.js").unwrap();
    fetch_basic(&mut Vm::new());
    fetch_basic(&mut Vm::new_worker(
        String::new(),
        script.clone(),
        true,
        credentials,
        mode,
    ));
    let scope = url::Url::parse("https://example.com/").unwrap();
    let mut sw = Vm::new_service_worker(scope.clone(), script, true, credentials, mode);
    fetch_basic(&mut sw);
    let result = sw.get_global("result").unwrap();
    let reply = response_to_sw_response(&mut sw.inner, result, scope).unwrap();
    assert_eq!(
        reply.headers,
        [
            ("content-type".into(), "text/plain".into()),
            ("x-test".into(), "yes".into())
        ]
    );
}

#[test]
fn status_message_with_full_string_pool() {
    for phrase in ["Already known", "", "Unseen status phrase"] {
        let url = url::Url::parse("http://example.com/data").unwrap();
        let mut raw = ok_response(url.as_str(), "");
        raw.status_message = std::borrow::Cow::Borrowed(phrase.as_bytes());
        let mut vm = super::mock_vm(vec![(url, Ok(raw))]);
        vm.eval(
            r"
            var success = null, rejected = false;
            fetch('http://example.com/data').then(
                r => { success = r.statusText; },
                e => { rejected = e instanceof RangeError; });
        ",
        )
        .unwrap();
        vm.inner.strings.intern("Already known");
        vm.inner.strings.simulate_full_pool();
        drain(&mut vm);
        let fails = phrase == "Unseen status phrase";
        if fails {
            assert_eq!(vm.get_global("success"), Some(JsValue::Null));
        } else {
            assert_eq!(
                vm.get_global("success"),
                Some(JsValue::String(vm.inner.strings.lookup(phrase).unwrap()))
            );
        }
        assert_eq!(vm.get_global("rejected"), Some(JsValue::Boolean(fails)));
    }
}
