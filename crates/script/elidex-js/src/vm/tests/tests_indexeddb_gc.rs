//! IndexedDB values stay alive while later ones are allocated: a collection is
//! placed at each allocation of a delivery or conversion in turn.

#![cfg(feature = "engine")]

use elidex_indexeddb::{IdbKey, Record, RequestResult};
use elidex_serialized_value::SerializedValue;

use super::super::host::indexeddb::{request, value, DeferredOutcome};
use super::super::host::serialized_value::{deserialize_from_storage, serialize_for_storage};
use super::super::value::{JsValue, NativeContext};
use super::super::Vm;
use super::helpers::{arm_gc_at_alloc, armed_gc_fired, signal_id};
use super::tests_indexeddb_common::{eval_string, with_vm};

/// The record that `put` stores for the value of `source`.
fn record_of(vm: &mut Vm, source: &str) -> SerializedValue {
    let value = vm.eval(source).unwrap();
    let gc = std::mem::replace(&mut vm.inner.gc_enabled, false);
    let record = serialize_for_storage(&mut vm.inner, value).unwrap();
    vm.inner.gc_enabled = gc;
    record
}

/// Allocate into any slot a collection freed, then render `expr`.
pub(super) fn render(vm: &mut Vm, expr: &str) -> String {
    eval_string(
        vm,
        &format!("for (let i = 0; i < 300; i++) [{{ i }}, [i]]; JSON.stringify({expr})"),
    )
}

/// Open a database holding one record, define `go` as `body`, call it so that
/// its tasks stay queued, then drain them with a collection at allocation `k`.
pub(super) fn drain_with_gc(vm: &mut Vm, k: usize, body: &str) {
    vm.eval(&format!(
        "globalThis.log = [];
         const open = indexedDB.open('gc', 1);
         open.onupgradeneeded = (e) => {{
             const s = e.target.result.createObjectStore('items', {{ keyPath: 'id' }});
             s.createIndex('k', 'k');
             s.add({{ id: [1, ['p']], k: [2, ['q']], o: [{{ b: {{}} }}] }});
         }};
         open.onsuccess = (e) => {{ globalThis.db = e.target.result; }};
         globalThis.go = () => {{ {body} }};"
    ))
    .unwrap();
    let go = signal_id(vm, "go");
    vm.inner
        .invoke_callback(go, JsValue::Undefined, &[], |_, v| Ok(v))
        .unwrap();
    assert!(!vm.inner.pending_tasks.is_empty(), "control: task queued");
    arm_gc_at_alloc(vm, k);
    assert!(!armed_gc_fired(vm, k), "control: no collection yet");
    vm.inner.settle_tasks_and_reactions();
    assert!(armed_gc_fired(vm, k), "no collection at allocation {k}");
}

#[test]
fn cursor_delivery_keeps_its_values() {
    for k in 1..=13 {
        with_vm(|vm| {
            drain_with_gc(
                vm,
                k,
                "globalThis.req = db.transaction(['items']).objectStore('items')
                     .index('k').openCursor();
                 req.onsuccess = () => {};",
            );
            let out = render(
                vm,
                "[req.result instanceof IDBCursorWithValue, req.result.request === req,
                  req.result.key === req.result.key,
                  req.result.primaryKey === req.result.primaryKey,
                  req.result.value === req.result.value,
                  req.result.key, req.result.primaryKey, req.result.value]",
            );
            assert_eq!(
                out,
                r#"[true,true,true,true,true,[2,["q"]],[1,["p"]],{"id":[1,["p"]],"k":[2,["q"]],"o":[{"b":{}}]}]"#,
                "k = {k}"
            );
        });
    }
}

fn finished_transaction_gets_its_event(act: &str, event: &str) {
    with_vm(|vm| {
        let body = format!(
            "const t = db.transaction(['items']);
             t.on{event} = () => log.push('{event}'); {act}"
        );
        drain_with_gc(vm, 1, &body);
        assert_eq!(eval_string(vm, "log.join()"), event);
    });
}

#[test]
fn a_committed_transaction_is_kept_while_its_event_is_created() {
    finished_transaction_gets_its_event("", "complete");
}

#[test]
fn an_aborted_transaction_is_kept_while_its_event_is_created() {
    finished_transaction_gets_its_event("t.abort();", "abort");
}

/// Run `convert` with a collection at each of `allocations` allocations.
fn sweep(allocations: usize, expected: &str, convert: impl Fn(&mut Vm) -> JsValue) {
    for k in 1..=allocations {
        with_vm(|vm| {
            arm_gc_at_alloc(vm, k);
            let v = convert(vm);
            assert!(armed_gc_fired(vm, k), "no collection at allocation {k}");
            vm.set_global("converted", v);
            assert_eq!(render(vm, "converted"), expected, "k = {k}");
        });
    }
}

fn nested_key() -> IdbKey {
    let leaf = |n| IdbKey::Array(vec![IdbKey::Number(n)]);
    IdbKey::Array(vec![leaf(1.0), IdbKey::Array(vec![leaf(2.0)]), leaf(3.0)])
}

fn success(outcome: DeferredOutcome) -> JsValue {
    match outcome {
        DeferredOutcome::Success(v) => v,
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn records_keep_their_attribute_values() {
    let key = |n| IdbKey::Array(vec![IdbKey::Number(n)]);
    for k in 1..=5 {
        with_vm(|vm| {
            let mut record = |n| Record {
                key: key(n),
                primary_key: key(n + 10.0),
                value: Some(record_of(vm, "({ a: [{}] })")),
            };
            let records = vec![record(1.0), record(2.0)];
            arm_gc_at_alloc(vm, k);
            let v = success(request::outcome_of(
                &mut vm.inner,
                RequestResult::Records(records),
                None,
            ));
            assert!(armed_gc_fired(vm, k), "no collection at allocation {k}");
            vm.set_global("converted", v);
            assert_eq!(
                render(vm, "converted.map((r) => [r.key, r.primaryKey, r.value])"),
                r#"[[[1],[11],{"a":[{}]}],[[2],[12],{"a":[{}]}]]"#,
                "k = {k}"
            );
        });
    }
}

#[test]
fn key_conversion_keeps_its_elements() {
    sweep(5, "[[1],[[2]],[3]]", |vm| {
        value::idb_key_to_js(&mut vm.inner, &nested_key())
    });
}

/// The Arrays that a getter returned are kept until the conversion ends: a
/// collected one could give its id to a later Array, which would then count as
/// one that occurs twice.
#[test]
fn the_entries_of_a_key_argument_are_kept_until_it_is_converted() {
    for k in 1..=5 {
        with_vm(|vm| {
            let source = vm
                .eval(
                    "globalThis.key = [0, 0, 0, 0, 0];
                     for (let i = 0; i < 5; i++)
                         Object.defineProperty(key, i, { get() { return [i]; } });
                     key",
                )
                .unwrap();
            // Without the native call that turns collection off.
            arm_gc_at_alloc(vm, k);
            let got = value::js_to_idb_key(&mut NativeContext::new_call(&mut vm.inner), source);
            assert!(armed_gc_fired(vm, k), "no collection at allocation {k}");
            let leaf = |n: u8| IdbKey::Array(vec![IdbKey::Number(f64::from(n))]);
            assert_eq!(
                got.unwrap(),
                IdbKey::Array((0..5).map(leaf).collect()),
                "k = {k}"
            );
        });
    }
}

/// Date and binary keys are new objects, as Arrays are.
fn object_key(n: u8) -> IdbKey {
    IdbKey::Array(vec![
        IdbKey::Date(f64::from(n)),
        IdbKey::Binary(vec![n]),
        IdbKey::Date(f64::from(n) + 1.0),
    ])
}

const SHOW_OBJECT_KEY: &str =
    "([a, b, c]) => [a.getTime(), new Uint8Array(b).join(), c.getTime()].join('/')";

#[test]
fn date_and_binary_keys_are_kept_while_later_ones_are_made() {
    for k in 1..=8 {
        with_vm(|vm| {
            arm_gc_at_alloc(vm, k);
            let v = success(request::outcome_of(
                &mut vm.inner,
                RequestResult::Keys(vec![object_key(1), object_key(3)]),
                None,
            ));
            assert!(armed_gc_fired(vm, k), "no collection at allocation {k}");
            vm.set_global("converted", v);
            assert_eq!(
                render(vm, &format!("converted.map({SHOW_OBJECT_KEY})")),
                r#"["1/1/2","3/3/4"]"#,
                "k = {k}"
            );
        });
    }
}

#[test]
fn a_record_keeps_its_date_and_binary_keys() {
    for k in 1..=5 {
        with_vm(|vm| {
            let record = Record {
                key: IdbKey::Date(1.0),
                primary_key: IdbKey::Binary(vec![2]),
                value: Some(record_of(vm, "({})")),
            };
            arm_gc_at_alloc(vm, k);
            let v = success(request::outcome_of(
                &mut vm.inner,
                RequestResult::Records(vec![record]),
                None,
            ));
            assert!(armed_gc_fired(vm, k), "no collection at allocation {k}");
            vm.set_global("converted", v);
            assert_eq!(
                render(
                    vm,
                    "converted.map((r) =>
                         [r.key.getTime(), new Uint8Array(r.primaryKey).join(), r.value])"
                ),
                r#"[[1,"2",{}]]"#,
                "k = {k}"
            );
        });
    }
}

#[test]
fn converted_values_survive_a_collection_during_the_conversion() {
    let source = "({ a: [{ b: [] }, {}], c: { d: {} } })";
    for k in 1..=7 {
        with_vm(|vm| {
            let record = record_of(vm, source);
            arm_gc_at_alloc(vm, k);
            let v = deserialize_from_storage(&mut vm.inner, record).unwrap();
            assert!(armed_gc_fired(vm, k), "no collection at allocation {k}");
            vm.set_global("converted", v);
            assert_eq!(
                render(vm, "converted"),
                r#"{"a":[{"b":[]},{}],"c":{"d":{}}}"#,
                "k = {k}"
            );
        });
    }
}

#[test]
fn get_all_keys_results_keep_their_elements() {
    let key = |n| IdbKey::Array(vec![IdbKey::Number(n)]);
    let keys = || vec![key(1.0), key(2.0)];
    sweep(3, "[[1],[2]]", |vm| {
        success(request::outcome_of(
            &mut vm.inner,
            RequestResult::Keys(keys()),
            None,
        ))
    });
}
