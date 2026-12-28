//! IndexedDB `put`, `get` and `getAll` through script, on a store without and
//! with one index, for a small object and for an object of 300 strings.
//!
//! One sample of `put` or `get` is 10,000 requests in one transaction, and one
//! of `get_all` is one request over 1,000 records; each includes the database
//! tasks that answer. `put` overwrites the same keys every time, so the store
//! keeps one size.
//!
//! The group `idb/kept_transactions` measures one turn while script holds 0, 1,000
//! or 10,000 finished transactions of an earlier turn, a turn being one bind
//! bracket. The database is opened again in each turn, so that a build that ends
//! connections with the bracket does the same work.
//!
//! - `checkpoint`: a bracket with a microtask checkpoint and nothing else.
//! - `put_to_complete`: open, `put`, `success` and `complete`, which the next
//!   bracket checks.
//! - `turn_with_gc`: the same, and enough garbage from one native call that the
//!   end of the bracket collects.
//! - `checkpoint_with_waiting_open`: a checkpoint alone, inside a bracket in which
//!   an open waits for a connection to close.
//!
//! ```sh
//! cargo bench -p elidex-js --features engine --bench idb_put_get
//! ```

use std::time::{Duration, Instant};

use criterion::{
    criterion_group, criterion_main, BenchmarkId, Criterion, SamplingMode, Throughput,
};

use elidex_ecs::{EcsDom, Entity};
use elidex_js::vm::test_helpers::bind_vm;
use elidex_js::vm::value::JsValue;
use elidex_js::vm::Vm;
use elidex_js::ElidexJsEngine;
use elidex_script_session::{HostDriver, ScriptContext, ScriptEngine, SessionCore};

const REQUESTS: u32 = 10_000;
const RECORDS: u32 = 1_000;

/// The name, the script that builds `value`, and the key path of the index.
const VALUES: [(&str, &str, &str); 2] = [
    (
        "small",
        "var value = {a: [1, 'x', null, true]};",
        "a.length",
    ),
    (
        "strings",
        "var value = {};
         for (let i = 0; i < 300; i++) {
             value['s' + i] = ('value ' + i + ' ').padEnd(20 + (i % 21), 'x');
         }",
        "s0",
    ),
];

/// A VM bound to a document of its own. `session` and `dom` are boxed so that
/// the pointers the binding holds stay valid when the fixture moves.
struct Fixture {
    vm: Vm,
    _session: Box<SessionCore>,
    _dom: Box<EcsDom>,
}

impl Fixture {
    /// Opens a database whose store `s` holds `records` copies of the value,
    /// and defines `run(mode, body)`, one transaction.
    #[allow(unsafe_code)]
    fn new(value: &str, index: Option<&str>, records: u32) -> Self {
        let mut vm = Vm::new();
        let mut session = Box::new(SessionCore::new());
        let mut dom = Box::new(EcsDom::new());
        let document = dom.create_document_root();
        // SAFETY: both boxes live until `drop` has unbound the VM, and nothing
        // else reaches them.
        unsafe { bind_vm(&mut vm, &mut session, &mut dom, document) };
        let mut fixture = Self {
            vm,
            _session: session,
            _dom: dom,
        };
        let create_index = index.map_or(String::new(), |path| {
            format!("store.createIndex('i', '{path}');")
        });
        fixture.eval(&format!(
            "{value}
             var db, answered = 0;
             const open = indexedDB.open('bench', 1);
             open.onupgradeneeded = () => {{
                 const store = open.result.createObjectStore('s');
                 {create_index}
             }};
             open.onsuccess = () => {{ db = open.result; }};
             function run(mode, body) {{
                 const tx = db.transaction('s', mode);
                 const last = body(tx.objectStore('s'));
                 last.onsuccess = () => {{ answered++; }};
             }}"
        ));
        fixture.request(&format!(
            "run('readwrite', (s) => {{
                 let r;
                 for (let i = 0; i < {records}; i++) r = s.put(value, i);
                 return r;
             }});"
        ));
        fixture
    }

    fn eval(&mut self, source: &str) -> JsValue {
        self.vm.eval(source).expect("the bench script runs")
    }

    /// Runs `script`, which makes one `run` call, and requires its last request
    /// to have succeeded.
    fn request(&mut self, script: &str) {
        self.eval("answered = 0;");
        self.eval(script);
        match self.eval("answered") {
            JsValue::Number(1.0) => {}
            other => panic!("the last request did not succeed: {other:?}"),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.vm.unbind();
    }
}

fn bench_idb(c: &mut Criterion) {
    let put = format!(
        "run('readwrite', (s) => {{
             let r;
             for (let i = 0; i < {REQUESTS}; i++) r = s.put(value, i);
             return r;
         }});"
    );
    let get = format!(
        "run('readonly', (s) => {{
             let r;
             for (let i = 0; i < {REQUESTS}; i++) r = s.get(i);
             return r;
         }});"
    );
    let get_all = "run('readonly', (s) => s.getAll());";

    for (kind, value, path) in VALUES {
        for (indexed, index) in [("no_index", None), ("one_index", Some(path))] {
            let mut group = c.benchmark_group(format!("idb/{kind}/{indexed}"));
            group.sample_size(20);
            group.sampling_mode(SamplingMode::Flat);
            for (name, script, records) in [
                ("put", put.as_str(), REQUESTS),
                ("get", get.as_str(), REQUESTS),
                ("get_all", get_all, RECORDS),
            ] {
                group.throughput(Throughput::Elements(u64::from(records)));
                let mut fixture = Fixture::new(value, index, records);
                group.bench_function(name, |b| b.iter(|| fixture.request(script)));
            }
            group.finish();
        }
    }
}

/// A document whose script holds finished transactions. Each [`Self::turn`] is a
/// bind bracket.
struct Turns {
    engine: ElidexJsEngine,
    session: SessionCore,
    dom: EcsDom,
    document: Entity,
}

/// The transactions that one script makes.
const KEEP_CHUNK: u32 = 1000;

/// Objects of one native call whose charge is above the GC threshold of the
/// largest heap here (128 bytes for each live object).
const GARBAGE: u32 = 40_000;

impl Turns {
    fn new(kept: u32) -> Self {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let mut turns = Self {
            engine: ElidexJsEngine::new(),
            session: SessionCore::new(),
            dom,
            document,
        };
        turns.turn(|engine, _| {
            eval(
                engine,
                "globalThis.keep = [];
                 globalThis.done = 0;
                 globalThis.count = () => { done++; };
                 globalThis.take = () => { const seen = done; done = 0; return seen; };
                 globalThis.db = undefined;
                 globalThis.opened = (then) => {
                     const open = indexedDB.open('bench');
                     open.onupgradeneeded = () => { open.result.createObjectStore('s'); };
                     open.onsuccess = () => { db = open.result; then(); };
                 };
                 globalThis.put = () => {
                     const tx = db.transaction('s', 'readwrite');
                     tx.objectStore('s').put('value', 1).onsuccess = count;
                     tx.oncomplete = () => { count(); db.close(); };
                 };
                 opened(() => {});",
            );
            for _ in 0..kept / KEEP_CHUNK {
                eval(
                    engine,
                    &format!(
                        "for (let i = 0; i < {KEEP_CHUNK}; i++) {{
                             const tx = db.transaction('s');
                             tx.oncomplete = count;
                             keep.push(tx);
                         }}"
                    ),
                );
            }
            eval(engine, "db.close();");
            expect_done(engine, kept);
        });
        turns
    }

    #[allow(unsafe_code)]
    fn turn<R>(&mut self, f: impl FnOnce(&mut ElidexJsEngine, &mut ScriptContext<'_>) -> R) -> R {
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: `ctx` lives for the whole bracket, and `f` reaches the session and
        // the DOM only through the engine.
        unsafe { self.engine.with_bound(&mut ctx, f) }
    }

    /// Opens the database and puts one value, then runs `rest`; the next bracket
    /// checks that `success` and `complete` came.
    fn put_to_complete(&mut self, rest: Option<&str>) {
        self.turn(|engine, _| {
            eval(engine, "opened(put);");
            if let Some(rest) = rest {
                eval(engine, rest);
            }
        });
        self.turn(|engine, _| expect_done(engine, 2));
    }

    /// The time of `checkpoints` microtask checkpoints while an open waits.
    fn checkpoints_with_waiting_open(&mut self, checkpoints: u64) -> Duration {
        self.turn(|engine, ctx| {
            eval(
                engine,
                "opened(() => {
                     const next = indexedDB.open('bench', db.version + 1);
                     next.onblocked = count;
                     next.onsuccess = () => { count(); next.result.close(); };
                 });",
            );
            expect_done(engine, 1);
            let start = Instant::now();
            for _ in 0..checkpoints {
                engine.run_microtasks(ctx);
            }
            let elapsed = start.elapsed();
            eval(engine, "db.close();");
            expect_done(engine, 1);
            elapsed
        })
    }
}

fn eval(engine: &mut ElidexJsEngine, source: &str) -> JsValue {
    engine.vm().eval(source).expect("the bench script runs")
}

/// Requires that `count` was called `want` times since the last call of this.
fn expect_done(engine: &mut ElidexJsEngine, want: u32) {
    let done = eval(engine, "take()");
    assert_eq!(done, JsValue::Number(f64::from(want)), "events");
}

fn bench_kept_transactions(c: &mut Criterion) {
    let garbage = format!("void Array.from({{ length: {GARBAGE} }}, () => ({{}}));");
    let mut group = c.benchmark_group("idb/kept_transactions");
    group.sample_size(20);
    for kept in [0, 1_000, 10_000] {
        let mut turns = Turns::new(kept);
        group.bench_function(BenchmarkId::new("checkpoint", kept), |b| {
            b.iter(|| turns.turn(ScriptEngine::run_microtasks));
        });
        group.bench_function(BenchmarkId::new("put_to_complete", kept), |b| {
            b.iter(|| turns.put_to_complete(None));
        });
        group.bench_function(BenchmarkId::new("turn_with_gc", kept), |b| {
            b.iter(|| turns.put_to_complete(Some(&garbage)));
        });
        group.bench_function(
            BenchmarkId::new("checkpoint_with_waiting_open", kept),
            |b| {
                b.iter_custom(|iters| turns.checkpoints_with_waiting_open(iters));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_idb, bench_kept_transactions);
criterion_main!(benches);
