//! Shared fixtures for the IndexedDB JS-surface test suite (slot
//! `#11-indexed-db-vm` / D-20a), split out of `tests_indexeddb.rs` so each
//! IDB test module stays under the repo's ~1000-line convention.
//!
//! The async model is the focus of these tests: a request's `success` /
//! `error` event fires from a **database task** drained at the `drain_tasks`
//! tail (§5.6 step 5.6), *not* inline (the boa bridge fired inline = bug, not
//! copied).  `Vm::eval` drains tasks after the top-level script returns, so
//! the pattern is: run a setup script that wires `onupgradeneeded` /
//! `onsuccess` callbacks writing into a persistent `globalThis.__log`, then
//! read `__log` in a second `eval` (by which point the post-eval drain has
//! run every queued task).

#![cfg(feature = "engine")]

use std::rc::Rc;

use elidex_ecs::{Attributes, EcsDom};
use elidex_indexeddb::{database, HeadDecision, IdbBackend, IdbTransaction, IdbTransactionMode};
use elidex_script_session::SessionCore;

use super::super::host::indexeddb::IdbTransactionState;
use super::super::host::pending_tasks::PendingTask;
use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

fn build_min_fixture(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

struct UnbindOnDrop<'a>(&'a mut Vm);

impl Drop for UnbindOnDrop<'_> {
    fn drop(&mut self) {
        self.0.unbind();
    }
}

pub(crate) fn with_vm<F, R>(f: F) -> R
where
    F: FnOnce(&mut Vm) -> R,
{
    with_bound(&mut Vm::new(), f)
}

/// Runs `f` in the only bind bracket of `vm`, over a new document. For more
/// than one bracket use a [`Page`]: a `Vm` stays with its first World.
pub(crate) fn with_bound<F, R>(vm: &mut Vm, f: F) -> R
where
    F: FnOnce(&mut Vm) -> R,
{
    Page::new().with_bound(vm, f)
}

/// A document that a `Vm` can be bound to several times.
pub(crate) struct Page {
    session: SessionCore,
    dom: EcsDom,
    doc: elidex_ecs::Entity,
}

impl Page {
    pub(crate) fn new() -> Self {
        let mut dom = EcsDom::new();
        let doc = build_min_fixture(&mut dom);
        Self {
            session: SessionCore::new(),
            dom,
            doc,
        }
    }

    /// Runs `f` in a bind bracket of `vm` over this document.
    pub(crate) fn with_bound<F, R>(&mut self, vm: &mut Vm, f: F) -> R
    where
        F: FnOnce(&mut Vm) -> R,
    {
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(vm, &mut self.session, &mut self.dom, self.doc);
        }
        let guard = UnbindOnDrop(vm);
        f(guard.0)
    }
}

pub(crate) fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?} for `{source}`"),
    }
}

pub(crate) fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?} for `{source}`"),
    }
}

pub(crate) fn eval_number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?} for `{source}`"),
    }
}

/// Defines `attempt(label, fn)`: logs to `__log` the exception `fn` throws, or
/// the outcome of the request it returns; a failed request's `error` event is
/// canceled.
pub(crate) const ATTEMPT: &str = "globalThis.attempt = (label, fn) => {
    try {
        const req = fn();
        req.onsuccess = () => __log.push(label + '=' + JSON.stringify(req.result));
        req.onerror = (e) => {
            e.preventDefault();
            __log.push(label + ':request ' + req.error.name);
        };
    } catch (e) { __log.push(label + ':' + (e.name || e)); }
};";

/// Runs `script`, then the tasks it queues, and returns `__log`.
pub(crate) fn script_log(script: &str) -> String {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             {STORED}
             {ATTEMPT}
             {script}"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.join('; ')")
    })
}

/// Runs `body` on `store`, a new store made with `options` that has an index on
/// each path of `indexes` (named by its path), in its upgrade.
pub(crate) fn in_store(options: &str, indexes: &str, body: &str) -> String {
    script_log(&format!(
        "const open = indexedDB.open('storage', 1);
         open.onupgradeneeded = () => {{
             const store = open.result.createObjectStore('s', {options});
             for (const i of {indexes}) store.createIndex(i, i);
             {body}
         }};"
    ))
}

/// Defines `log(s)`, which appends to the string `L`, and `watch(tag, target)`,
/// which logs the events of a request or transaction as `tag:type` and returns
/// it.  An `error` carries the error's name, `upgradeneeded` the old version.
/// The listeners do not refer to the target: a listener is a root of the
/// collector, so what it refers to would never be collected.
const WATCH: &str = "globalThis.L = '';
globalThis.log = (s) => { L += (L && ',') + s; };
globalThis.watch = (tag, target) => {
    for (const type of ['success', 'error', 'complete', 'abort', 'upgradeneeded']) {
        target.addEventListener(type, (e) => {
            if (e.target !== e.currentTarget) return;
            const more = { error: () => ' ' + e.target.error.name,
                           upgradeneeded: () => ' ' + e.oldVersion }[type];
            log(tag + ':' + type + (more ? more() : ''));
        });
    }
    return target;
};";

/// Creates database `name` at version 1 with `stores` (a JS list of names or of
/// `[name, options]`),
/// leaves its connection in the global `name`, and defines [`WATCH`]'s helpers
/// with an empty log.
pub(crate) fn open_stores(vm: &mut Vm, name: &str, stores: &str) {
    vm.eval(&format!(
        "{WATCH}
         {{ const o = indexedDB.open('{name}', 1);
            o.onupgradeneeded = () => {{
                for (const s of [{stores}]) o.result.createObjectStore(...[].concat(s));
            }};
            o.onsuccess = () => {{ globalThis.{name} = o.result; }}; }}"
    ))
    .unwrap();
    assert!(
        eval_bool(vm, &format!("typeof {name} === 'object'")),
        "control: {name} opened"
    );
}

/// The log of [`open_stores`], read without running any task.
pub(crate) fn logged(vm: &Vm) -> String {
    match vm.get_global("L") {
        Some(JsValue::String(id)) => vm.get_string(id),
        other => panic!("no log: {other:?}"),
    }
}

/// Runs `script` to the end of its tasks and returns what it logged.
pub(crate) fn run_logged(vm: &mut Vm, script: &str) -> String {
    vm.eval(&format!("L = ''; {{ {script} }}")).unwrap();
    logged(vm)
}

/// Runs `script` as a function: neither a microtask checkpoint nor a task
/// follows it.
pub(crate) fn call_only(vm: &mut Vm, script: &str) {
    let JsValue::Object(f) = vm
        .eval(&format!("globalThis.L = ''; () => {{ {script} }}"))
        .unwrap()
    else {
        panic!("function expected");
    };
    vm.call(f, JsValue::Undefined, &[]).unwrap();
}

/// Runs the queued tasks and returns the whole log.
pub(crate) fn finish(vm: &mut Vm) -> String {
    vm.inner.settle_tasks_and_reactions();
    logged(vm)
}

/// [`call_only`] and then its tasks, as [`run_logged`] but with nothing between
/// the calls of `script`: no checkpoint and no task.
pub(crate) fn call_logged(vm: &mut Vm, script: &str) -> String {
    call_only(vm, script);
    finish(vm)
}

/// The transaction that has `store` first in its scope; the scope of an upgrade
/// is empty, and `store` is then `""`.
pub(crate) fn txn_on<'a>(vm: &'a Vm, store: &str) -> &'a IdbTransactionState {
    let mut found = vm
        .inner
        .idb_transaction_states
        .values()
        .filter(|t| t.scope.first().map_or("", String::as_str) == store);
    let txn = found.next().expect("no such transaction");
    assert!(
        found.next().is_none(),
        "more than one transaction on {store}"
    );
    txn
}

/// Whether the next `IdbStartTransaction` is queued.
pub(crate) fn start_queued(vm: &Vm) -> bool {
    vm.inner
        .pending_tasks
        .iter()
        .any(|t| matches!(t, PendingTask::IdbStartTransaction { .. }))
}

/// A backend of the test's own, installed on `vm`.
pub(crate) fn install_backend(vm: &mut Vm) -> Rc<IdbBackend> {
    let backend = Rc::new(IdbBackend::open_in_memory().unwrap());
    vm.install_idb_backend(backend.clone());
    backend
}

/// The backend of `vm`, made now if it has none yet.
pub(crate) fn backend(vm: &mut Vm) -> Rc<IdbBackend> {
    vm.inner.ensure_idb_backend().unwrap()
}

/// Makes the next `BEGIN` fail until the result is aborted.
pub(crate) fn hold_backend(backend: &IdbBackend) -> IdbTransaction {
    let mode = IdbTransactionMode::ReadWrite;
    IdbTransaction::begin(backend.conn(), "other", Vec::new(), mode).unwrap()
}

/// Calls `run` on a new VM for each `k` from 1 while it returns true, which is
/// whether the collection it armed at allocation `k` has run.  Returns the
/// first `k` past the last allocation.
pub(crate) fn sweep_allocations(run: impl Fn(&mut Vm, usize) -> bool) -> usize {
    let mut k = 1;
    while with_vm(|vm| run(vm, k)) {
        k += 1;
    }
    k
}

/// Brings `name` to `version` in the backend, with no connection left open.
pub(crate) fn create_version(backend: &IdbBackend, name: &str, version: u64) {
    let HeadDecision::Upgrade { handle, .. } = HeadDecision::for_open(backend, name, Some(version))
    else {
        panic!("{name} is at version {version} already");
    };
    let mut upgrade = database::begin_upgrade(backend, &handle)
        .map_err(elidex_indexeddb::BackendError::from)
        .unwrap();
    upgrade.commit(backend.conn()).unwrap();
}

/// The database name, old version and new version of what other contexts have
/// been told since the last call.
pub(crate) fn announced(vm: &mut Vm) -> Vec<(String, u64, Option<u64>)> {
    vm.host_data()
        .unwrap()
        .take_pending_idb_versionchange_requests()
        .into_iter()
        .map(|r| (r.db_name, r.old_version, r.new_version))
        .collect()
}

/// Defines `show(v)`, which renders a value with its kind and all it holds, and
/// `stored(store, label, value, key)`, which adds `value`, reads it back and logs
/// to `__log` whether the two render the same, or the exception `add` threw.
pub(crate) const STORED: &str = r"globalThis.show = (v, seen = new Map()) => {
    if (typeof v === 'string') return JSON.stringify(v);
    if (typeof v === 'bigint') return v + 'n';
    if (v === null || typeof v !== 'object') return Object.is(v, -0) ? '-0' : String(v);
    if (seen.has(v)) return '^' + seen.get(v);
    seen.set(v, seen.size);
    const props = () => Object.keys(v).map((k) => k + ':' + show(v[k], seen)).join();
    const bytes = (a) => Array.from(a).join('.');
    if (Array.isArray(v)) return '[' + v.length + ';' + props() + ']';
    for (const wrapper of [Number, String, Boolean, BigInt])
        if (v instanceof wrapper) return wrapper.name + ' ' + show(v.valueOf(), seen);
    if (v instanceof Date) return 'Date ' + v.getTime();
    if (v instanceof RegExp) return 'RegExp ' + String(v);
    if (v instanceof Map) return 'Map ' + show([...v], seen);
    if (v instanceof Set) return 'Set ' + show([...v], seen);
    if (v instanceof ArrayBuffer) return 'ArrayBuffer ' + bytes(new Uint8Array(v));
    if (v instanceof DataView)
        return 'DataView ' + bytes(new Uint8Array(v.buffer, v.byteOffset, v.byteLength));
    if (v instanceof Uint8Array) return 'Uint8Array ' + bytes(v);
    if (v instanceof Blob) return 'Blob ' + v.size + ' ' + v.type;
    if (v instanceof CryptoKey)
        return 'CryptoKey ' + [v.type, v.extractable, v.algorithm.name, v.usages].join();
    if (v instanceof DOMException)
        return 'DOMException ' + show(v.name) + show(v.message) + v.code + props();
    if (v instanceof DOMRectReadOnly)
        return (v instanceof DOMRect ? 'DOMRect ' : 'DOMRectReadOnly ')
            + [v.x, v.y, v.width, v.height].map((n) => show(n)) + props();
    if (v instanceof ImageData) return 'ImageData ' + [v.width, v.height, bytes(v.data)];
    if (v instanceof Error) return 'Error ' + v.name + ' ' + show(v.message, seen) + props();
    return '{' + props() + '}';
};
globalThis.stored = (store, label, value, key) => {
    const want = show(value);
    try { store.add(value, key); } catch (e) { __log.push(label + ':' + e.name); return; }
    const g = store.get(key);
    g.onsuccess = () => {
        const got = show(g.result);
        __log.push(label + (got === want ? ':same' : ': ' + got + ' is not ' + want));
    };
};";
