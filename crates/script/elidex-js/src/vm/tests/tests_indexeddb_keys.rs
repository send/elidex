//! IndexedDB keys of every type (W3C `IndexedDB` 3.0 §2.4) through the
//! operations that take or return a key: §7.4 "convert a value to a key" and
//! §7.3 "convert a key to a value".

#![cfg(feature = "engine")]

use super::super::host::array_buffer::array_buffer_detach;
use super::helpers::signal_id;
use super::tests_indexeddb_common::{eval_string, with_vm, ATTEMPT, STORED};

/// `show(key)`: the type and value of a key, in a form that tells every two
/// different keys apart.  `error(f)`: what `f` throws, or `ok`.
const SHOW: &str = "globalThis.show = (k) =>
    k instanceof Date ? 'date ' + k.getTime()
    : k instanceof ArrayBuffer ? 'bytes ' + Array.from(new Uint8Array(k)).join('.')
    : Array.isArray(k) ? '[' + k.map(show).join() + ']'
    : typeof k === 'string'
        ? 'string ' + Array.from({ length: k.length }, (_, i) => k.charCodeAt(i).toString(16)).join('.')
    : String(k);
globalThis.error = (f) => { try { f(); return 'ok'; } catch (e) { return String(e.name || e); } };";

/// Run `body` with an out-of-line store `s`, which has an index `i` on `x`, in a readwrite transaction `tx`,
/// [`SHOW`], [`ATTEMPT`] and `log(label, request)`, which logs the request's
/// result as `show` renders it; return the log.
fn run(body: &str) -> String {
    run_with("('s').createIndex('i', 'x')", body)
}

/// [`run`] with the store that `createObjectStore` followed by `store` makes.
fn run_with(store: &str, body: &str) -> String {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             {SHOW}
             {ATTEMPT}
             const log = (label, r) => {{
                 r.onsuccess = () => __log.push(label + '=' + show(r.result));
             }};
             const o = indexedDB.open('keys', 1);
             o.onupgradeneeded = () => {{
                 o.result.createObjectStore{store};
             }};
             o.onsuccess = () => {{
                 const tx = o.result.transaction('s', 'readwrite');
                 const s = tx.objectStore('s');
                 {body}
             }};"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.join('; ')")
    })
}

/// Date and binary keys: (source, what `show` gives).
const DATE_AND_BINARY: [(&str, &str); 8] = [
    ("new Date(5)", "date 5"),
    ("[new Date(5)]", "[date 5]"),
    ("new Uint8Array([1, 0, 255]).buffer", "bytes 1.0.255"),
    ("new Uint8Array([1, 0, 255])", "bytes 1.0.255"),
    ("new Uint16Array([258, 258])", "bytes 2.1.2.1"),
    (
        "new DataView(new Uint8Array([9, 0, 7, 9]).buffer, 1, 2)",
        "bytes 0.7",
    ),
    ("new ArrayBuffer(0)", "bytes "),
    ("[new Uint8Array([3]).buffer]", "[bytes 3]"),
];

#[test]
fn date_and_binary_keys_pass_every_explicit_operation() {
    for (key, shown) in DATE_AND_BINARY {
        let got = run(&format!(
            "const k = () => {key};
             __log.push('cmp=' + indexedDB.cmp(k(), k()));
             const only = IDBKeyRange.only(k());
             __log.push('only=' + show(only.lower) + '/' + show(only.upper));
             __log.push('includes=' + IDBKeyRange.bound(k(), k()).includes(k()));
             log('add', s.add('v', k()));
             log('put', s.put('w', k()));
             s.get(k()).onsuccess = (e) => __log.push('get=' + e.target.result);
             log('getKey', s.getKey(k()));
             log('getAllKeys', s.getAllKeys());
             log('range', s.getAllKeys(only));
             log('count', s.count(k()));
             log('index', s.index('i').getKey(k()));
             log('delete', s.delete(k()));
             log('left', s.count());"
        ));
        assert_eq!(
            got,
            format!(
                "cmp=0; only={shown}/{shown}; includes=true; add={shown}; put={shown}; get=w; \
                 getKey={shown}; getAllKeys=[{shown}]; range=[{shown}]; count=1; \
                 index=undefined; delete=undefined; left=0"
            ),
            "{key}"
        );
    }
}

/// §2.4 "compare two keys": number < date < string < binary < array, whatever
/// the values are.
#[test]
fn a_store_holds_its_records_in_key_order() {
    let got = run("const keys = [[], [new ArrayBuffer(0)], [new Date(9)], [9],
             new Uint8Array([0, 1]), new Uint8Array([0]), new Uint8Array([255]), new ArrayBuffer(0),
             '', 'z', '\\uD800', '\\uE000', new Date(8), new Date(-8), Infinity, -Infinity, 7];
         for (const k of keys) s.add(show(k), k);
         s.getAllKeys().onsuccess = (e) => __log.push(...e.target.result.map(show));");
    assert_eq!(
        got,
        "-Infinity; 7; Infinity; date -8; date 8; string ; string 7a; string d800; string e000; \
         bytes ; bytes 0; bytes 0.1; bytes 255; []; [9]; [date 9]; [bytes ]"
    );
}

/// §4.9: `key` and `primaryKey` are made once for each position.
#[test]
fn a_cursor_and_a_record_give_date_and_binary_keys() {
    let got = run("s.add({}, new Date(1));
         s.add({}, new Uint8Array([2]));
         s.add({}, [new Date(3), new Uint8Array([4])]);
         let seen;
         s.openCursor().onsuccess = (e) => {
             const c = e.target.result;
             if (!c) return;
             __log.push([show(c.key), show(c.primaryKey), c.key === c.key, c.key !== seen].join(' '));
             seen = c.key;
             c.continue();
         };
         s.getAllRecords().onsuccess = (e) => {
             for (const r of e.target.result) __log.push('record ' + show(r.key) + ' ' + show(r.primaryKey));
         };");
    let mut lines: Vec<_> = got.split("; ").collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            "[date 3,bytes 4] [date 3,bytes 4] true true",
            "bytes 2 bytes 2 true true",
            "date 1 date 1 true true",
            "record [date 3,bytes 4] [date 3,bytes 4]",
            "record bytes 2 bytes 2",
            "record date 1 date 1",
        ]
    );
}

/// The keys given to `continue()` and `continuePrimaryKey()`.
#[test]
fn a_cursor_continues_to_a_date_or_binary_key() {
    let got = run("for (const k of [1, new Date(1), new Date(2), 'a', new Uint8Array([1]), new Uint8Array([2])])
             s.add({ x: 1 }, k);
         const steps = [new Date(2), new Uint8Array([2])];
         s.openKeyCursor().onsuccess = (e) => {
             const c = e.target.result;
             __log.push(show(c.key));
             if (steps.length) c.continue(steps.shift());
             else __log.push(error(() => c.continue(new Date(7))));
         };
         const more = [new Date(2), new Uint8Array([1])];
         s.index('i').openKeyCursor().onsuccess = (e) => {
             const c = e.target.result;
             __log.push('index ' + show(c.primaryKey));
             if (more.length) c.continuePrimaryKey(1, more.shift());
         };");
    let on = |index: bool| {
        got.split("; ")
            .filter(|l| l.starts_with("index") == index)
            .collect::<Vec<_>>()
    };
    assert_eq!(on(false), ["1", "date 2", "bytes 2", "DataError"]);
    assert_eq!(on(true), ["index 1", "index date 2", "index bytes 1"]);
}

#[test]
fn a_key_range_of_dates_selects_by_time() {
    let got = run("for (const t of [1, 2, 3, 4]) s.add(t, new Date(t));
         s.add('number', 3);
         const range = IDBKeyRange.bound(new Date(2), new Date(4), false, true);
         __log.push(show(range.lower) + '/' + show(range.upper));
         __log.push(range.lower instanceof Date && range.lower !== range.lower);
         __log.push(error(() => IDBKeyRange.bound(new Date(2), new Date(1))));
         log('in range', s.getAllKeys(range));
         log('from', s.getAllKeys(IDBKeyRange.lowerBound(new Date(3), true)));
         log('to', s.getAllKeys(IDBKeyRange.upperBound(new Date(1))));");
    assert_eq!(
        got,
        "date 2/date 4; true; DataError; in range=[date 2,date 3]; from=[date 4]; to=[3,date 1]"
    );
}

/// §7.4 step 3, a buffer source: "a copy of the bytes held by the buffer
/// source", which for a view is its own range.
#[test]
fn a_view_is_the_key_of_its_own_bytes() {
    let got = run("const buffer = new Uint8Array([9, 9, 1, 2, 3, 4, 9, 9]).buffer;
         const plain = new Uint8Array([1, 2, 3, 4]).buffer;
         const views = [new DataView(buffer, 2, 4), new Uint16Array(buffer, 2, 2),
                        new Uint8Array(buffer).subarray(2, 6), new Float32Array(buffer.slice(2, 6))];
         __log.push(views.map((v) => indexedDB.cmp(v, plain)).join());
         __log.push(indexedDB.cmp(buffer, plain));
         s.add('found', views[0]);
         new Uint8Array(buffer).fill(0);
         for (const v of [plain, new Uint16Array(plain)])
             s.get(v).onsuccess = (e) => __log.push(e.target.result);
         log('keys', s.getAllKeys());");
    assert_eq!(got, "0,0,0,0; 1; found; found; keys=[bytes 1.2.3.4]");
}

/// §7.4: a String is a key with no further condition.
#[test]
fn a_string_with_an_unpaired_surrogate_is_a_key() {
    let got = run(
        "__log.push(indexedDB.cmp('\\uD800', '\\uFFFD'), indexedDB.cmp('\\uDC00a', '\\uDC00'));
         s.add('one', '\\uD800');
         s.add('two', ['a\\uDFFF']);
         s.add('three', '\\uFFFD');
         s.get('\\uD800').onsuccess = (e) => __log.push(e.target.result);
         log('keys', s.getAllKeys());",
    );
    assert_eq!(
        got,
        "-1; 1; one; keys=[string d800,string fffd,[string 61.dfff]]"
    );
    // In-line: the value that holds it is stored with it.
    let got = run_with(
        "('s', { keyPath: 'id' })",
        "log('put', s.put({ id: '\\uD800' }));
         s.get('\\uD800').onsuccess = (e) => __log.push('get=' + show(e.target.result.id));",
    );
    assert_eq!(got, "put=string d800; get=string d800");
}

/// §7.4 steps 2 and 3: an Array is refused where it occurs a second time, not
/// where an equal one does.
#[test]
fn an_array_that_occurs_twice_is_no_key() {
    let got = run("const a = [1];
         const cycle = []; cycle.push([cycle]);
         const key = (k) => error(() => indexedDB.cmp(k, k));
         __log.push(key([a, a]), key([a, [a]]), key(cycle), key([[1], [1]]), key(a));
         const d = new Date(1), b = new ArrayBuffer(1);
         __log.push(key([d, d, b, b]));");
    assert_eq!(got, "DataError; DataError; DataError; ok; ok; ok");
}

#[test]
fn an_invalid_date_is_no_key() {
    let got = run("const bad = new Date(NaN);
         for (const k of [bad, [bad]])
             __log.push(error(() => indexedDB.cmp(k, 1)), error(() => IDBKeyRange.only(k)),
                        error(() => s.put(1, k)), error(() => s.get(k)));");
    assert_eq!(got, ["DataError"; 8].join("; "));
}

/// §7.4 step 3: "if input is detached then return invalid value".
#[test]
fn a_detached_buffer_is_no_key() {
    with_vm(|vm| {
        vm.eval(SHOW).unwrap();
        vm.eval(
            "globalThis.b = new ArrayBuffer(4);
             globalThis.keys = [b, new Uint8Array(b), new DataView(b), [b], new Uint8Array(b, 0, 0)];
             globalThis.errors = () =>
                 keys.map((k) => error(() => indexedDB.cmp(k, k))).join();",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "errors()"), "ok,ok,ok,ok,ok");
        let id = signal_id(vm, "b");
        array_buffer_detach(&mut vm.inner, id);
        assert_eq!(
            eval_string(vm, "errors()"),
            "DataError,DataError,DataError,DataError,DataError"
        );
    });
}

/// §7.4 step 3, an Array: for each index in turn the ownership, the Get and the
/// whole conversion of the entry; the length is read once.
#[test]
fn the_getters_of_a_key_array_run_in_order() {
    let got = run("const at = (a, i, get) => Object.defineProperty(a, i, { get, configurable: true });
         const say = (what, value) => () => { __log.push(what); return value; };
         const inner = at(at([0, 0], 0, say('b0', 1)), 1, say('b1', 2));
         const outer = at(at(at([0, 0, 0], 0, say('a0', 1)), 1, say('a1', inner)), 2, say('a2', 3));
         __log.push(indexedDB.cmp(outer, [1, [1, 2], 3]));
         const bad = at(at([0, 0], 0, say('c0', {})), 1, say('c1', 1));
         __log.push(error(() => indexedDB.cmp(bad, 1)));
         const shorter = at([0, 2, 3], 0, () => { __log.push('d0'); shorter.length = 1; return 1; });
         __log.push(error(() => indexedDB.cmp(shorter, 1)));
         const longer = at([0], 0, () => { longer.push(2); return 1; });
         __log.push(indexedDB.cmp(longer, [1]));
         const thrown = {};
         try { s.put('v', at([0], 0, () => { throw thrown; })); } catch (e) { __log.push(e === thrown); }");
    assert_eq!(
        got,
        "a0; a1; b0; b1; a2; 0; c0; DataError; d0; DataError; 0; true"
    );
}

/// The maximum depth is VM-defined; an Array beyond it is refused unread.
#[test]
fn an_array_that_is_too_deep_is_refused_before_its_elements_are_read() {
    let got = run("const nest = (n) => {
             let v = Object.defineProperty([0], 0, { get() { __log.push('read ' + n); return 1; } });
             for (let i = 1; i < n; i++) v = [v];
             return v;
         };
         for (const n of [64, 65]) __log.push(error(() => indexedDB.cmp(nest(n), 1)));");
    assert_eq!(got, "read 64; ok; DataError");
}

/// A value that holds a Date or a buffer is stored and read back equal, also
/// where its key path or an index makes a key of it.
#[test]
fn a_value_holding_a_date_or_binary_key_is_stored() {
    for (key, _) in DATE_AND_BINARY {
        for (options, value, out_of_line, at, indexed) in [
            ("{ keyPath: 'id' }", "{ id: k }", "", "k", 0),
            (
                "{ keyPath: 'id', autoIncrement: true }",
                "{ id: k }",
                "",
                "k",
                0,
            ),
            ("{ keyPath: '' }", "k", "", "k", 0),
            (
                "{ keyPath: 'a.k' }",
                "{ a: Object.assign([1], { k }) }",
                "",
                "k",
                0,
            ),
            ("{}", "{ x: k }", ", 1", "1", 1),
        ] {
            let got = run_with(
                &format!("('s', {options}).createIndex('i', 'x')"),
                &format!(
                    "{STORED}
                     const k = {key}, v = {value}, want = show(v);
                     try {{ s.put(v{out_of_line}); }} catch (e) {{ __log.push(e.name); }}
                     const g = s.get({at});
                     g.onsuccess = () => __log.push('same ' + (show(g.result) === want));
                     log('count', s.count());
                     log('indexed', s.index('i').count());"
                ),
            );
            assert_eq!(
                got,
                format!("same true; count=1; indexed={indexed}"),
                "{key} {options}"
            );
        }
    }
}
