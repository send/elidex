//! IndexedDB: a null or undefined query (W3C Indexed Database API 3.0 "convert
//! a value to a key range", step 2): a "DataError" where the null disallowed
//! flag is true, the unbounded key range otherwise.

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_string, with_vm};

/// Runs `script` in the `success` handler of a new database (`db` in scope)
/// whose store `s` holds `{v: k * 10}` at the keys 1, 2, 3, indexed by `v` as
/// `byV`, then returns `__log`, sorted.  `logged(name, f)` logs the result of
/// the request `f` returns, or what `f` throws; `walked(name, f)` logs the
/// primary keys its cursor visits.
fn run(script: &str) -> Vec<String> {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             const called = (name, f) => {{
                 try {{ return f(); }} catch (e) {{ __log.push(name + ' threw ' + e.name); }}
             }};
             const logged = (name, f) => {{
                 const r = called(name, f);
                 if (r) r.onsuccess = () => __log.push(name + ' ' + JSON.stringify(r.result));
             }};
             const walked = (name, f) => {{
                 const r = called(name, f);
                 const seen = [];
                 if (r) r.onsuccess = () => {{
                     const c = r.result;
                     if (c) {{ seen.push(c.primaryKey); c.continue(); }}
                     else __log.push(name + ' ' + JSON.stringify(seen));
                 }};
             }};
             const o = indexedDB.open('null_query', 1);
             o.onupgradeneeded = (e) => {{
                 const s = e.target.result.createObjectStore('s');
                 s.createIndex('byV', 'v');
                 [1, 2, 3].forEach((k) => s.put({{ v: k * 10 }}, k));
             }};
             o.onsuccess = (e) => {{ const db = e.target.result; {script} }};"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.sort().join('\\n')")
            .lines()
            .map(str::to_owned)
            .collect()
    })
}

fn sorted(mut lines: Vec<String>) -> Vec<String> {
    lines.sort();
    lines
}

/// The flag is not given for `openCursor`, `openKeyCursor` and `count`; for
/// `getAll` / `getAllKeys`, null is converted as the options dictionary, whose
/// `query` is undefined ("create a request to retrieve multiple items", step
/// 9.1).
#[test]
fn null_undefined_and_an_omitted_query_are_unbounded() {
    let got = run("const s = db.transaction('s').objectStore('s');
         [['store', s, 2], ['index', s.index('byV'), 20]].forEach(([src, t, key]) => {
             [['null', [null]], ['undefined', [undefined]], ['omitted', []],
              ['key', [key]], ['range', [IDBKeyRange.lowerBound(key)]]].forEach(([q, args]) => {
                 const name = src + ' ' + q + ' ';
                 walked(name + 'openCursor', () => t.openCursor(...args));
                 walked(name + 'openKeyCursor', () => t.openKeyCursor(...args));
                 logged(name + 'count', () => t.count(...args));
                 logged(name + 'getAll', () => t.getAll(...args));
                 logged(name + 'getAllKeys', () => t.getAllKeys(...args));
             });
             [['null', null], ['undefined', undefined]].forEach(([q, v]) => {
                 const name = src + ' ' + q + ' ';
                 walked(name + 'openCursor prev', () => t.openCursor(v, 'prev'));
                 walked(name + 'openKeyCursor prev', () => t.openKeyCursor(v, 'prev'));
                 logged(name + 'getAll 2', () => t.getAll(v, 2));
                 logged(name + 'getAllKeys 2', () => t.getAllKeys(v, 2));
             });
         });");
    let mut want = Vec::new();
    for src in ["store", "index"] {
        for (q, keys, values, count) in [
            ("null", "[1,2,3]", r#"[{"v":10},{"v":20},{"v":30}]"#, 3),
            ("undefined", "[1,2,3]", r#"[{"v":10},{"v":20},{"v":30}]"#, 3),
            ("omitted", "[1,2,3]", r#"[{"v":10},{"v":20},{"v":30}]"#, 3),
            ("key", "[2]", r#"[{"v":20}]"#, 1),
            ("range", "[2,3]", r#"[{"v":20},{"v":30}]"#, 2),
        ] {
            want.push(format!("{src} {q} openCursor {keys}"));
            want.push(format!("{src} {q} openKeyCursor {keys}"));
            want.push(format!("{src} {q} count {count}"));
            want.push(format!("{src} {q} getAll {values}"));
            want.push(format!("{src} {q} getAllKeys {keys}"));
        }
        for q in ["null", "undefined"] {
            want.push(format!("{src} {q} openCursor prev [3,2,1]"));
            want.push(format!("{src} {q} openKeyCursor prev [3,2,1]"));
            want.push(format!(r#"{src} {q} getAll 2 [{{"v":10}},{{"v":20}}]"#));
            want.push(format!("{src} {q} getAllKeys 2 [1,2]"));
        }
    }
    assert_eq!(got, sorted(want));
}

/// The flag is true for `get`, `getKey` and `delete` of an object store and for
/// `get` and `getKey` of an index.
#[test]
fn null_and_undefined_are_a_data_error_where_null_is_disallowed() {
    let got = run(
        "const s = db.transaction('s', 'readwrite').objectStore('s');
         const i = s.index('byV');
         const thrown = (name, f) => {
             try { f(); __log.push(name + ' no throw'); }
             catch (e) { __log.push(name + ' ' + e.name); }
         };
         [['null', null], ['undefined', undefined]].forEach(([q, v]) => {
             thrown(q + ' store get', () => s.get(v));
             thrown(q + ' store getKey', () => s.getKey(v));
             thrown(q + ' store delete', () => s.delete(v));
             thrown(q + ' index get', () => i.get(v));
             thrown(q + ' index getKey', () => i.getKey(v));
         });
         logged('key store get', () => s.get(2));
         logged('key store getKey', () => s.getKey(2));
         logged('key index get', () => i.get(20));
         logged('key index getKey', () => i.getKey(20));
         logged('range store get', () => s.get(IDBKeyRange.lowerBound(2)));
         logged('range store getKey', () => s.getKey(IDBKeyRange.lowerBound(2)));
         logged('range index get', () => i.get(IDBKeyRange.lowerBound(20)));
         logged('range index getKey', () => i.getKey(IDBKeyRange.lowerBound(20)));
         s.delete(1);
         s.delete(IDBKeyRange.lowerBound(3));
         logged('left', () => s.getAllKeys());",
    );
    let mut want = vec!["left [2]".to_owned()];
    for q in ["null", "undefined"] {
        for op in [
            "store get",
            "store getKey",
            "store delete",
            "index get",
            "index getKey",
        ] {
            want.push(format!("{q} {op} DataError"));
        }
    }
    for q in ["key", "range"] {
        for src in ["store", "index"] {
            want.push(format!(r#"{q} {src} get {{"v":20}}"#));
            want.push(format!("{q} {src} getKey 2"));
        }
    }
    assert_eq!(got, sorted(want));
}
