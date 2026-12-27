//! The resource limit inside `history.pushState` / `replaceState` (HTML §7.2.5
//! *shared history push/replace state steps*) and the worker scope's
//! `postMessage` (§9.4.4) and `importScripts` (§10.3.1): a `RangeError` at the
//! caller, with nothing written.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use url::Url;

use super::super::tests_worker::{js_response, with_worker_vm, WORKER_URL};
use super::*;

const PAGE: &str = "https://example.com/page";

fn with_page_vm(body: impl FnOnce(&mut Vm)) {
    with_doc_vm(|vm| {
        vm.inner.navigation.current_url = Url::parse(PAGE).unwrap();
        vm.eval("history.replaceState('before', ''); globalThis.count = history.length;")
            .unwrap();
        vm.inner.navigation.pending_history.clear();
        body(vm);
    });
}

/// Every point where the state's serialization and restore can run out of
/// stack: the state's getter, the encoder, the decoder.
#[test]
fn rl_push_state_resource_limit_throws_no_entry() {
    for method in ["pushState", "replaceState"] {
        let call = format!("history.{method}({{ get x() {{ return 1 }} }}, '', '#a');");
        let mut getter = 0;
        with_page_vm(|vm| {
            getter = dry_run(CheckKind::Entry(EntryKind::Call), || {
                vm.eval(&call).unwrap();
            });
            assert!(eval_bool(vm, "history.state.x === 1"));
        });
        for at in [
            InjectAt::Entry(EntryKind::Call, getter),
            // The getter's frame: the script's own is question 1.
            InjectAt::Frame(2),
            InjectAt::JsonStringify(1),
            InjectAt::JsonParse(1),
        ] {
            with_page_vm(|vm| {
                {
                    let armed = inject(at);
                    assert!(
                        eval_bool(
                            vm,
                            &format!(
                                "try {{ {call} false }} catch (e) {{ e.name === 'RangeError' }}"
                            )
                        ),
                        "{method} {at:?}"
                    );
                    assert!(armed.fired(), "{method} {at:?}");
                }
                assert!(
                    eval_bool(vm, "history.state === 'before' && history.length === count"),
                    "{method} {at:?}"
                );
                assert_eq!(eval_str(vm, "location.href"), PAGE, "{method} {at:?}");
                assert!(
                    vm.inner.navigation.pending_history.is_empty(),
                    "{method} {at:?}: nothing reaches the shell"
                );
            });
        }
    }
}

/// A document's restore has no script to throw into: step 2 of *restore the
/// history object state* makes the state null.
#[test]
fn rl_history_restore_resource_limit_is_null() {
    with_page_vm(|vm| {
        let armed = inject(InjectAt::JsonParse(1));
        vm.inner.seed_history_state(Some(b"{\"n\":3}".to_vec()));
        assert!(armed.fired());
        assert!(eval_bool(vm, "history.state === null"));
    });
}

#[test]
fn rl_worker_post_message_resource_limit_is_range_error() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        let getter = dry_run(CheckKind::Entry(EntryKind::Call), || {
            vm.eval("postMessage({ get x() { return 1 } });").unwrap();
        });
        vm.inner.worker_outgoing.clear();
        for at in [
            InjectAt::Entry(EntryKind::Call, getter),
            InjectAt::Frame(2),
            InjectAt::JsonStringify(1),
        ] {
            let armed = inject(at);
            assert!(
                eval_bool(
                    vm,
                    "try { postMessage({ get x() { return 1 } }); false } \
                     catch (e) { e.name === 'RangeError' }"
                ),
                "{at:?}"
            );
            assert!(armed.fired(), "{at:?}");
            assert!(vm.inner.worker_outgoing.is_empty(), "{at:?}");
        }
    });
}

#[test]
fn rl_import_scripts_compile_resource_limit_is_range_error() {
    let helper = "https://example.com/app/helper.js";
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(js_response(
                helper,
                "application/javascript",
                b"globalThis.imported = 1;",
            )),
        )])));
        // `eval` compiles first, the imported script second.
        let armed = inject(InjectAt::Compile(2));
        assert!(eval_bool(
            vm,
            "try { importScripts('helper.js'); false } catch (e) { e.name === 'RangeError' }"
        ));
        assert!(armed.fired());
        assert!(eval_bool(vm, "typeof imported === 'undefined'"));
    });
}
