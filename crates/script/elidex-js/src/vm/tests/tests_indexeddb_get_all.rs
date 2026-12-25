//! `getAll()` / `getAllKeys()` / `getAllRecords()` with `IDBGetAllOptions`, and
//! `IDBRecord` (W3C `IndexedDB` 3.0).

#![cfg(feature = "engine")]

use std::rc::Rc;

use elidex_indexeddb::IdbBackend;

use super::super::Vm;
use super::tests_indexeddb_common::{eval_string, with_vm, Page};

/// Run `script` against a store `s` (keys 1 to 5) with the index `byTag`, whose
/// keys are "a" (1, 2), "b" (3) and "c" (4, 5), and return the logged lines,
/// sorted.  `s` and `i` are the store and index in a readonly transaction `tx`;
/// `logged` logs a request's result, `thrown` the name of what a call throws.
fn run(script: &str) -> Vec<String> {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             const show = (r) => JSON.stringify(Array.from(r, (x) =>
                 x instanceof IDBRecord ? [x.key, x.primaryKey, x.value.id]
                 : typeof x === 'object' ? x.id : x));
             const logged = (name, f) => {{
                 const r = f();
                 r.onsuccess = () => __log.push(name + ' ' + show(r.result));
             }};
             const thrown = (name, f) => {{
                 try {{ f(); __log.push(name + ' no throw'); }}
                 catch (e) {{ __log.push(name + ' ' + e.name); }}
             }};
             const o = indexedDB.open('get_all', 1);
             o.onupgradeneeded = (e) => {{
                 const s = e.target.result.createObjectStore('s', {{ keyPath: 'id' }});
                 s.createIndex('byTag', 'tag');
                 ['a', 'a', 'b', 'c', 'c'].forEach((tag, n) => s.add({{ id: n + 1, tag }}));
             }};
             o.onsuccess = (e) => {{
                 const db = e.target.result;
                 const tx = db.transaction('s');
                 const s = tx.objectStore('s');
                 const i = s.index('byTag');
                 {script}
             }};"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.sort().join('\\n')")
            .lines()
            .map(str::to_owned)
            .collect()
    })
}

fn sorted(lines: &[&str]) -> Vec<String> {
    let mut lines: Vec<String> = lines.iter().map(|&l| l.to_owned()).collect();
    lines.sort();
    lines
}

#[test]
fn the_options_dictionary_selects_range_direction_and_count() {
    let got = run(
        "logged('s values', () => s.getAll({ direction: 'prev', count: 2 }));
         logged('s keys', () => s.getAllKeys({ query: IDBKeyRange.bound(2, 4), direction: 'prevunique' }));
         logged('s empty', () => s.getAllKeys({}));
         logged('s object', () => s.getAllKeys({ count: 0 }));
         logged('i values', () => i.getAll({ direction: 'nextunique' }));
         logged('i keys', () => i.getAllKeys({ direction: 'prevunique', count: 2 }));
         logged('i query', () => i.getAllKeys({ query: 'c', direction: 'prev' }));
         logged('i ignored count', () => i.getAllKeys({ count: 1 }, 4));
         logged('s positional', () => s.getAllKeys(2, 7));
         logged('s positional range', () => s.getAll(IDBKeyRange.lowerBound(2), 2));
         logged('i positional', () => i.getAllKeys('c'));",
    );
    assert_eq!(
        got,
        sorted(&[
            "s values [5,4]",
            "s keys [4,3,2]",
            "s empty [1,2,3,4,5]",
            "s object [1,2,3,4,5]",
            "i values [1,3,4]",
            "i keys [4,3]",
            "i query [5,4]",
            "i ignored count [1]",
            "s positional [2]",
            "s positional range [2,3]",
            "i positional [4,5]",
        ])
    );
}

#[test]
fn get_all_records_of_a_store_and_an_index() {
    let got = run("logged('s all', () => s.getAllRecords());
         logged('s null', () => s.getAllRecords(null));
         logged('s prev', () => s.getAllRecords({ direction: 'prev', count: 2 }));
         logged('i all', () => i.getAllRecords(undefined));
         logged('i unique', () => i.getAllRecords({ direction: 'prevunique' }));
         logged('i range', () => i.getAllRecords({ query: 'a', count: 1 }));");
    let store = "[[1,1,1],[2,2,2],[3,3,3],[4,4,4],[5,5,5]]";
    assert_eq!(
        got,
        sorted(&[
            &format!("s all {store}"),
            &format!("s null {store}"),
            "s prev [[5,5,5],[4,4,4]]",
            r#"i all [["a",1,1],["a",2,2],["b",3,3],["c",4,4],["c",5,5]]"#,
            r#"i unique [["c",4,4],["b",3,3],["a",1,1]]"#,
            r#"i range [["a",1,1]]"#,
        ])
    );
}

#[test]
fn record_attributes_are_read_only_and_brand_checked() {
    let got = run("const r = i.getAllRecords({ count: 1 });
         r.onsuccess = () => {
             const rec = r.result[0];
             const proto = IDBRecord.prototype;
             __log.push('tag ' + Object.prototype.toString.call(rec));
             __log.push('same ' + (rec.value === rec.value));
             __log.push('own ' + Object.getOwnPropertyNames(rec).length);
             ['key', 'primaryKey', 'value'].forEach((name) => {
                 const d = Object.getOwnPropertyDescriptor(proto, name);
                 __log.push(name + ' ' + [typeof d.get, d.set, d.enumerable, d.configurable]);
                 thrown(name + ' brand', () => d.get.call({}));
             });
         };
         thrown('construct', () => new IDBRecord());");
    assert_eq!(
        got,
        sorted(&[
            "tag [object IDBRecord]",
            "same true",
            "own 0",
            "key function,,true,true",
            "key brand TypeError",
            "primaryKey function,,true,true",
            "primaryKey brand TypeError",
            "value function,,true,true",
            "value brand TypeError",
            "construct TypeError",
        ])
    );
}

#[test]
fn arguments_that_do_not_convert_throw() {
    let got = run("thrown('nan date', () => s.getAll(new Date(NaN)));
         thrown('nan', () => s.getAllKeys(NaN));
         thrown('array hole', () => s.getAll([ , 1]));
         thrown('query nan', () => i.getAll({ query: NaN }));
         thrown('count arg', () => s.getAll(null, -1));
         thrown('count big', () => i.getAllKeys(null, 4294967296));
         thrown('count nan', () => i.getAll(null, NaN));
         thrown('count member', () => s.getAll({ count: -1 }));
         thrown('count member records', () => s.getAllRecords({ count: Infinity }));
         thrown('direction', () => s.getAll({ direction: 'up' }));
         thrown('direction null', () => i.getAllRecords({ direction: null }));
         thrown('boolean', () => s.getAll(true));
         thrown('records number', () => s.getAllRecords(1));
         logged('truncated', () => s.getAllKeys(null, -0.5));");
    assert_eq!(
        got,
        sorted(&[
            "nan date DataError",
            "nan DataError",
            "array hole DataError",
            "query nan DataError",
            "count arg TypeError",
            "count big TypeError",
            "count nan TypeError",
            "count member TypeError",
            "count member records TypeError",
            "direction TypeError",
            "direction null TypeError",
            "boolean TypeError",
            "records number TypeError",
            "truncated [1,2,3,4,5]",
        ])
    );
}

/// WebIDL converts `count`, and the options of `getAllRecords()`, before the
/// method steps; the options of `getAll()` are converted by step 9.
#[test]
fn conversion_happens_on_either_side_of_the_state_checks() {
    let got = run("tx.commit();
         thrown('count', () => s.getAll(null, -1));
         thrown('records', () => s.getAllRecords({ count: -1 }));
         thrown('options', () => s.getAll({ count: -1 }));
         thrown('index options', () => i.getAllKeys({ count: -1 }));");
    assert_eq!(
        got,
        sorted(&[
            "count TypeError",
            "records TypeError",
            "options TransactionInactiveError",
            "index options TransactionInactiveError",
        ])
    );
}

#[test]
fn members_are_read_in_order_and_array_elements_once() {
    let got = run("const read = [];
         const options = {};
         ['query', 'direction', 'count'].forEach((name) => Object.defineProperty(
             options, name, { get() { read.push(name); return undefined; } }));
         logged('options', () => s.getAllKeys(options));
         __log.push('members ' + read);
         let gets = 0;
         const key = [0];
         Object.defineProperty(key, 0, { get() { gets++; return 1; } });
         logged('array', () => s.getAllKeys(key));
         __log.push('gets ' + gets);");
    assert_eq!(
        got,
        sorted(&[
            "options [1,2,3,4,5]",
            "members count,direction,query",
            "array []",
            "gets 1",
        ])
    );
}

#[test]
fn a_getter_that_aborts_the_transaction_leaves_no_request() {
    let got = run("thrown('abort', () => s.getAllKeys({ get query() { tx.abort(); } }));");
    assert_eq!(got, sorted(&["abort TransactionInactiveError"]));
}

/// A record is a copy: it outlives the bind bracket that delivered it, and the
/// backend it was read from.
#[test]
fn a_held_record_keeps_its_values() {
    with_vm(|vm| {
        vm.eval(
            "const o = indexedDB.open('held', 1);
             o.onupgradeneeded = () => o.result.createObjectStore('s').put({ n: 7 }, 1);
             o.onsuccess = () => {
                 const r = o.result.transaction('s').objectStore('s').getAllRecords();
                 r.onsuccess = () => { globalThis.held = r.result[0]; };
             };",
        )
        .unwrap();
        let held = "[held.key, held.primaryKey, held.value.n].join()";
        assert_eq!(eval_string(vm, held), "1,1,7");
        vm.unbind();
        vm.inner.collect_garbage();
        assert_eq!(eval_string(vm, held), "1,1,7");
        vm.install_idb_backend(Rc::new(IdbBackend::open_in_memory().unwrap()));
        assert_eq!(eval_string(vm, held), "1,1,7");
    });
}

/// So does a key range, and it works as a query in a later bracket.
#[test]
fn a_held_key_range_keeps_its_bounds() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    page.with_bound(&mut vm, |vm| {
        vm.eval("globalThis.held = IDBKeyRange.bound(2, 4, true);")
            .unwrap();
    });
    vm.inner.collect_garbage();
    vm.install_idb_backend(Rc::new(IdbBackend::open_in_memory().unwrap()));
    page.with_bound(&mut vm, |vm| {
        vm.eval(
            "const o = indexedDB.open('held', 1);
             o.onupgradeneeded = () => {
                 const s = o.result.createObjectStore('s');
                 for (let n = 1; n < 6; n++) s.put('v' + n, n);
             };
             o.onsuccess = () => {
                 const r = o.result.transaction('s').objectStore('s').get(held);
                 r.onsuccess = () => { globalThis.got = r.result; };
             };",
        )
        .unwrap();
        vm.install_idb_backend(Rc::new(IdbBackend::open_in_memory().unwrap()));
        let seen = "[got, held.lower, held.upper, held.lowerOpen, held.upperOpen].join()";
        assert_eq!(eval_string(vm, seen), "v3,2,4,true,false");
    });
}
