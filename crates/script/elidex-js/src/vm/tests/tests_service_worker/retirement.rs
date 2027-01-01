use super::{
    deadline_passed, pump_lifetime, pump_response, with_service_worker_vm, Duration, JsValue,
};
use crate::vm::value::ObjectId;
use crate::vm::Vm;
use elidex_net::broker::{spawn_network_process, FetchFailure, NetworkToRenderer};
use std::rc::Rc;
use std::time::Instant;

fn promise(vm: &mut Vm, name: &str) -> ObjectId {
    let Some(JsValue::Object(id)) = vm.get_global(name) else {
        panic!("expected promise {name}")
    };
    id
}

#[test]
fn retired_service_worker_stops_before_a_ready_timer() {
    let broker = spawn_network_process(elidex_net::NetClient::default());
    for bounded in [true, false] {
        with_service_worker_vm(|vm| {
            let (owner, handle) = broker.create_root();
            vm.install_network_handle(Rc::new(handle));
            vm.eval(
                "globalThis.calls = 0;
                 const c = new AbortController();
                 globalThis.request = fetch('http://127.0.0.1:1/missing', {signal:c.signal});
                 request.then(() => calls++, () => calls++);
                 globalThis.ready = Promise.resolve(42);
                 globalThis.unrelated = new Promise(resolve => setTimeout(() => {
                     calls++; c.abort(); resolve(1);
                 }, 0));",
            )
            .unwrap();
            assert_eq!(vm.inner.pending_fetches.len(), 1);
            assert!(vm.inner.next_timer_deadline().unwrap() <= Instant::now());
            owner.end();
            let limit = Instant::now() + Duration::from_secs(20);
            let deadline = bounded.then_some(limit);
            for name in ["unrelated", "request"] {
                let id = promise(vm, name);
                assert!(!pump_lifetime(&mut vm.inner, &[id], deadline));
                assert!(pump_response(&mut vm.inner, id, deadline).is_none());
            }
            let ready = promise(vm, "ready");
            assert!(pump_lifetime(&mut vm.inner, &[], deadline));
            assert!(pump_lifetime(&mut vm.inner, &[ready], deadline));
            assert_eq!(
                pump_response(&mut vm.inner, ready, deadline),
                Some(JsValue::Number(42.0))
            );
            assert!(!deadline_passed(Some(limit), Instant::now()));
            assert!(vm.inner.pending_fetches.is_empty());
            assert!(vm.inner.fetch_abort_observers.is_empty());
            assert_eq!(vm.get_global("calls"), Some(JsValue::Number(0.0)));
            assert!(!vm.inner.worker_closing.is_set());
        });
    }
}

#[test]
fn live_service_worker_delivers_failures_after_another_client_retires() {
    let broker = spawn_network_process(elidex_net::NetClient::default());
    for lifetime in [true, false] {
        for failure in [
            FetchFailure::Cancelled,
            FetchFailure::Network("offline".into()),
        ] {
            with_service_worker_vm(|vm| {
                let (_owner, handle) = broker.create_root();
                let (other, _client) = broker.create_root();
                let handle = Rc::new(handle);
                vm.install_network_handle(handle.clone());
                vm.eval(
                    "globalThis.calls = 0;
                     globalThis.request = fetch('http://127.0.0.1:1/failure');
                     request.catch(e => { if (e instanceof TypeError) calls++; });",
                )
                .unwrap();
                let id = *vm.inner.pending_fetches.keys().next().unwrap();
                handle.rebuffer_events(vec![NetworkToRenderer::FetchResponse(id, Err(failure))]);
                other.end();
                let request = promise(vm, "request");
                let deadline = Some(Instant::now() + Duration::from_secs(5));
                if lifetime {
                    assert!(!pump_lifetime(&mut vm.inner, &[request], deadline));
                } else {
                    assert!(pump_response(&mut vm.inner, request, deadline).is_none());
                }
                assert_eq!(vm.get_global("calls"), Some(JsValue::Number(1.0)));
                vm.tick_network();
                assert_eq!(vm.get_global("calls"), Some(JsValue::Number(1.0)));
                assert!(vm.inner.pending_fetches.is_empty());
            });
        }
    }
}
