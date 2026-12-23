//! IndexedDB key paths: what a path reads from a value (§7.1), the step 11
//! `DataError`s of add()/put(), and which paths are valid (§2.5).

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_string, with_vm};

/// §2.6 / §6.1 store a record step 5.1: an index key is the §7.1 extraction on
/// the stored value, for records put after and before `createIndex`.
#[test]
fn x20_index_keys_follow_the_key_path_algorithm() {
    for index_first in [true, false] {
        with_vm(|vm| {
            vm.eval(&format!(
                "globalThis.__log = [];
                 const o = indexedDB.open('x20', 1);
                 o.onupgradeneeded = (e) => {{
                     const s = e.target.result.createObjectStore('s');
                     const index = () => {{
                         s.createIndex('len', 's.length');
                         s.createIndex('whole', '');
                         s.createIndex('tags', 'tags', {{ multiEntry: true }});
                         s.createIndex('n', 'n');
                         s.createIndex('t', 't');
                     }};
                     if ({index_first}) index();
                     s.put({{ s: 'abc' }}, 1);
                     s.put('v', 2);
                     s.put({{ tags: [1, 1, {{}}, 2] }}, 3);
                     s.put({{ n: null }}, 4);
                     // Storage-form difference: the clone's String wrapper is an
                     // invalid key, the stored JSON holds 'ab'
                     // (#11-idb-structured-clone-storage).
                     s.put({{ t: new String('ab') }}, 5);
                     if (!{index_first}) index();
                 }};
                 o.onsuccess = (e) => {{
                     const s = e.target.result.transaction('s').objectStore('s');
                     const read = (name, req) => {{
                         req.onsuccess = () => __log.push(name + '=' + req.result);
                     }};
                     read('len', s.index('len').getKey(3));
                     read('whole', s.index('whole').getKey('v'));
                     read('wholeCount', s.index('whole').count());
                     read('tag1', s.index('tags').getKey(1));
                     read('tag2', s.index('tags').getKey(2));
                     read('tagCount', s.index('tags').count());
                     read('nCount', s.index('n').count());
                     read('t', s.index('t').getKey('ab'));
                 }};"
            ))
            .unwrap();
            assert_eq!(
                eval_string(vm, "globalThis.__log.join(',')"),
                "len=1,whole=2,wholeCount=1,tag1=3,tag2=3,tagCount=2,nCount=0,t=5",
                "index_first: {index_first}"
            );
        });
    }
}

/// §4.5 add or put steps 11.1, 11.2 and 11.4.2.
#[test]
fn x15_put_step_11_throws_data_error_at_the_call() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__log = [];
             const o = indexedDB.open('x15', 1);
             o.onupgradeneeded = (e) => {
                 const db = e.target.result;
                 db.createObjectStore('gen', { keyPath: 'id', autoIncrement: true });
                 db.createObjectStore('deep', { keyPath: 'a.b', autoIncrement: true });
                 db.createObjectStore('len', { keyPath: 's.length' });
             };
             o.onsuccess = (e) => {
                 const tx = e.target.result.transaction(['gen', 'deep', 'len'], 'readwrite');
                 const attempt = (name, value) => {
                     try {
                         const req = tx.objectStore(name).put(value);
                         req.onsuccess = () => __log.push(name + '=' + req.result);
                         req.onerror = (ev) => {
                             ev.preventDefault();
                             __log.push(name + ':request ' + req.error.name);
                         };
                     } catch (err) { __log.push(name + ':' + err.name); }
                 };
                 attempt('gen', { id: {} });     // 11.2: invalid key
                 attempt('deep', { a: 1 });      // 11.4.2: cannot inject
                 attempt('len', { s: 'abc' });   // 11.1: String length
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(',')"),
            "gen:DataError,deep:DataError,len=3"
        );
    });
}

/// §4.5 createIndex step 7: a valid key path (§2.5) is built of ECMAScript
/// `IdentifierName`s (ECMA-262 §12.7.1), not only ASCII ones.
#[test]
fn x21_create_index_accepts_unicode_identifier_names() {
    with_vm(|vm| {
        vm.eval(
            r"globalThis.__log = [];
             const o = indexedDB.open('x21', 1);
             o.onupgradeneeded = (e) => {
                 const s = e.target.result.createObjectStore('s');
                 for (const path of ['café', '名前', 'a.$b', 'a\u200Cb', 'a.0']) {
                     try { s.createIndex(path, path); __log.push('ok'); }
                     catch (err) { __log.push(err.name); }
                 }
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(',')"),
            "ok,ok,ok,ok,SyntaxError"
        );
    });
}
