//! The release of the tables behind a document's objects, at the end of the document
//! and, for IndexedDB, when the backend is replaced.

#![cfg(feature = "engine")]

use std::rc::Rc;

use elidex_ecs::EcsDom;
use elidex_indexeddb::{IdbBackend, IdbKey};
use elidex_script_session::{HostDriver, ScriptContext, SessionCore};

use super::super::host::pending_tasks::PendingTask;
use super::super::Vm;
use super::tests_document_lifetime_brackets::FUNCREF_PARAMETER_MODULE;
use super::tests_document_lifetime_stores::FUNCREF_MODULE;
use super::tests_indexeddb_common::{
    call_only, eval_string, finish, install_backend, logged, open_stores, run_logged, with_vm,
};
use crate::tests_engine_common::with_bound_ctx;
use crate::ElidexJsEngine;

/// Defines `nameOf(f)`, the name of what `f` throws, `rejection(p)`, which leaves in
/// `out` the name of what `p` rejects with, and `wrong(x, name)`, which calls the getter
/// `name` of `x` on an object of another kind.
const NAMES: &str = "globalThis.nameOf = (f) => {
        try { f(); return 'none'; } catch (e) { return e.name; }
    };
    globalThis.rejection = (p) => {
        globalThis.out = 'none';
        p.catch((e) => { globalThis.out = e.name; });
    };
    globalThis.wrong = (x, name) => {
        let p = x;
        while (!Object.hasOwn(p, name)) p = Object.getPrototypeOf(p);
        Object.getOwnPropertyDescriptor(p, name).get.call({});
    };";

/// Makes the IndexedDB objects and keeps them.
const DATABASE: &str = "globalThis.req = indexedDB.open('d', 1);
    req.onupgradeneeded = () => {
        const s = req.result.createObjectStore('s');
        s.createIndex('i', 'p');
        s.put({ p: 1 }, 1);
    };
    req.onsuccess = () => {
        globalThis.db = req.result;
        globalThis.tx = db.transaction('s');
        globalThis.store = tx.objectStore('s');
        globalThis.index = store.index('i');
        store.openCursor().onsuccess = (e) => { globalThis.cursor = e.target.result; };
    };";

/// Makes a row in each of the 16 tables.
fn fill(vm: &mut Vm) {
    vm.eval(&format!(
        "{NAMES} {DATABASE}
         crypto.subtle.generateKey({{ name: 'HMAC', hash: 'SHA-256' }}, true, ['sign'])
             .then((key) => {{ globalThis.k = key; key.algorithm; }});
         globalThis.mod = new WebAssembly.Module({FUNCREF_MODULE});
         globalThis.i = new WebAssembly.Instance(mod);
         globalThis.f = i.exports.f;
         globalThis.m = new WebAssembly.Memory({{ initial: 1 }});
         globalThis.b = m.buffer;
         globalThis.t = new WebAssembly.Table({{ element: 'anyfunc', initial: 1 }});
         globalThis.g = new WebAssembly.Global({{ value: 'i32', mutable: true }}, 7);
         caches.open('v1').then((cache) => {{ globalThis.c = cache; }});"
    ))
    .unwrap();
}

/// The number of rows in each of the 16 tables.
fn rows(vm: &Vm) -> [(&'static str, usize); 16] {
    let vm = &vm.inner;
    [
        ("modules", vm.wasm_module_storage.len()),
        ("instances", vm.wasm_instance_storage.len()),
        ("memories", vm.wasm_memory_storage.len()),
        ("tables", vm.wasm_table_storage.len()),
        ("globals", vm.wasm_global_storage.len()),
        ("exported functions", vm.wasm_exported_func_storage.len()),
        ("memory buffers", vm.wasm_backed_buffers.len()),
        ("keys", vm.crypto_key_states.len()),
        ("key attributes", vm.crypto_key_js_cache.len()),
        ("requests", vm.idb_request_states.len()),
        ("transactions", vm.idb_transaction_states.len()),
        ("databases", vm.idb_database_states.len()),
        ("object stores", vm.idb_object_store_states.len()),
        ("indexes", vm.idb_index_states.len()),
        ("cursors", vm.idb_cursor_states.len()),
        ("caches", vm.cache_handle_states.len()),
    ]
}

fn assert_filled(vm: &Vm) {
    for (table, count) in rows(vm) {
        assert!(count > 0, "control: {table}");
    }
}

fn assert_released(vm: &Vm) {
    for (table, count) in rows(vm) {
        assert_eq!(count, 0, "{table}");
    }
    assert!(vm.inner.idb_unfinished.transactions.is_empty());
    assert!(vm.inner.idb_unfinished.open_requests.is_empty());
    assert!(vm.inner.idb_unfinished.connections.is_empty());
}

/// Checks the name of the exception of each of `cases`.
fn assert_names(vm: &mut Vm, want: &str, cases: &[&str]) {
    for case in cases {
        let got = eval_string(vm, &format!("nameOf(() => {{ {case}; }})"));
        assert_eq!(got, want, "{case}");
    }
}

/// Checks the name of what each of the promises `cases` rejects with.
fn assert_rejections(vm: &mut Vm, want: &str, cases: &[&str]) {
    for case in cases {
        vm.eval(&format!("rejection({case});")).unwrap();
        assert_eq!(eval_string(vm, "out"), want, "{case}");
    }
}

/// The members of the IndexedDB objects of [`DATABASE`] that need the state.
const DATABASE_MEMBERS: [&str; 8] = [
    "db.name",
    "db.transaction('s')",
    "tx.mode",
    "tx.objectStore('s')",
    "store.name",
    "store.get(1)",
    "index.name",
    "cursor.key",
];

/// R1 and R2: the end of the document empties the 16 tables, and a wrapper that is
/// still held then has no state, but is still of its kind.
#[test]
fn r1_r2_the_end_of_the_document_releases_the_tables() {
    let mut engine = ElidexJsEngine::new();
    let (mut session, mut dom) = (SessionCore::new(), EcsDom::new());
    let doc = dom.create_document_root();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _| {
        fill(engine.vm());
    });
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _| {
        let vm = engine.vm();
        assert_filled(vm);
        assert_names(vm, "none", &DATABASE_MEMBERS[..1]);
        assert_eq!(eval_string(vm, "String(b.byteLength)"), "65536");
    });

    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    // SAFETY: `ctx` lives for the whole call, and nothing else reaches the session or
    // the DOM meanwhile.
    #[allow(unsafe_code)]
    unsafe {
        engine.teardown_document(&mut ctx);
    }
    assert_released(engine.vm());

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _| {
        let vm = engine.vm();
        // Made after the release, so that only an argument of `r` can be without its row.
        vm.eval(&format!(
            "globalThis.r = new WebAssembly.Instance(
                 new WebAssembly.Module({FUNCREF_PARAMETER_MODULE})).exports.r;"
        ))
        .unwrap();
        assert_names(vm, "InvalidStateError", &DATABASE_MEMBERS);
        assert_names(
            vm,
            "InvalidStateError",
            &[
                "k.type",
                "structuredClone(k)",
                "i.exports",
                "m.buffer",
                "t.length",
                "g.value",
                "f()",
                "WebAssembly.Module.exports(mod)",
                "new WebAssembly.Instance(mod)",
                "t.set(0, f)",
                "new WebAssembly.Table({ element: 'anyfunc', initial: 1 }).set(0, f)",
                "new WebAssembly.Global({ value: 'anyfunc' }, f)",
                "r(f)",
                "req.result",
            ],
        );
        assert_rejections(
            vm,
            "InvalidStateError",
            &[
                "crypto.subtle.sign('HMAC', k, new Uint8Array(1))",
                "WebAssembly.instantiate(mod)",
                "c.keys()",
            ],
        );
        assert_names(
            vm,
            "TypeError",
            &[
                "wrong(k, 'type')",
                "wrong(i, 'exports')",
                "wrong(m, 'buffer')",
                "wrong(t, 'length')",
                "wrong(g, 'value')",
                "WebAssembly.Module.exports({})",
                "new WebAssembly.Instance({})",
                "new WebAssembly.Table({ element: 'anyfunc', initial: 1 }).set(0, {})",
                "new WebAssembly.Global({ value: 'anyfunc' }, {})",
                "r({})",
                "wrong(db, 'name')",
                "db.transaction.call({}, 's')",
                "wrong(req, 'result')",
                "wrong(tx, 'mode')",
                "wrong(store, 'name')",
                "wrong(index, 'name')",
                "wrong(cursor, 'key')",
            ],
        );
        assert_rejections(
            vm,
            "TypeError",
            &[
                "crypto.subtle.sign('HMAC', {}, new Uint8Array(1))",
                "c.keys.call({})",
            ],
        );
        assert_names(
            vm,
            "none",
            &[
                "db.close()",
                "db.addEventListener('close', () => {})",
                "r(null)",
            ],
        );
        assert_eq!(eval_string(vm, "String(b.byteLength)"), "0", "detached");
    });
}

/// R3: the release needs no binding.  The unfinished transaction is rolled back, so
/// that the next document on the same backend does not see its writes and can start one
/// of its own.
#[test]
fn r3_an_unbound_release_rolls_back() {
    let mut engine = ElidexJsEngine::new();
    let (mut session, mut dom) = (SessionCore::new(), EcsDom::new());
    let doc = dom.create_document_root();
    let backend = with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _| {
        let vm = engine.vm();
        let backend = install_backend(vm);
        fill(vm);
        call_only(
            vm,
            "db.transaction('s', 'readwrite').objectStore('s').put('v', 2);",
        );
        assert!(vm.inner.run_next_task());
        backend
    });
    let put = || elidex_indexeddb::ops::get(&backend, "d", "s", &IdbKey::Number(2.0)).unwrap();
    assert!(put().is_some() && !backend.conn().is_autocommit());
    assert_filled(engine.vm());

    engine.vm().teardown_document();

    assert_released(engine.vm());
    assert!(put().is_none() && backend.conn().is_autocommit());
    with_vm(|vm| {
        vm.install_idb_backend(Rc::clone(&backend));
        open_stores(vm, "d", "");
        let log = run_logged(
            vm,
            "const t = watch('t', d.transaction('s', 'readwrite'));
             t.objectStore('s').get(2).onsuccess = (e) => log('got ' + e.target.result);",
        );
        assert_eq!(log, "got undefined,t:complete");
    });
}

/// R4: so does a new backend for the objects of the old one, except the requests,
/// which are done.
#[test]
fn r4_a_backend_swap_releases_the_objects_of_the_old_backend() {
    with_vm(|vm| {
        vm.eval(&format!("{NAMES} {DATABASE}")).unwrap();
        assert_names(vm, "none", &["db.name", "tx.mode", "store.name"]);
        install_backend(vm);
        assert_names(vm, "InvalidStateError", &DATABASE_MEMBERS);
    });
}

/// R4: an open request that is out of `upgradeneeded` and has no outcome yet fails.
#[test]
fn r4_a_backend_swap_fails_an_open_request_whose_upgrade_runs() {
    with_vm(|vm| {
        open_stores(vm, "d", "'s'");
        call_only(
            vm,
            "globalThis.open = watch('open', indexedDB.open('n', 1));
             globalThis.wait = d.transaction('s').objectStore('s').get(1);",
        );
        while logged(vm).is_empty() {
            assert!(vm.inner.run_next_task());
        }
        assert_eq!(logged(vm), "open:upgradeneeded 0", "control");
        install_backend(vm);
        assert_eq!(finish(vm), "open:upgradeneeded 0", "no event");
        assert_eq!(eval_string(vm, "open.error.name"), "AbortError");
        assert_eq!(eval_string(vm, "wait.readyState"), "done");
    });
}

/// R4: the `complete` and `abort` that were queued before the swap do not fire.
#[test]
fn r4_a_backend_swap_drops_the_events_of_the_old_transactions() {
    fn run(script: &str, queued: fn(&PendingTask) -> bool, swap: bool) -> String {
        with_vm(|vm| {
            open_stores(vm, "d", "'s'");
            call_only(vm, script);
            while !vm.inner.pending_tasks.iter().any(queued) {
                assert!(vm.inner.run_next_task(), "control");
            }
            if swap {
                let backend = Rc::new(IdbBackend::open_in_memory().unwrap());
                vm.install_idb_backend(backend);
            }
            finish(vm)
        })
    }
    let transaction = "const t = watch('t', d.transaction('s', 'readwrite'));";
    let commit = format!("{transaction} t.objectStore('s').put('v', 1);");
    let abort = format!("{transaction} t.abort();");
    let committed: fn(&PendingTask) -> bool = |t| matches!(t, PendingTask::IdbCommitDone { .. });
    let aborted: fn(&PendingTask) -> bool = |t| matches!(t, PendingTask::IdbAbortDone { .. });
    for (script, queued, control) in [
        (commit, committed, "t:complete"),
        (abort, aborted, "t:abort"),
    ] {
        assert_eq!(run(&script, queued, false), control);
        assert_eq!(run(&script, queued, true), "");
    }
}
