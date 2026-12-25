//! IndexedDB `put`, `get` and `getAll` through script, on a store without and
//! with one index, for a small object and for an object of 300 strings.
//!
//! One sample of `put` or `get` is 10,000 requests in one transaction, and one
//! of `get_all` is one request over 1,000 records; each includes the database
//! tasks that answer. `put` overwrites the same keys every time, so the store
//! keeps one size.
//!
//! ```sh
//! cargo bench -p elidex-js --features engine --bench idb_put_get
//! ```

use criterion::{criterion_group, criterion_main, Criterion, SamplingMode, Throughput};

use elidex_ecs::EcsDom;
use elidex_js::vm::test_helpers::bind_vm;
use elidex_js::vm::value::JsValue;
use elidex_js::vm::Vm;
use elidex_script_session::SessionCore;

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

criterion_group!(benches, bench_idb);
criterion_main!(benches);
