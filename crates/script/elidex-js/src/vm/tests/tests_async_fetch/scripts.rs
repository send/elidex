//! HTML §4.12.1.1. A pending external script and its document own the result.
use super::super::super::host::fetch::FetchDestination;
use super::super::super::test_helpers::{bind_vm, setup_page, with_page};
use super::super::tests_worker::eval_str_on;
use super::{ok_response, Vm};
use elidex_ecs::{EcsDom, ScriptLists, ScriptState};
use elidex_net::broker::{NetworkHandle, NetworkToRenderer};
use std::rc::Rc;

const TWO: &str = r"
globalThis.log = '';
function add(name) {
    const s = document.createElement('script');
    s.addEventListener('error', () => {
        log += name;
        Promise.resolve().then(() => { log += '!'; });
    });
    s.addEventListener('load', () => { log += name.toUpperCase(); });
    el.appendChild(s);
    s.setAttribute('src', 'https://example.test/' + name);
    s.setAttribute('src', 'https://example.test/ignored');
    s.removeAttribute('src');
    el.removeChild(s);
}
add('a'); add('b');
";

fn mock() -> Rc<NetworkHandle> {
    Rc::new(NetworkHandle::mock_with_responses(vec![]))
}

fn check_waiting(vm: &mut Vm, count: usize) {
    assert_eq!(vm.inner.pending_fetches.len(), count);
    let host = vm.inner.host_data.as_deref_mut().unwrap();
    let doc = host.document_entity_opt().unwrap();
    let dom = host.dom();
    let lists = dom.world().get::<&ScriptLists>(doc).unwrap();
    assert_eq!(lists.as_soon_as_possible.len(), count);
    assert!(lists.in_order.is_empty());
    assert_eq!(
        dom.world()
            .query::<&elidex_script_element::ReadyScript>()
            .iter()
            .count(),
        0
    );
    for &script in &lists.as_soon_as_possible {
        assert_eq!(
            dom.world()
                .get::<&ScriptState>(script)
                .unwrap()
                .preparation_document,
            Some(doc)
        );
    }
}

#[test]
fn detached_scripts_survive_gc_and_run_once_in_reply_order() {
    with_page(|vm| {
        let handle = mock();
        vm.install_network_handle(handle.clone());
        vm.eval(TWO).unwrap();
        check_waiting(vm, 2);
        vm.inner.collect_garbage();
        let mut ids: Vec<_> = vm.inner.pending_fetches.keys().copied().collect();
        ids.sort_unstable();
        handle.rebuffer_events(vec![
            NetworkToRenderer::FetchResponse(
                ids[1],
                Ok(ok_response("https://example.test/b", "log+='2';throw 3")),
            ),
            NetworkToRenderer::FetchResponse(
                ids[0],
                Ok(ok_response("https://example.test/a", "log+='1'")),
            ),
        ]);
        vm.tick_network();
        vm.tick_network();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "2B1A");
        let host = vm.inner.host_data.as_deref_mut().unwrap();
        let doc = host.document();
        assert_eq!(
            host.dom()
                .world()
                .query::<&ScriptState>()
                .iter()
                .filter(|state| state.preparation_document == Some(doc))
                .count(),
            2
        );
    });
}

#[test]
#[allow(unsafe_code)]
fn script_delivery_honors_retirement_while_unbound() {
    let broker = elidex_net::broker::spawn_network_process(elidex_net::NetClient::default());
    for unbound in [false, true] {
        for retired in [true, false] {
            let mut session = elidex_script_session::SessionCore::new();
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let mut vm = Vm::new();
            // SAFETY: both allocations outlive vm and neither is accessed until unbind.
            unsafe {
                setup_page(&mut vm, &mut session, &mut dom, doc);
            }
            let (owner, client) = broker.create_root();
            vm.install_network_handle(Rc::new(client));
            vm.eval(&TWO.replace("https://example.test/", "data:text/javascript,//"))
                .unwrap();
            check_waiting(&mut vm, 2);
            if unbound {
                vm.unbind();
            }
            if retired {
                owner.end();
            }
            assert!(vm.has_deliveries());
            if unbound {
                vm.tick_network();
                assert!(vm.has_deliveries());
                // SAFETY: rebind the same still-live allocations.
                unsafe {
                    bind_vm(&mut vm, &mut session, &mut dom, doc);
                }
            }
            vm.tick_network();
            vm.tick_network();
            check_waiting(&mut vm, 0);
            assert_eq!(eval_str_on(&mut vm, "log"), if retired { "" } else { "AB" });
            if retired {
                vm.eval("add('c');").unwrap();
                check_waiting(&mut vm, 1);
                vm.tick_network();
                check_waiting(&mut vm, 0);
                assert_eq!(eval_str_on(&mut vm, "log"), "");
            }
            vm.unbind();
        }
    }
}

#[test]
fn changing_the_node_document_discards_the_script_and_its_event() {
    with_page(|vm| {
        vm.install_network_handle(mock());
        vm.eval(TWO).unwrap();
        let host = vm.inner.host_data.as_deref_mut().unwrap();
        let document = host.document();
        let dom = host.dom();
        let other = dom.create_document_node();
        let scripts: Vec<_> = dom
            .world()
            .get::<&ScriptLists>(document)
            .unwrap()
            .as_soon_as_possible
            .iter()
            .copied()
            .collect();
        assert_eq!(scripts.len(), 2);
        for script in scripts {
            assert!(dom.adopt(script, other));
        }
        vm.tick_network();
        assert_eq!(eval_str_on(vm, "log"), "");
        check_waiting(vm, 0);
    });
}

#[test]
fn ending_the_document_cancels_each_script_once_without_an_event() {
    let handle = mock();
    let mut old = Vec::new();
    with_page(|vm| {
        vm.install_network_handle(handle.clone());
        vm.eval(TWO).unwrap();
        check_waiting(vm, 2);
        old.extend(vm.inner.pending_fetches.iter().map(|(&id, dest)| {
            let FetchDestination::Script(entity) = dest else {
                panic!("expected script")
            };
            (id, *entity)
        }));
        let mut expected: Vec<_> = vm
            .inner
            .pending_fetches
            .keys()
            .map(|id| format!("CancelFetch({id:?})"))
            .collect();
        expected.sort();
        let _ = handle.drain_recorded_outgoing();
        vm.release_document_state();
        vm.release_document_state();
        let mut outgoing = handle.drain_recorded_outgoing();
        outgoing.sort();
        assert_eq!(outgoing, expected);
        vm.tick_network();
        assert!(vm.inner.pending_fetches.is_empty());
        assert_eq!(eval_str_on(vm, "log"), "");
    });
    // A new World reuses the same entity numbers. Hold its own replies back.
    with_page(|vm| {
        vm.install_network_handle(handle.clone());
        vm.eval(TWO).unwrap();
        check_waiting(vm, 2);
        let mut replies = Vec::new();
        let _ = handle.visit_fetches(|id, result| {
            replies.push(NetworkToRenderer::FetchResponse(id, result));
            true
        });
        assert_eq!(replies.len(), 2);
        for (id, entity) in old {
            assert!(vm.inner.pending_fetches.values().any(|dest| matches!(
                dest, FetchDestination::Script(current) if *current == entity
            )));
            handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
                id,
                Ok(ok_response("https://example.test/old", "log+='old'")),
            )]);
        }
        vm.tick_network();
        check_waiting(vm, 2);
        assert_eq!(eval_str_on(vm, "log"), "");
        handle.rebuffer_events(replies);
        vm.tick_network();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "a!b!");
    });
}

#[test]
fn invalid_references_queue_errors_and_repeated_failures_yield() {
    with_page(|vm| {
        vm.install_network_handle(mock());
        vm.eval(
            r"
            globalThis.log = '';
            function fail(src) {
                const s = document.createElement('script');
                s.setAttribute('src', src);
                s.addEventListener('error', () => {
                    log += 'E';
                    if (log.length < 4) fail('');
                });
                el.appendChild(s);
            }
            fail('https://[');
        ",
        )
        .unwrap();
        assert!(vm.inner.pending_fetches.is_empty());
        // eval already drained the first turn. Reading via eval would itself
        // start another turn, so inspect the global without calling page code.
        for n in 1..=4 {
            let Some(super::super::super::value::JsValue::String(id)) = vm.get_global("log") else {
                panic!("missing log");
            };
            assert_eq!(vm.get_string(id), "E".repeat(n));
            vm.inner.settle_tasks_and_reactions();
        }
    });
}

#[test]
fn a_script_queued_by_a_load_listener_waits_for_the_next_batch() {
    with_page(|vm| {
        let url = url::Url::parse("https://example.test/f").unwrap();
        vm.inner.navigation.current_url = url.clone();
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            url.clone(),
            Ok(ok_response(url.as_str(), "ok")),
        )])));
        vm.eval(
            r"
            globalThis.log = '';
            function add(n) {
                const s = document.createElement('script');
                s.setAttribute('src', 'data:text/javascript,log%2B=' + n);
                s.addEventListener('load', () => {
                    log += 'L';
                    if (n === 1) add(2);
                });
                el.appendChild(s);
            }
            add(1);
            fetch('/f').then(() => { log += 'F'; });
        ",
        )
        .unwrap();
        assert_eq!(vm.inner.pending_fetches.len(), 2);
        vm.tick_network();
        check_waiting(vm, 1);
        assert_eq!(eval_str_on(vm, "log"), "1LF");
        vm.tick_network();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "1LF2L");
    });
}

#[test]
fn removing_async_without_adding_it_first_keeps_arrival_order() {
    with_page(|vm| {
        vm.install_network_handle(mock());
        vm.eval(
            r"
            globalThis.log = '';
            for (let i=0; i<3; i++) {
                const s = document.createElement('script');
                if (i === 1) s.setAttribute('async', '');
                if (i === 2) s.async = false;
                s.removeAttribute('async');
                s.setAttribute('src', 'data:text/javascript,log%2B=' + i);
                el.appendChild(s);
            }
        ",
        )
        .unwrap();
        assert_eq!(vm.inner.pending_fetches.len(), 3);
        let host = vm.inner.host_data.as_deref_mut().unwrap();
        let doc = host.document_entity_opt().unwrap();
        let lists = host.dom().world().get::<&ScriptLists>(doc).unwrap();
        assert_eq!(lists.as_soon_as_possible.len(), 1);
        assert_eq!(lists.in_order.len(), 2);
        drop(lists);
        vm.tick_network();
        assert_eq!(eval_str_on(vm, "log"), "012");
        check_waiting(vm, 0);
    });
}

#[test]
fn standalone_script_failures_are_delivered() {
    with_page(|vm| {
        vm.eval(TWO).unwrap();
        check_waiting(vm, 2);
        assert!(vm.has_deliveries());
        vm.tick_network();
        assert_eq!(eval_str_on(vm, "log"), "a!b!");
        check_waiting(vm, 0);
    });
}

#[test]
fn offline_data_scripts_deliver_errors_without_running() {
    with_page(|vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::disconnected()));
        vm.eval(&TWO.replace("https://example.test/", "data:text/javascript,//"))
            .unwrap();
        check_waiting(vm, 2);
        vm.tick_network();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "a!b!");
    });
}

#[test]
fn scripts_and_opaque_fetches_consume_separate_replies() {
    with_page(|vm| {
        let src = "https://other.example/script";
        let other = "https://other.example/fetch";
        let response = ok_response(src, "log += 'S'");
        vm.inner.navigation.current_url = url::Url::parse("https://example.test/").unwrap();
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![
            (response.url.clone(), Ok(response)),
            (
                url::Url::parse(other).unwrap(),
                Ok(ok_response(other, "data")),
            ),
        ])));
        vm.eval(
            r"
            globalThis.log = '';
            const s = document.createElement('script');
            s.setAttribute('src', 'https://other.example/script');
            el.appendChild(s);
            fetch('https://other.example/fetch', {mode:'no-cors'}).then(r => { log += r.type; });
        ",
        )
        .unwrap();
        vm.tick_network();
        assert_eq!(eval_str_on(vm, "log"), "Sopaque");
        check_waiting(vm, 0);
    });
}

fn answer_second_first(vm: &mut Vm) -> (Rc<NetworkHandle>, elidex_net::broker::FetchId) {
    let handle = mock();
    vm.install_network_handle(handle.clone());
    let source = TWO.replace("el.appendChild(s);", "s.async = false; el.appendChild(s);");
    vm.eval(&source).unwrap();
    let mut ids = Vec::new();
    let _ = handle.visit_fetches(|id, _| {
        ids.push(id);
        true
    });
    assert_eq!(ids.len(), 2);
    handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
        ids[1],
        Ok(ok_response("https://example.test/b", "log+='2'")),
    )]);
    vm.tick_network();
    vm.inner.collect_garbage();
    assert_eq!(vm.inner.pending_fetches.len(), 1);
    assert_eq!(eval_str_on(vm, "log"), "");
    (handle, ids[0])
}

#[test]
fn ordered_scripts_wait_for_the_first_answer_even_if_it_fails() {
    use elidex_net::broker::FetchFailure;

    for mode in ["success", "failure", "retirement"] {
        with_page(|vm| {
            let (handle, first) = answer_second_first(vm);
            let (answer, expected) = match mode {
                "success" => (
                    Ok(ok_response("https://example.test/a", "log+='1'")),
                    "1A2B",
                ),
                "failure" => (Err(FetchFailure::Network("failed".into())), "a!2B"),
                _ => (Err(FetchFailure::Retired), ""),
            };
            handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(first, answer)]);
            vm.tick_network();
            vm.tick_network();
            assert_eq!(eval_str_on(vm, "log"), expected, "{mode}");
            check_waiting(vm, 0);
        });
    }
}

#[test]
fn an_ordered_answer_uses_the_node_document_at_execution() {
    for moved_back in [false, true] {
        with_page(|vm| {
            let (handle, first) = answer_second_first(vm);
            let host = vm.inner.host_data.as_deref_mut().unwrap();
            let doc = host.document();
            let dom = host.dom();
            let second = dom.world().get::<&ScriptLists>(doc).unwrap().in_order[1];
            let other = dom.create_document_node();
            assert!(dom.adopt(second, other));
            if moved_back {
                assert!(dom.adopt(second, doc));
            }
            assert_eq!(
                dom.world()
                    .get::<&ScriptState>(second)
                    .unwrap()
                    .preparation_document,
                Some(doc)
            );
            handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
                first,
                Ok(ok_response("https://example.test/a", "log+='1'")),
            )]);
            vm.tick_network();
            assert_eq!(
                eval_str_on(vm, "log"),
                if moved_back { "1A2B" } else { "1A" }
            );
            check_waiting(vm, 0);
        });
    }
}

#[test]
fn the_first_retirement_reply_discards_all_script_routes_before_late_delivery() {
    use elidex_net::broker::FetchFailure;

    with_page(|vm| {
        let handle = mock();
        vm.install_network_handle(handle.clone());
        vm.eval(TWO).unwrap();
        let mut ids = Vec::new();
        let _ = handle.visit_fetches(|id, _| {
            ids.push(id);
            true
        });
        assert_eq!(ids.len(), 2);
        check_waiting(vm, 2);

        handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
            ids[0],
            Err(FetchFailure::Retired),
        )]);
        vm.tick_network();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "");

        handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
            ids[1],
            Ok(ok_response("https://example.test/b", "log+='late'")),
        )]);
        vm.tick_network();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "");
    });
}

#[test]
fn retirement_after_the_ordered_head_is_destroyed_discards_the_buffered_answer() {
    use elidex_net::broker::FetchFailure;
    with_page(|vm| {
        let (handle, first) = answer_second_first(vm);
        let FetchDestination::Script(entity) = vm.inner.pending_fetches[&first] else {
            panic!("expected script");
        };
        assert!(vm
            .inner
            .host_data
            .as_deref_mut()
            .unwrap()
            .dom()
            .destroy_entity(entity));
        handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(
            first,
            Err(FetchFailure::Retired),
        )]);
        vm.tick_network();
        assert_eq!(eval_str_on(vm, "log"), "");
        check_waiting(vm, 0);
    });
}

#[test]
fn local_request_limit_delivers_script_errors_and_releases_results() {
    let broker = elidex_net::broker::spawn_network_process(elidex_net::NetClient::default());
    let (_root, main) = broker.create_root();
    let handle = Rc::new(main);
    with_page(|vm| {
        vm.install_network_handle(handle.clone());
        let source = TWO.replace("https://example.test/", "data:text/javascript,//");
        let full = handle.test_hold_tree_metadata();
        let calls = elidex_net::data_url::test_decode_calls;
        let before = calls();
        vm.eval(&source).unwrap();
        check_waiting(vm, 2);
        assert_eq!(calls(), before);
        drop(full);
        vm.tick_network();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "a!b!");
        vm.eval(&source).unwrap();
        check_waiting(vm, 2);
        assert_eq!(handle.test_request_usage(), (0, 0, 0));
        assert_eq!(calls(), before + 2);
        vm.tick_network();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "AB");
    });
    broker.shutdown();
}

#[test]
fn local_request_limit_document_end_discards_unread_data() {
    with_page(|vm| {
        let handle = mock();
        vm.install_network_handle(handle.clone());
        vm.eval(&TWO.replace("https://example.test/", "data:text/javascript,//"))
            .unwrap();
        check_waiting(vm, 2);
        assert!(handle.test_has_fetch_rows());
        vm.release_document_state();
        assert!(!handle.test_has_fetch_rows());
        check_waiting(vm, 0);
        vm.tick_network();
        assert_eq!(eval_str_on(vm, "log"), "");
    });
}

#[test]
fn local_request_limit_document_end_discards_ordered_result() {
    with_page(|vm| {
        let (_handle, _first) = answer_second_first(vm);
        {
            let dom = vm.inner.host_data.as_deref_mut().unwrap().dom();
            assert_eq!(
                dom.world()
                    .query::<&elidex_script_element::ReadyScript>()
                    .iter()
                    .count(),
                1
            );
        }
        vm.release_document_state();
        check_waiting(vm, 0);
        assert_eq!(eval_str_on(vm, "log"), "");
    });
}
