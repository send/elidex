//! The order of the getter calls of HTML §2.7.4 StructuredSerializeInternal,
//! through `structuredClone` and through `put`, whose clone step is the same.

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;
use super::tests_indexeddb_common::with_vm;
use super::tests_serialize_results::{run_out, Path, PRELUDE};

struct Case {
    name: &'static str,
    /// Statements that define `v`; getters log to `L`.
    make: &'static str,
    /// An expression over the clone `c`.
    check: &'static str,
    log: &'static str,
    result: &'static str,
}

/// `show` lists an Array's length and elements. `once` defines a getter element
/// or property that logs, runs `effect` and gives `value`.
const HELPERS: &str = r"
var L = [];
function show(a) {
    var s = [];
    for (var i = 0; i < a.length; i++) {
        s.push(!own(a, i) ? 'hole' : typeof a[i] === 'object' && a[i] !== null
            ? '{' + Object.keys(a[i]).join() + '}' : String(a[i]));
    }
    return a.length + ':' + s.join();
}
function getter(o, k, name, value, effect) {
    Object.defineProperty(o, k, {
        get() { L.push(name); if (effect) effect(); return value; },
        enumerable: true, configurable: true,
    });
    return o;
}
function logged(name, effect) { return getter({}, 'x', name, 1, effect); }
function churn() { gc(); for (var i = 0; i < 100; i++) ({ filler: [i] }); }
";

fn vm_with_gc(vm: &mut Vm) {
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
}

fn check_order(cases: &[Case]) {
    let mut bad = Vec::new();
    for case in cases {
        let Case { make, check, .. } = case;
        for &path in Path::ALL {
            let cloned = with_vm(|vm| {
                path.install(vm);
                vm_with_gc(vm);
                run_out(
                    vm,
                    &format!(
                        "{PRELUDE}{HELPERS}{make}
                         var result;
                         try {{ var c = structuredClone(v); result = String({check}); }}
                         catch (x) {{ result = 'throws ' + x.name; }}
                         out = L.join() + ' | ' + result;"
                    ),
                )
            });
            let want = format!("{} | {}", case.log, case.result);
            if cloned != want {
                bad.push(format!(
                    "{} (structuredClone, {path:?}): got `{cloned}`, want `{want}`",
                    case.name
                ));
            }
        }
        let put = with_vm(|vm| {
            vm_with_gc(vm);
            run_out(
                vm,
                &format!(
                    "{PRELUDE}{HELPERS}{make}
                     const open = indexedDB.open('db', 1);
                     open.onupgradeneeded = () => {{ open.result.createObjectStore('s'); }};
                     open.onsuccess = () => {{
                         const s = open.result.transaction('s', 'readwrite').objectStore('s');
                         try {{ s.put(v, 1); }} catch (x) {{}}
                         out = L.join();
                     }};"
                ),
            )
        });
        if put != case.log {
            bad.push(format!(
                "{} (put): got `{put}`, want `{}`",
                case.name, case.log
            ));
        }
    }
    assert!(bad.is_empty(), "failed cases:\n{}", bad.join("\n"));
}

#[test]
fn getters_run_once_in_the_order_of_the_algorithm() {
    check_order(&[
        Case {
            name: "objects in a Map in an Array",
            make: "var a = getter(getter({}, 'p', 'p', 1), 'q', 'q', 2);
                   var v = [new Map([['a', a], [logged('key'), logged('value')]]), logged('after')];",
            check: "c[0].get('a').p + c[0].get('a').q",
            log: "p,q,key,value,after",
            result: "3",
        },
        Case {
            name: "an Error",
            make: "var v = new Error();
                   v.cause = logged('cause');
                   v.errors = logged('errors');
                   Object.defineProperty(v, 'message', {configurable: true, writable: true,
                       value: {toString() { L.push('message'); return 'm'; }}});
                   Object.defineProperty(v, 'name', {configurable: true,
                       get() { L.push('name'); return 'Error'; }});
                   getter(v, 'extra', 'extra', 1);",
            check: "c.message + c.cause.x + c.errors.x + c.extra",
            log: "name,message,cause,errors,extra",
            result: "m111",
        },
        Case {
            name: "a getter deletes a later property",
            make: "var v = {};
                   getter(v, 'a', 'a', 1, () => { delete v.b; });
                   getter(v, 'b', 'b', 2);
                   getter(v, 'c', 'c', 3);",
            check: "Object.keys(c).join()",
            log: "a,c",
            result: "a,c",
        },
        Case {
            name: "a getter empties the Map being walked",
            make: "var v = new Map();
                   v.set(1, logged('first', () => { v.clear(); }));
                   v.set(2, logged('second'));",
            check: "c.size + ' ' + c.get(2).x",
            log: "first,second",
            result: "2 1",
        },
        Case {
            name: "a getter drops a later value and collects",
            make: "var v = new Map();
                   v.set('a', logged('a', () => { v.delete('b'); churn(); }));
                   v.set('b', getter({}, 'y', 'y', 42));",
            check: "c.get('b').y",
            log: "a,y",
            result: "42",
        },
        Case {
            name: "an Error's name getter drops the Error and collects",
            make: "var v = {e: new TypeError('m')};
                   v.e.cause = getter({}, 'n', 'cause', 7);
                   Object.defineProperty(v.e, 'name', {configurable: true,
                       get() { L.push('name'); delete v.e; churn(); return 'TypeError'; }});",
            check: "c.e.message + ' ' + c.e.cause.n",
            log: "name,cause",
            result: "m 7",
        },
        // The call of the getter roots the Error itself; the conversion does not.
        Case {
            name: "the conversion of an Error's message collects after the getter dropped the Error",
            make: "var v = {e: new TypeError()};
                   v.e.cause = getter({}, 'n', 'cause', 7);
                   Object.defineProperty(v.e, 'message', {configurable: true, writable: true,
                       value: {toString() { L.push('message'); churn(); return 'm'; }}});
                   Object.defineProperty(v.e, 'name', {configurable: true,
                       get() { L.push('name'); delete v.e; return 'TypeError'; }});",
            check: "c.e.message + ' ' + c.e.cause.n",
            log: "name,message,cause",
            result: "m 7",
        },
    ]);
}

#[test]
fn an_array_that_starts_with_primitives() {
    check_order(&[
        Case {
            name: "accessor element",
            make: "var v = [1, 2, 3]; getter(v, 1, 'g', 20);",
            check: "show(c)",
            log: "g",
            result: "3:1,20,3",
        },
        Case {
            name: "hole",
            make: "var v = [1, , logged('x')];",
            check: "show(c)",
            log: "x",
            result: "3:1,hole,{x}",
        },
        Case {
            name: "hole over an indexed Array.prototype",
            make: "getter(Array.prototype, 1, 'proto', 9); var v = [1, , logged('x')];",
            // `show` builds an Array, which cannot grow past the accessor.
            check: "(delete Array.prototype[1], show(c))",
            log: "x",
            result: "3:1,hole,{x}",
        },
        Case {
            name: "hidden element",
            make: "var v = [1, 2, logged('x')];
                   Object.defineProperty(v, 1, {enumerable: false});",
            check: "show(c)",
            log: "x",
            result: "3:1,hole,{x}",
        },
        Case {
            name: "object among primitives",
            make: "var v = [1, 2, logged('x'), 4, 5];",
            check: "show(c)",
            log: "x",
            result: "5:1,2,{x},4,5",
        },
        Case {
            name: "frozen Array",
            make: "var v = Object.freeze([1, 2, logged('x')]);",
            check: "show(c) + ' ' + desc(c, 0)",
            log: "x",
            result: "3:1,2,{x} own wec",
        },
        Case {
            name: "far index",
            make: "var v = [1, logged('x')]; v[1000000] = 3;",
            check: "c.length + ' ' + Object.keys(c).join() + ' ' + c[1000000]",
            log: "x",
            result: "1000001 0,1,1000000 3",
        },
        Case {
            name: "a Symbol after a getter",
            make: "var v = [1, logged('x'), Symbol('s'), logged('unread')];",
            check: "show(c)",
            log: "x",
            result: "throws DataCloneError",
        },
    ]);
}

#[test]
fn a_getter_changes_the_array_being_walked() {
    check_order(&[
        Case {
            name: "an element's getter shortens",
            make: "var v = [0, 1, 2, 3]; getter(v, 1, 'g', 'g', () => { v.length = 2; });",
            check: "show(c)",
            log: "g",
            result: "4:0,g,hole,hole",
        },
        Case {
            name: "an element's getter lengthens",
            make: "var v = [0, 1, 2, 3]; getter(v, 1, 'g', 'g', () => { v.push(4); });",
            check: "show(c)",
            log: "g",
            result: "4:0,g,2,3",
        },
        Case {
            name: "an element's getter rewrites",
            make: "var v = [0, 1, 2, 3];
                   getter(v, 1, 'g', 'g', () => { v[0] = 'a'; v[2] = 'b'; });",
            check: "show(c)",
            log: "g",
            result: "4:0,g,b,3",
        },
        Case {
            name: "an element's getter punches a hole",
            make: "var v = [0, 1, 2, 3]; getter(v, 1, 'g', 'g', () => { delete v[2]; });",
            check: "show(c)",
            log: "g",
            result: "4:0,g,hole,3",
        },
        Case {
            name: "an inner object's getter shortens",
            make: "var v = [0, logged('x', () => { v.length = 2; }), 2, 3];",
            check: "show(c)",
            log: "x",
            result: "4:0,{x},hole,hole",
        },
        Case {
            name: "an inner object's getter lengthens",
            make: "var v = [0, logged('x', () => { v.push(4); }), 2, 3];",
            check: "show(c)",
            log: "x",
            result: "4:0,{x},2,3",
        },
        Case {
            name: "an inner object's getter rewrites",
            make: "var v = [0, logged('x', () => { v[0] = 'a'; v[2] = 'b'; }), 2, 3];",
            check: "show(c)",
            log: "x",
            result: "4:0,{x},b,3",
        },
        Case {
            name: "an inner object's getter punches a hole",
            make: "var v = [0, logged('x', () => { delete v[2]; }), 2, 3];",
            check: "show(c)",
            log: "x",
            result: "4:0,{x},hole,3",
        },
    ]);
}
