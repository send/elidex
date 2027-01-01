//! Parent-side Worker lifecycle, handlers, and message delivery.
#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use super::super::value::JsValue;
use super::super::Vm;
use super::tests_worker::{eval_bool_on, eval_str_on};
use elidex_api_workers::{spawn_worker, WorkerToParent};
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::EngineMode;
use elidex_script_session::SessionCore;
use std::time::{Duration, Instant};
use url::Url;

const PAGE_URL: &str = "https://example.com/app/index.html";

struct UnbindOnDrop<'a>(&'a mut Vm);

impl Drop for UnbindOnDrop<'_> {
    fn drop(&mut self) {
        self.0.unbind();
    }
}

/// Run `f` against a main-thread (Window) VM bound to a fresh session, with the
/// navigation URL at `https://example.com/app/` so relative / same-origin
/// worker scripts resolve. No network handle is installed — the tests use
/// `data:` worker scripts, which the runtime harness decodes inline.
pub(super) fn with_main_vm<F, R>(f: F) -> R
where
    F: FnOnce(&mut Vm) -> R,
{
    with_main_vm_in(EngineMode::BrowserCompat, f)
}

/// [`with_main_vm`] for a VM of `mode`.
pub(super) fn with_main_vm_in<F, R>(mode: EngineMode, f: F) -> R
where
    F: FnOnce(&mut Vm) -> R,
{
    let mut vm = Vm::new_with_mode(mode);
    vm.inner.navigation.current_url = Url::parse(PAGE_URL).expect("valid base URL");
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    unsafe { super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, doc) };
    let guard = UnbindOnDrop(&mut vm);
    let result = f(guard.0);
    drop(guard);
    drop(session);
    drop(dom);
    result
}

/// Drive `vm.drain_worker_messages()` (the main event-loop step) until the JS
/// `predicate` evaluates truthy or `timeout` elapses. Returns whether the
/// predicate became true.
pub(super) fn pump_until(vm: &mut Vm, predicate: &str, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        vm.drain_worker_messages();
        if eval_bool_on(vm, predicate) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn main_worker_round_trip_via_onmessage() {
    with_main_vm(|vm| {
        vm.eval(
            r#"globalThis.got = null;
               const w = new Worker("data:text/javascript,self.onmessage=function(e){postMessage(e.data+'-pong')}");
               w.onmessage = function(e) { globalThis.got = e.data; };
               w.postMessage("ping");"#,
        )
        .expect("ctor + postMessage succeed");

        assert!(
            pump_until(vm, "globalThis.got !== null", Duration::from_secs(5)),
            "worker reply never arrived"
        );
        assert_eq!(eval_str_on(vm, "globalThis.got"), "ping-pong");
    });
}

#[test]
fn main_worker_add_event_listener_receives_message() {
    with_main_vm(|vm| {
        vm.eval(
            r#"globalThis.rx = [];
               const w = new Worker("data:text/javascript,self.onmessage=function(e){postMessage(e.data)}");
               w.addEventListener("message", function(e) { globalThis.rx.push(e.data); });
               w.postMessage(7);"#,
        )
        .expect("ctor + postMessage succeed");

        assert!(
            pump_until(vm, "globalThis.rx.length > 0", Duration::from_secs(5)),
            "worker reply never arrived"
        );
        assert_eq!(eval_str_on(vm, "globalThis.rx.join(',')"), "7");
    });
}

#[test]
fn main_worker_message_event_target_and_origin() {
    with_main_vm(|vm| {
        vm.eval(
            r#"globalThis.targetIsWorker = null; globalThis.origin = null;
               const w = new Worker("data:text/javascript,self.onmessage=function(){postMessage('x')}");
               globalThis.w = w;
               w.onmessage = function(e) {
                 globalThis.targetIsWorker = (e.target === w);
                 globalThis.origin = e.origin;
               };
               w.postMessage(0);"#,
        )
        .expect("ctor + postMessage succeed");

        assert!(
            pump_until(
                vm,
                "globalThis.targetIsWorker !== null",
                Duration::from_secs(5)
            ),
            "worker reply never arrived"
        );
        assert!(eval_bool_on(vm, "globalThis.targetIsWorker === true"));
        // Worker→parent direction of the S5-4e contract: `origin = ""` — the
        // *message port post message steps* (WHATWG HTML §9.4.4, step 7.7)
        // initialize only `data` + `ports`, and
        // `DedicatedWorkerGlobalScope.postMessage` delegates to the port
        // (§10.2.1.2). NOT the worker script origin, NOT the page origin.
        assert_eq!(eval_str_on(vm, "globalThis.origin"), "");
    });
}

#[test]
fn main_worker_messageerror_origin_is_empty() {
    with_main_vm(|vm| {
        // A real worker supplies the entity + cached `Worker` wrapper + the
        // `onmessageerror` handler ...
        vm.eval(
            r#"globalThis.errOrigin = null; globalThis.errData = "unset";
               const w = new Worker("data:text/javascript,self.onmessage=function(){}");
               w.onmessageerror = function(e) {
                 globalThis.errOrigin = e.origin;
                 globalThis.errData = e.data;
               };"#,
        )
        .expect("ctor succeeds");
        // ... and a synthetic peer feeds one `MessageError` frame through the
        // drain (the VM worker harness never emits `MessageError` itself —
        // its serialization failures throw `DataCloneError` at the sender, so
        // the drain arm is only reachable via the channel directly). Mapping
        // the peer's registry id onto the existing worker entity routes the
        // dispatch at that entity's listeners.
        let entity = *vm
            .inner
            .worker_entities
            .values()
            .next()
            .expect("worker entity exists");
        let peer = spawn_worker(String::new(), move |ch, _closing| {
            let _ = ch.send(WorkerToParent::MessageError);
        });
        let peer_id = vm.inner.worker_registry.register(peer);
        vm.inner.worker_entities.insert(peer_id, entity);

        assert!(
            pump_until(vm, "globalThis.errOrigin !== null", Duration::from_secs(5)),
            "messageerror never arrived"
        );
        // A `messageerror` is fired using `MessageEvent` (§9.4.4 step 7.4);
        // like `message` (step 7.7), it carries `origin = ""` and a `null`
        // data payload.
        assert_eq!(eval_str_on(vm, "globalThis.errOrigin"), "");
        assert!(eval_bool_on(vm, "globalThis.errData === null"));
    });
}

#[test]
fn main_worker_terminate_is_callable_and_idempotent() {
    with_main_vm(|vm| {
        vm.eval(
            r#"const w = new Worker("data:text/javascript,self.onmessage=function(){}");
               w.terminate();
               w.terminate();"#,
        )
        .expect("terminate is idempotent");
    });
}

#[test]
fn closed_worker_dispatch_keeps_original_target_and_receiver() {
    with_main_vm(|vm| {
        assert!(eval_bool_on(
            vm,
            r#"
            const w = new Worker("data:text/javascript,void 0");
            const callback = function() {};
            w.onmessage = callback;
            const live = new Event('live');
            w.dispatchEvent(live);
            w.terminate();
            const closed = new Event('closed');
            w.dispatchEvent(closed);
            w.terminate();
            w.onmessage === callback && live.target === w && closed.target === w
        "#
        ));
    });
}

#[test]
fn closed_worker_registration_expires_on_document_teardown() {
    use super::super::wrapper_intern::{WrapperKey, WrapperKind};
    with_main_vm(|vm| {
        vm.eval(r#"globalThis.w = new Worker("data:text/javascript,void 0")"#)
            .unwrap();
        let entity = *vm.inner.worker_entities.values().next().unwrap();
        vm.eval("w.terminate()").unwrap();
        let key = WrapperKey::entity(entity, WrapperKind::ClosedWorker);
        assert!(vm.inner.get_wrapper(key).is_some());
        vm.teardown_document();
        assert!(vm.inner.get_wrapper(key).is_none());
    });
}

/// Run `f` with an unbound Vm that holds a terminated Worker with a handler,
/// and the World it was bound to: `(vm, session, dom, document, worker)`.
fn with_retained_closed_worker(
    f: impl FnOnce(&mut Vm, &mut SessionCore, &mut EcsDom, Entity, Entity),
) {
    let mut vm = Vm::new();
    vm.inner.navigation.current_url = Url::parse(PAGE_URL).unwrap();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    unsafe { super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, doc) };
    vm.eval(r#"globalThis.w = new Worker("data:text/javascript,void 0");"#)
        .unwrap();
    let worker = *vm.inner.worker_entities.values().next().unwrap();
    vm.eval("globalThis.cb = function() {}; w.onmessage = cb; w.terminate();")
        .unwrap();
    vm.unbind();
    unsafe { super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, doc) };
    assert!(eval_bool_on(&mut vm, "w.onmessage === cb"));
    vm.unbind();
    f(&mut vm, &mut session, &mut dom, doc, worker);
}

#[test]
fn closed_worker_handler_survives_batch_and_rejects_detached_entity() {
    with_retained_closed_worker(|vm, session, dom, doc, worker| {
        assert!(dom.destroy_entity(worker));
        unsafe { super::super::test_helpers::bind_vm(vm, session, dom, doc) };
        let guard = UnbindOnDrop(vm);
        assert!(eval_bool_on(
            guard.0,
            "try { w.onmessage; false } catch (err) { err instanceof TypeError && err.message.includes('detached') }",
        ));
    });
}

#[test]
#[should_panic(expected = "belongs to another World")]
fn a_retained_closed_worker_does_not_reach_a_second_world() {
    with_retained_closed_worker(|vm, _, _, _, _| {
        let mut replacement_session = SessionCore::new();
        let mut replacement = EcsDom::new();
        let doc = replacement.create_document_root();
        // Reuse the original Worker's entity bits for an element with no JS wrapper.
        replacement.create_window_root();
        replacement.create_element_ownerless_fixture("div", elidex_ecs::Attributes::default());
        unsafe {
            super::super::test_helpers::bind_vm(
                vm,
                &mut replacement_session,
                &mut replacement,
                doc,
            );
        };
    });
}

#[test]
fn terminated_worker_retains_event_handler_access_until_collected() {
    with_main_vm(|vm| {
        let JsValue::Object(worker) = vm
            .eval(
                r#"globalThis.w = new Worker("data:text/javascript,self.onmessage=function(){}");
               globalThis.callback = function() {};
               w.onmessage = w.onmessageerror = w.onerror = callback;
               w.terminate();
               w"#,
            )
            .expect("terminate the worker")
        else {
            panic!("expected a Worker wrapper");
        };
        vm.inner.collect_garbage();
        for name in ["onmessage", "onmessageerror", "onerror"] {
            assert!(eval_bool_on(vm, &format!("w.{name} === callback")));
            assert!(eval_bool_on(
                vm,
                &format!("w.{name} = null; w.{name} === null")
            ));
        }
        vm.eval("globalThis.w = null").unwrap();
        vm.inner.collect_garbage();
        assert!(vm.inner.objects[worker.0 as usize].is_none());
    });
}

#[test]
fn main_worker_terminate_uncaches_wrapper() {
    use super::super::host::worker::WorkerRef;
    with_main_vm(|vm| {
        vm.eval(r#"const w = new Worker("data:text/javascript,self.onmessage=function(){}"); w.terminate();"#)
            .expect("ctor + terminate");
        // The `NodeKind::Worker` entity persists (brand-check home), but its
        // cached `Worker` wrapper must be dropped so it is no longer GC-rooted
        // (F-R2-2 — otherwise create/terminate cycles leak wrappers).
        let hd = vm.host_data().expect("bound");
        let entity = {
            let mut q = hd.dom_shared().world().query::<(Entity, &WorkerRef)>();
            q.iter().map(|(e, _)| e).next()
        }
        .expect("worker entity exists");
        assert!(
            hd.get_cached_wrapper(entity).is_none(),
            "terminated worker's wrapper must be uncached (not GC-rooted)"
        );
    });
}

/// A thread that ends without a last message is a delivery too: the next drain
/// releases the worker.
#[test]
fn a_worker_whose_thread_ends_is_released_by_the_next_delivery() {
    with_main_vm(|vm| {
        vm.eval(r#"globalThis.w = new Worker("data:text/javascript,self.onmessage=function(){}")"#)
            .unwrap();
        let entity = *vm.inner.worker_entities.values().next().unwrap();
        let ended = vm
            .inner
            .worker_registry
            .register(spawn_worker(String::new(), |_channel, _closing| {}));
        vm.inner.worker_entities.insert(ended, entity);

        let deadline = Instant::now() + Duration::from_secs(10);
        while !vm.has_deliveries() {
            assert!(Instant::now() < deadline, "the end of the thread is seen");
            std::thread::sleep(Duration::from_millis(1));
        }
        vm.drain_worker_messages();

        assert!(!vm.inner.worker_entities.contains_key(&ended));
        assert!(vm.inner.worker_registry.get(ended).is_none());
        assert_eq!(vm.inner.worker_entities.len(), 1, "the other one lives");
        assert!(!vm.has_deliveries());
    });
}

/// `terminate()` empties the queue of the port (WHATWG HTML §10.2.4 "terminate a worker"
/// step 4), so what arrived together with the message in delivery does not come any more. The
/// other listeners of that message still have the one `Worker` object as target.
#[test]
fn a_listener_that_terminates_its_worker_gets_no_further_message() {
    use super::super::host::worker::WorkerRef;
    with_main_vm(|vm| {
        let collect = vm.inner.create_native_function("collect", |ctx, _, _| {
            ctx.vm.collect_garbage();
            Ok(JsValue::Undefined)
        });
        vm.set_global("collect", JsValue::Object(collect));
        vm.eval(
            r#"globalThis.seen = [];
               (() => {
                   const w = new Worker("data:text/javascript,self.onmessage=function(){}");
                   w.mark = "first";
               })();"#,
        )
        .unwrap();
        let entity = *vm.inner.worker_entities.values().next().unwrap();
        vm.inner.collect_garbage();
        let wrapper = vm.inner.create_element_wrapper(entity);
        vm.set_global("w", JsValue::Object(wrapper));
        vm.eval(
            r"w.onmessage = function (e) {
                  seen.push(e.data + ':' + e.target.mark);
                  if (e.data === 1) this.terminate();
              };
              w.addEventListener('message', (e) => {
                  collect();
                  seen.push(e.data + ':' + e.target.mark + ':2');
              });
              w.onmessageerror = () => seen.push('messageerror');
              w = null;",
        )
        .unwrap();

        let (sent, both_sent) = std::sync::mpsc::channel();
        let batch = vm.inner.worker_registry.register(spawn_worker(
            String::new(),
            move |channel, _closing| {
                for data in ["1", "2"] {
                    let data = data.to_owned();
                    channel.send(WorkerToParent::PostMessage { data }).unwrap();
                }
                channel.send(WorkerToParent::MessageError).unwrap();
                sent.send(()).unwrap();
            },
        ));
        vm.inner.worker_entities.clear();
        vm.inner.worker_entities.insert(batch, entity);
        // `terminate()` finds the worker by it.
        let dom = vm.host_data().unwrap().dom();
        dom.world_mut()
            .insert_one(entity, WorkerRef(batch))
            .unwrap();
        both_sent.recv_timeout(Duration::from_secs(10)).unwrap();
        vm.drain_worker_messages();

        assert_eq!(eval_str_on(vm, "seen.join()"), "1:first,1:first:2");
        vm.inner.collect_garbage();
        assert!(
            vm.inner.objects[wrapper.0 as usize].is_none(),
            "the delivery does not keep the object afterwards"
        );
    });
}

#[test]
fn drain_live_set_drops_terminated_workers() {
    with_main_vm(|vm| {
        vm.eval(
            r#"globalThis.a = new Worker("data:text/javascript,self.onmessage=function(){}");
               globalThis.b = new Worker("data:text/javascript,self.onmessage=function(){}");
               globalThis.a.terminate();"#,
        )
        .expect("two ctors + one terminate");
        // The drain iterates `worker_entities` (live workers only), NOT a full
        // `WorkerRef` world scan — so a terminated worker is dropped from the
        // set and the per-frame cost stays O(live workers) (F-R4-1).
        assert_eq!(
            vm.inner.worker_entities.len(),
            1,
            "terminated worker must be removed from the live drain set"
        );
    });
}

#[test]
fn worker_wrappers_uncached_on_teardown_document() {
    use super::super::host::worker::WorkerRef;
    let mut vm = Vm::new();
    vm.inner.navigation.current_url = Url::parse(PAGE_URL).unwrap();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    unsafe { super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, doc) };

    vm.eval(r#"const w = new Worker("data:text/javascript,self.onmessage=function(){}");"#)
        .expect("ctor");
    let entity = {
        let hd = vm.host_data().expect("bound");
        let mut q = hd.dom_shared().world().query::<(Entity, &WorkerRef)>();
        q.iter().map(|(e, _)| e).next()
    }
    .expect("worker entity");

    vm.teardown_document();

    // After teardown_document, the `Worker` wrapper must be uncached (F-R3-2): the
    // drain early-returns on the now-empty registry, so an un-removed wrapper would
    // stay GC-rooted across navigation.
    let hd = vm.host_data().expect("host data installed");
    assert!(
        hd.get_cached_wrapper(entity).is_none(),
        "Worker wrapper must be uncached on teardown_document"
    );

    drop(vm);
    drop(session);
    drop(dom);
}

#[test]
fn main_worker_cross_origin_url_throws_security_error() {
    with_main_vm(|vm| {
        let name = eval_str_on(
            vm,
            "try { new Worker('https://evil.example/w.js'); 'no-throw' } \
             catch (e) { e.name }",
        );
        assert_eq!(name, "SecurityError");
    });
}

#[test]
fn main_worker_module_type_throws() {
    with_main_vm(|vm| {
        let threw = eval_bool_on(
            vm,
            "try { new Worker('data:text/javascript,', { type: 'module' }); false } \
             catch (e) { true }",
        );
        assert!(threw, "{{ type: 'module' }} must be rejected");
    });
}

#[test]
fn main_worker_is_not_a_node() {
    with_main_vm(|vm| {
        // A `Worker` object is a `HostObject` over a `NodeKind::Worker` entity,
        // but Worker is NOT a Node — Node-argument coercion must reject it so it
        // can't be grafted into the DOM tree (F-R8-1).
        let threw = eval_bool_on(
            vm,
            r#"const w = new Worker("data:text/javascript,self.onmessage=function(){}");
               try { document.appendChild(w); false } catch (e) { e instanceof TypeError }"#,
        );
        assert!(threw, "Worker must be rejected as a Node argument");
    });
}

#[test]
fn main_worker_blob_url_rejected() {
    with_main_vm(|vm| {
        // `blob:` worker scripts are rejected until a blob-URL source loader
        // exists (F-R6-4 — no `URL.createObjectURL`; defer `#11-worker-blob-script`).
        let threw = eval_bool_on(
            vm,
            "try { new Worker('blob:https://example.com/uuid-1'); false } catch (e) { true }",
        );
        assert!(threw, "blob: worker URL must be rejected");
    });
}

#[test]
fn main_worker_post_message_circular_throws_data_clone() {
    with_main_vm(|vm| {
        // The interim JSON path reports a cycle as a DataCloneError DOMException.
        // HTML structured serialization would preserve the cycle.
        let name = eval_str_on(
            vm,
            r#"const w = new Worker("data:text/javascript,self.onmessage=function(){}");
               const o = {}; o.self = o;
               try { w.postMessage(o); 'no-throw' } catch (e) { e.name }"#,
        );
        assert_eq!(name, "DataCloneError");
        assert!(eval_bool_on(
            vm,
            r#"const w2 = new Worker("data:text/javascript,self.onmessage=function(){}");
               const o2 = {}; o2.self = o2;
               try { w2.postMessage(o2); false } catch (e) { e instanceof DOMException }"#,
        ));
    });
}

#[test]
fn main_worker_uncaught_error_fires_onerror() {
    with_main_vm(|vm| {
        vm.eval(
            r#"globalThis.errMsg = null; globalThis.errVal = null;
               const w = new Worker("data:text/javascript,throw new Error('boom')");
               w.onerror = function(e) { globalThis.errMsg = e.message; globalThis.errVal = e.error; };"#,
        )
        .expect("ctor succeeds even though the worker script throws");

        assert!(
            pump_until(vm, "globalThis.errMsg !== null", Duration::from_secs(5)),
            "worker error never propagated"
        );
        assert!(
            eval_str_on(vm, "globalThis.errMsg").contains("boom"),
            "error message should carry the worker error"
        );
        // ErrorEvent.error carries the (cross-thread string) error value, not
        // null (F-R10-1).
        assert!(
            eval_str_on(vm, "globalThis.errVal").contains("boom"),
            "ErrorEvent.error should carry the error value"
        );
    });
}

#[test]
fn main_concurrent_workers_each_receive_their_own_reply() {
    with_main_vm(|vm| {
        vm.eval(
            r#"globalThis.a = null; globalThis.b = null;
               const wa = new Worker("data:text/javascript,self.onmessage=function(e){postMessage('a:'+e.data)}");
               const wb = new Worker("data:text/javascript,self.onmessage=function(e){postMessage('b:'+e.data)}");
               wa.onmessage = function(e){ globalThis.a = e.data; };
               wb.onmessage = function(e){ globalThis.b = e.data; };
               wa.postMessage(1); wb.postMessage(2);"#,
        )
        .expect("two ctors + posts succeed");

        assert!(
            pump_until(
                vm,
                "globalThis.a !== null && globalThis.b !== null",
                Duration::from_secs(5)
            ),
            "both worker replies never arrived"
        );
        assert_eq!(eval_str_on(vm, "globalThis.a"), "a:1");
        assert_eq!(eval_str_on(vm, "globalThis.b"), "b:2");
    });
}

#[test]
fn worker_ctor_requires_new() {
    super::assert_ctor_requires_new("Worker('foo.js')", "Worker");
}

#[test]
fn clone_reentry_getter_terminates_worker() {
    with_main_vm(|vm| {
        assert!(eval_bool_on(
            vm,
            r#"
            const w = new Worker("data:text/javascript,void 0");
            let hits = 0;
            const b = structuredClone({get x(){hits++; w.terminate(); return 7;}});
            w.terminate();
            b.x === 7 && hits === 1;
        "#
        ));
    });
}

#[test]
fn local_worker_load_error_reaches_parent() {
    let broker = elidex_net::broker::spawn_network_process(elidex_net::NetClient::default());
    let (root, main) = broker.create_root();
    let handle = std::rc::Rc::new(main);
    let full = handle.test_hold_tree_metadata();
    let check = || {
        with_main_vm(|vm| {
            vm.install_network_handle(handle.clone());
            vm.eval(
                r#"globalThis.msg = null; globalThis.value = null;
            const w = new Worker("data:text/javascript,42");
            w.onerror = e => { globalThis.msg = e.message; globalThis.value = e.error; };"#,
            )
            .unwrap();
            assert!(pump_until(
                vm,
                "globalThis.msg !== null",
                Duration::from_secs(5)
            ));
            for field in ["globalThis.msg", "globalThis.value"] {
                assert_eq!(
                    eval_str_on(vm, field),
                    "NetworkError: failed to fetch worker script"
                );
            }
        });
    };
    check();
    drop(full);
    root.end();
    check();
    broker.shutdown();
}

#[test]
fn local_worker_preserves_offline_import_scripts() {
    with_main_vm(|vm| {
        vm.eval(r#"globalThis.got = null;
            const w = new Worker("data:text/javascript,try{importScripts();postMessage('ok')}catch(e){postMessage(e.name)}");
            w.onmessage = e => { globalThis.got = e.data; };"#).unwrap();
        assert!(pump_until(
            vm,
            "globalThis.got !== null",
            Duration::from_secs(5)
        ));
        assert_eq!(eval_str_on(vm, "globalThis.got"), "NetworkError");
    });
}
