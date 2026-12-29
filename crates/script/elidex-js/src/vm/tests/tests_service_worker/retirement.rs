use super::{
    deadline_passed, pump_lifetime, pump_response, with_service_worker_vm, Duration, JsValue,
};
use crate::vm::sw_thread::wait_ended;

#[test]
fn service_worker_waits_end_only_for_their_own_retired_client() {
    let broker = elidex_net::broker::spawn_network_process(elidex_net::NetClient::default());
    for bounded in [true, false] {
        with_service_worker_vm(|vm| {
            let (owner, handle) = broker.create_root();
            let (other, _client) = broker.create_root();
            vm.install_network_handle(std::rc::Rc::new(handle));
            other.end();
            assert!(!wait_ended(&vm.inner, None));
            vm.eval("globalThis.calls = 0; globalThis.request = fetch('https://example.com/missing'); request.then(() => calls++, () => calls++); globalThis.unrelated = new Promise(() => {});").unwrap();
            assert_eq!(vm.inner.pending_fetches.len(), 1);
            owner.end();
            let limit = std::time::Instant::now() + Duration::from_secs(20);
            let deadline = bounded.then_some(limit);
            for name in ["request", "unrelated"] {
                let Some(JsValue::Object(promise)) = vm.get_global(name) else {
                    panic!("expected promise")
                };
                assert!(!pump_lifetime(&mut vm.inner, &[promise], deadline));
                assert!(pump_response(&mut vm.inner, promise, deadline).is_none());
            }
            assert!(!deadline_passed(Some(limit), std::time::Instant::now()));
            assert!(vm.inner.pending_fetches.is_empty());
            assert_eq!(vm.get_global("calls"), Some(JsValue::Number(0.0)));
            assert!(!vm.inner.worker_closing.is_set());
        });
    }
}
