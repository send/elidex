//! The rows of objects that no script can reach go with a collection.  What bounds
//! the rows of wasm objects and keys until then: each
//! place where such a row gets its bytes charges them to the GC, which the end of a
//! bracket starts at the threshold. A bracket, a collection and the charge come from
//! no specification (VM-defined).

#![cfg(feature = "engine")]

use std::time::{Duration, Instant};

use super::super::Vm;
use super::tests_indexeddb_common::{eval_bool, eval_string, with_vm, Page};

/// `(module (memory 16))`
const HIDDEN_MEMORY: &str = "new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0, 5,3,1,0,16])";

/// `(module (memory 16) (export "a" (memory 0)) (export "b" (memory 0)))`
const TWO_NAMES: &str = "new Uint8Array([
    0,0x61,0x73,0x6d,1,0,0,0,
    5,3,1,0,16,
    7,9,2,1,0x61,2,0,1,0x62,2,0])";

/// `g` grows a memory that is not exported by 16 pages, and `x` does that and traps:
/// `(module (memory 0)
///    (func (export "g") (drop (memory.grow (i32.const 16))))
///    (func (export "x") (drop (memory.grow (i32.const 16))) unreachable))`
const GROW: &str = "new Uint8Array([
    0,0x61,0x73,0x6d,1,0,0,0,
    1,4,1,0x60,0,0,
    3,3,2,0,0,
    5,3,1,0,0,
    7,9,2,1,0x67,0,0,1,0x78,0,1,
    10,18,2,7,0,0x41,16,0x40,0,0x1a,0x0b,8,0,0x41,16,0x40,0,0x1a,0,0x0b])";

/// `(module (memory i64 0)
///    (func (export "g") (result i64) (memory.grow (i64.const -1))))`
const GROW_64: &str = "new Uint8Array([
    0,0x61,0x73,0x6d,1,0,0,0,
    1,5,1,0x60,0,1,0x7e,
    3,2,1,0,
    5,3,1,4,0,
    7,5,1,1,0x67,0,0,
    10,8,1,6,0,0x42,0x7f,0x40,0,0x0b])";

/// 16 pages.
const MEMORY: usize = 16 * 65536;
const TABLE_ENTRIES: usize = 10_000;
const TABLE: usize = TABLE_ENTRIES * size_of::<usize>();
const KEY: usize = 100_000;

/// More than the JS objects of any script below are charged with.
const OBJECTS: usize = 6000;

fn import_key() -> String {
    format!(
        "crypto.subtle.importKey('raw', new Uint8Array({KEY}),
             {{ name: 'HMAC', hash: 'SHA-256' }}, false, ['sign']);"
    )
}

/// L1: a collection in a later bracket drops the rows of the objects that an earlier
/// one made. A new key, whose wrapper can get a collected `ObjectId`, has its own row.
#[test]
fn l1_a_collected_object_leaves_no_row() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    let rows = |vm: &Vm| {
        let vm = &vm.inner;
        [
            vm.crypto_key_states.len(),
            vm.wasm_instance_storage.len(),
            vm.idb_database_states.len(),
            vm.cache_handle_states.len(),
        ]
    };
    page.with_bound(&mut vm, |vm| {
        vm.eval(&format!(
            "crypto.subtle.generateKey({{ name: 'HMAC', hash: 'SHA-256' }}, true, ['sign'])
                 .then((key) => {{ globalThis.key = key; }});
             globalThis.instance = new WebAssembly.Instance(
                 new WebAssembly.Module({HIDDEN_MEMORY}));
             indexedDB.open('d').onsuccess = (e) => {{ globalThis.db = e.target.result; }};
             caches.open('v1').then((cache) => {{ globalThis.cache = cache; }});"
        ))
        .unwrap();
        vm.inner.collect_garbage();
    });
    assert_eq!(rows(&vm), [1; 4], "setup");
    page.with_bound(&mut vm, |vm| {
        vm.eval("key = instance = db = cache = undefined;").unwrap();
        vm.inner.collect_garbage();
    });
    assert_eq!(rows(&vm), [0; 4]);
    let kind = page.with_bound(&mut vm, |vm| {
        vm.eval(
            "crypto.subtle.generateKey(
                 { name: 'ECDSA', namedCurve: 'P-256' }, false, ['sign', 'verify'])
                 .then((pair) => { globalThis.pair = pair; });",
        )
        .unwrap();
        eval_string(vm, "pair.publicKey.type + ' ' + pair.privateKey.type")
    });
    assert_eq!(kind, "public private");
}

/// Runs `script` without a collection and checks that it charges `bytes(vm)` once.
#[track_caller]
fn charges(setup: &str, script: &str, bytes: impl Fn(&Vm) -> usize) {
    with_vm(|vm| {
        vm.eval(setup).unwrap();
        vm.inner.collect_garbage();
        assert_eq!(vm.inner.gc_bytes_since_last, 0, "setup");
        vm.inner.gc_enabled = false;
        vm.eval(script).unwrap();
        let (got, want) = (vm.inner.gc_bytes_since_last, bytes(vm));
        assert!(want > OBJECTS, "setup: {want} for {script}");
        assert!(
            (want..want + OBJECTS).contains(&got),
            "{got} bytes, not {want}, for {script}"
        );
    });
}

/// What the only module holds.
fn module_bytes(vm: &Vm) -> usize {
    let modules: Vec<_> = vm.inner.wasm_module_storage.values().collect();
    assert_eq!(modules.len(), 1, "setup");
    modules[0].module.retained_bytes()
}

#[test]
fn l2_constructors_charge_their_bytes() {
    let module = format!("globalThis.mod = new WebAssembly.Module({HIDDEN_MEMORY});");
    charges("", "new WebAssembly.Memory({ initial: 16 });", |_| MEMORY);
    charges(
        "",
        &format!("new WebAssembly.Table({{ element: 'anyfunc', initial: {TABLE_ENTRIES} }});"),
        |_| TABLE,
    );
    charges("", &module, module_bytes);
    charges(&module, "new WebAssembly.Instance(mod);", |_| MEMORY);
}

#[test]
fn l2_compile_and_instantiate_charge_their_bytes() {
    let source = format!("globalThis.source = {HIDDEN_MEMORY};");
    charges(&source, "WebAssembly.compile(source);", module_bytes);
    charges(&source, "WebAssembly.instantiate(source);", |vm| {
        module_bytes(vm) + MEMORY
    });
    charges(
        &format!("globalThis.mod = new WebAssembly.Module({HIDDEN_MEMORY});"),
        "WebAssembly.instantiate(mod);",
        |_| MEMORY,
    );
}

#[test]
fn l2_grow_charges_the_growth() {
    charges(
        "globalThis.m = new WebAssembly.Memory({ initial: 1 });",
        "m.grow(16);",
        |_| MEMORY,
    );
    charges(
        "globalThis.t = new WebAssembly.Table({ element: 'anyfunc', initial: 1 });",
        &format!("t.grow({TABLE_ENTRIES});"),
        |_| TABLE,
    );
}

/// A growth inside wasm, also one before a trap.
#[test]
fn l2_an_exported_function_charges_the_growth() {
    let instance =
        format!("globalThis.e = new WebAssembly.Instance(new WebAssembly.Module({GROW})).exports;");
    charges(&instance, "e.g();", |_| MEMORY);
    charges(
        &instance,
        "globalThis.trapped = false;
         try { e.x(); } catch (error) { trapped = error instanceof WebAssembly.RuntimeError; }
         if (!trapped) throw new Error('no trap');",
        |_| MEMORY,
    );
}

/// Two wrappers of one memory. The specification has one `Memory` object for each
/// memory of the agent's store (WASM JS API 2, "create a Memory object"), whatever
/// the names of its exports: `#11-wasm-user-import-host-fn-builder`.
#[test]
fn l2_a_memory_with_two_names_is_charged_once() {
    charges(
        &format!("globalThis.mod = new WebAssembly.Module({TWO_NAMES});"),
        "globalThis.e = new WebAssembly.Instance(mod).exports;
         if (e.a.buffer.byteLength !== e.b.buffer.byteLength) throw new Error('two memories');
         e.a.grow(0);",
        |_| MEMORY,
    );
}

#[test]
fn l2_a_key_charges_its_material() {
    charges("", &import_key(), |_| KEY);
}

/// A refused growth can be charged with almost the whole address space. Objects made
/// while the GC is off (inside a native) then still have room in the counter.
#[test]
fn l2_a_refused_growth_does_not_overflow_the_counter() {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.g =
                 new WebAssembly.Instance(new WebAssembly.Module({GROW_64})).exports.g;"
        ))
        .unwrap();
        assert!(eval_bool(
            vm,
            "[0, 1].map(() => { const old = g(); ({}); return old; })
                 .every((old) => old === -1n)"
        ));
    });
}

/// Runs `body` in each of many turns of an interval, and checks after every bracket
/// that there are at most `T / each + 1` rows, `T` being the GC threshold.
#[track_caller]
fn rows_stay_bounded(setup: &str, body: &str, each: usize, rows: fn(&Vm) -> usize) {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    page.with_bound(&mut vm, |vm| {
        vm.eval(&format!(
            "{setup} globalThis.n = 0; setInterval(() => {{ {body} n++; }}, 1000);"
        ))
        .unwrap();
        vm.inner.collect_garbage();
    });
    let start = Instant::now();
    let limit = |vm: &Vm| vm.inner.gc_threshold / each + 1;
    let turns = 4 * u32::try_from(limit(&vm)).unwrap() + 4;
    for turn in 1..=turns {
        // One interval later than the turn before, so that the callback runs once.
        let now = start + Duration::from_secs(u64::from(turn));
        page.with_bound(&mut vm, |vm| vm.inner.drain_timers(now));
        let (got, max) = (rows(&vm), limit(&vm));
        assert!(
            got <= max,
            "turn {turn} of {turns}: {got} rows, limit {max}"
        );
    }
    let ran = page.with_bound(&mut vm, |vm| eval_bool(vm, &format!("n === {turns}")));
    assert!(ran, "setup: one run for each turn");
}

fn memories(vm: &Vm) -> usize {
    vm.inner.wasm_memory_storage.len()
}

fn instances(vm: &Vm) -> usize {
    vm.inner.wasm_instance_storage.len()
}

#[test]
fn l2_memories_between_turns() {
    rows_stay_bounded(
        "",
        "new WebAssembly.Memory({ initial: 16 });",
        MEMORY,
        memories,
    );
}

#[test]
fn l2_instances_with_a_hidden_memory_between_turns() {
    rows_stay_bounded(
        &format!("globalThis.mod = new WebAssembly.Module({HIDDEN_MEMORY});"),
        "new WebAssembly.Instance(mod);",
        MEMORY,
        instances,
    );
}

#[test]
fn l2_instances_that_grow_between_turns() {
    let module = format!("globalThis.mod = new WebAssembly.Module({GROW});");
    rows_stay_bounded(
        &module,
        "new WebAssembly.Instance(mod).exports.g();",
        MEMORY,
        instances,
    );
    rows_stay_bounded(
        &module,
        "try { new WebAssembly.Instance(mod).exports.x(); } catch {}",
        MEMORY,
        instances,
    );
}

#[test]
fn l2_keys_between_turns() {
    rows_stay_bounded("", &import_key(), KEY, |vm| {
        vm.inner.crypto_key_states.len()
    });
}
