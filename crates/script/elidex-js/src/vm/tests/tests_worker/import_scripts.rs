use super::*;
use elidex_net::broker::NetworkHandle;
use std::rc::Rc;

#[test]
fn import_scripts_fetches_validates_and_runs() {
    let helper = "https://example.com/app/helper.js";
    let response = js_response(
        helper,
        "application/javascript",
        b"globalThis.imported = 42;",
    );
    with_worker_vm("", WORKER_URL, true, |vm| {
        let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )]));
        vm.install_network_handle(handle.clone());
        // Relative URL resolves against the worker script URL base
        // (https://example.com/app/worker.js → .../app/helper.js).
        vm.eval("importScripts('helper.js');")
            .expect("importScripts");
        assert!(eval_bool_on(vm, "globalThis.imported === 42"));

        // The fetch must carry the worker's own origin + credentials mode
        // (F-R6-1/F-R6-3) — not `origin = None` (which would attach cookies
        // unconditionally).
        let recorded = handle.drain_recorded_requests();
        let req = recorded.last().expect("importScripts issued a request");
        assert_eq!(
            req.origin,
            Some(elidex_plugin::SecurityOrigin::from_url(
                &Url::parse(WORKER_URL).unwrap()
            )),
            "importScripts request must carry the worker origin"
        );
        assert_eq!(req.credentials, CredentialsMode::SameOrigin);
        // Explicit SameOrigin mode (not the NoCors default) so the broker
        // applies CORS/same-origin gating (F-R7-1).
        assert_eq!(req.mode, elidex_net::RequestMode::SameOrigin);
    });
}

/// Run `source` in a worker whose only fetchable script is `helper.js`.
fn with_helper_script(body: &'static [u8], source: &str) {
    let helper = "https://example.com/app/helper.js";
    let response = js_response(helper, "application/javascript", body);
    with_worker_vm("", WORKER_URL, true, |vm| {
        let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )]));
        vm.install_network_handle(handle);
        assert!(eval_bool_on(vm, source), "{source}");
    });
}

/// HTML §10.3.1 step 6.2 runs each one as a classic script of this global
/// scope, so its `var`s and functions stay.
#[test]
fn import_scripts_keeps_the_declarations_of_the_script() {
    with_helper_script(
        b"var importedVar = 42; function importedFn() { return 7 }",
        "importScripts('helper.js'); importedVar === 42 && importedFn() === 7",
    );
}

/// The error of the script's GlobalDeclarationInstantiation is rethrown.
#[test]
fn import_scripts_rethrows_a_refused_declaration() {
    with_helper_script(
        b"globalThis.ran = 1; function undefined() {}",
        "let caught; try { importScripts('helper.js') } catch (e) { caught = e } \
         caught instanceof TypeError && !('ran' in globalThis)",
    );
}

/// The error is made before the script has code; its script is the imported one
/// all the same, and not the one that called `importScripts`.
#[test]
fn an_imported_script_that_does_not_parse_is_the_script_of_its_exception() {
    let helper = "https://example.com/app/helper.js";
    let response = js_response(helper, "application/javascript", b"let let");
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )])));
        let source = "importScripts('helper.js')";
        let error = vm.inner.run_classic_script(source, true).unwrap_err();
        let script = error.script.get();
        assert!(script.is_some() && !vm.inner.has_muted_errors(script));
    });
}

/// Every URL is converted and parsed before the first one is fetched (HTML §10.3.1 step 5).
#[test]
fn import_scripts_parses_every_url_first() {
    let helper = "https://example.com/app/helper.js";
    for (second, error) in [
        ("'http://['", "SyntaxError"),
        ("{ toString() { throw { name: 'thrown' } } }", "thrown"),
    ] {
        with_worker_vm("", WORKER_URL, true, |vm| {
            let response = js_response(helper, "text/javascript", b"globalThis.imported = 1;");
            let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
                Url::parse(helper).unwrap(),
                Ok(response),
            )]));
            vm.install_network_handle(handle.clone());
            vm.eval(&format!(
                "try {{ importScripts('helper.js', {second}); }} catch (e) {{ globalThis.e = e; }}"
            ))
            .unwrap();
            assert!(
                eval_bool_on(vm, &format!("e.name === '{error}'")),
                "{error}"
            );
            assert!(
                eval_bool_on(vm, "typeof imported === 'undefined'"),
                "{error}"
            );
            assert!(handle.drain_recorded_requests().is_empty(), "{error}");
        });
    }
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![])));
        let source = "try { importScripts('http://['); false } \
                      catch (e) { e instanceof DOMException }";
        assert!(eval_bool_on(vm, source));
    });
}

#[test]
fn import_scripts_failed_fetch_throws_network_error_without_url() {
    let helper = "https://other.example/helper.js";
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Err(format!("unavailable: {helper}")),
        )])));
        assert!(eval_bool_on(
            vm,
            "try { importScripts('https://other.example/helper.js'); false } \
             catch (e) { e instanceof DOMException && e.name === 'NetworkError' && e.code === 19 \
                         && !e.message.includes('other.example') }"
        ));
    });
}

#[test]
fn fetch_redirect_import_scripts_sequence_request_shape() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        let base = Url::parse(WORKER_URL).unwrap();
        let first = base.join("first.js").unwrap();
        let next = base.join("next.js").unwrap();
        let response = js_response(
            next.as_str(),
            "application/javascript",
            b"globalThis.ran = true;",
        );
        let handle = Rc::new(NetworkHandle::mock_with_responses(vec![
            (first.clone(), Err("network error".into())),
            (next, Ok(response)),
        ]));
        vm.install_network_handle(handle.clone());
        assert!(eval_bool_on(vm, "try { importScripts('first.js','next.js'); false } catch(e) { e.name === 'NetworkError' && !globalThis.ran }"));
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].url, first);
        assert_eq!(requests[0].mode, elidex_net::RequestMode::SameOrigin);
    });
}

#[test]
fn import_scripts_rejects_non_js_mime() {
    let helper = "https://example.com/app/helper.js";
    let response = js_response(helper, "text/html", b"globalThis.imported = 1;");
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )])));
        assert!(
            matches!(vm.eval("try { importScripts('helper.js'); false } catch (e) { e.name === 'NetworkError' }"), Ok(JsValue::Boolean(true))),
            "HTML imported script step 7 must throw NetworkError"
        );
    });
}

#[test]
fn index_width_import_scripts_reports_the_local_limit_and_recovers() {
    let helper = "https://example.com/app/big.js";
    let mut response = js_response(helper, "application/javascript", b"");
    response.body = bytes::Bytes::from(super::super::tests_index_width::too_many_locals());
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )])));
        vm.eval(
            "try { importScripts('big.js'); } catch (e) { postMessage(e.name); } postMessage(6*7);",
        )
        .unwrap();
        assert_eq!(vm.inner.worker_outgoing, [r#""RangeError""#, "42"]);
    });
}

#[test]
fn fetch_redirect_steps_import_status() {
    let url = Url::parse(WORKER_URL).unwrap().join("helper.js").unwrap();
    let mut response = js_response(
        url.as_str(),
        "application/javascript",
        b"globalThis.imported = 1",
    );
    response.status = 302;
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            url,
            Ok(response),
        )])));
        assert!(eval_bool_on(
            vm,
            "try { importScripts('helper.js'); false }
             catch (e) { e.name === 'NetworkError' && globalThis.imported === undefined }"
        ));
    });
}

#[test]
fn imported_classic_script_muted_errors() {
    use crate::vm::value::VmErrorKind;
    use elidex_script_element::ClassicScript;

    with_worker_vm("", WORKER_URL, true, |vm| {
        let response = js_response(
            "https://other.test/helper.js",
            "text/javascript",
            b"throw 1",
        );
        let muted_errors = response.is_cors_cross_origin(
            &outside_origin(),
            &response.url,
            elidex_net::RequestMode::NoCors,
        );
        assert!(muted_errors);
        vm.inner
            .run_imported_script(ClassicScript {
                source: "1",
                muted_errors,
            })
            .unwrap();
        let err = vm
            .inner
            .run_imported_script(ClassicScript {
                source: std::str::from_utf8(&response.body).unwrap(),
                muted_errors,
            })
            .unwrap_err();
        assert!(
            matches!(err.kind, VmErrorKind::DomException { name } if name == vm.inner.well_known.dom_exc_network_error)
        );
    });
}
