//! Which objects are errors, and what follows from it: every object created with
//! an `[[ErrorData]]` slot (ECMA-262 §20.5.4) is an error to
//! `Object.prototype.toString` (§20.1.3.6 step 8) and to structured clone (HTML
//! §2.7.4 StructuredSerializeInternal step 18), and no other object is.
//!
//! Each test runs a list of named rows in one VM and reports every row that
//! failed. The IndexedDB side is in `tests_indexeddb_value.rs`.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::SessionCore;

use super::super::globals_errors::{serialized_error_name, ErrorName};
use super::super::test_helpers::bind_vm;
use super::super::value::{JsValue, ObjectKind};
use super::super::Vm;
use super::{eval_global_string, eval_string};

/// `row` records a row whose function does not return `true`. `S` is a value to
/// throw that nothing else throws.
const PRELUDE: &str = r"
var bad = [];
function row(name, f) {
    var r;
    try { r = f(); } catch (x) { r = 'threw ' + (x && x.name ? x.name + ' ' + x.message : String(x)); }
    if (r !== true) bad.push(name + ': ' + String(r));
}
function tag(x) { return Object.prototype.toString.call(x); }
function own(o, k) { return Object.prototype.hasOwnProperty.call(o, k); }
function proto(o) { return Object.getPrototypeOf(o); }
function hid(o, k, v) {
    Object.defineProperty(o, k, { value: v, enumerable: false, writable: true, configurable: true });
    return o;
}
function acc(o, k, get, enumerable) {
    Object.defineProperty(o, k, { get, enumerable, configurable: true });
    return o;
}
function thrown(f) { try { f(); return 'nothing'; } catch (x) { return x; } }
function uncloneable(v) { return thrown(() => structuredClone(v)).name === 'DataCloneError'; }
function caught() { try { null.x; } catch (x) { return x; } }
function fn() {}
var S = {};
class E extends TypeError {}
class A extends AggregateError {}
var plainAndSub = [['plain', () => new TypeError('m')], ['subclass', () => new E('m')]];
";

fn check(rows: &str) {
    let failed = eval_string(&format!("{PRELUDE}\n{rows}\nbad.join('\\n');"));
    assert!(failed.is_empty(), "failed rows:\n{failed}");
}

// ---------------------------------------------------------------------------
// Error.isError (ECMA-262 §20.5.2.1)
// ---------------------------------------------------------------------------

#[test]
fn is_error_is_true_for_an_object_with_error_data() {
    check(
        r"
        for (const C of [Error, TypeError, RangeError, SyntaxError, ReferenceError, URIError]) {
            row('new ' + C.name, () => Error.isError(new C('m')));
        }
        row('called', () => Error.isError(Error('m')));
        row('AggregateError', () => Error.isError(new AggregateError([])));
        row('subclass', () => Error.isError(new E('m')));
        row('AggregateError subclass', () => Error.isError(new A([])));
        row('thrown by the VM', () => Error.isError(caught()));
        row('null prototype', () => Error.isError(Object.setPrototypeOf(new Error('m'), null)));
        row('frozen', () => Error.isError(Object.freeze(new Error('m'))));
        row('WebAssembly', () => Error.isError(new WebAssembly.CompileError('m')));
        row('DOMException', () => Error.isError(new DOMException('m', 'AbortError')));
        row('DOMException subclass', () => Error.isError(new (class extends DOMException {})()));
        row('thrown DOMException', () => Error.isError(thrown(() => structuredClone(fn))));
        ",
    );
}

#[test]
fn is_error_is_false_for_every_other_value() {
    check(
        r"
        for (const v of [undefined, null, true, 1, 1n, 'Error', Symbol('s'), {}, [], fn, new Date()]) {
            row('value ' + typeof v, () => Error.isError(v) === false);
        }
        row('no argument', () => Error.isError() === false);
        row('Error', () => Error.isError(Error) === false);
        row('Error.prototype', () => Error.isError(Error.prototype) === false);
        row('AggregateError.prototype', () => Error.isError(AggregateError.prototype) === false);
        row('DOMException.prototype', () => Error.isError(DOMException.prototype) === false);
        row('inherits from an error', () => Error.isError(Object.create(new Error('m'))) === false);
        row('looks like one', () => Error.isError({ name: 'Error', message: 'm', stack: '', __proto__: Error.prototype }) === false);
        ",
    );
}

#[test]
fn is_error_is_a_method_of_the_error_constructor_only() {
    check(
        r"
        row('descriptor', () => {
            const d = Object.getOwnPropertyDescriptor(Error, 'isError');
            return d.writable && !d.enumerable && d.configurable;
        });
        row('name', () => Error.isError.name === 'isError');
        row('length', () => Error.isError.length === 1);
        row('this is not read', () => (0, Error.isError)(new Error('m')));
        row('not a constructor', () => thrown(() => new Error.isError()).name === 'TypeError');
        row('no own on TypeError', () => !own(TypeError, 'isError'));
        ",
    );
}

/// An interface prototype object is not an instance of the interface.
#[test]
fn the_prototype_of_dom_exception_is_an_ordinary_object() {
    let vm = Vm::new();
    let prototype = vm.inner.dom_exception_prototype.unwrap();
    let kind = &vm.inner.get_object(prototype).kind;
    assert!(matches!(kind, ObjectKind::Ordinary));
}

/// `Object.prototype.toString` (§20.1.3.6 step 8) asks the same question. A
/// DOMException answers with its `@@toStringTag` until that is gone.
#[test]
fn a_dom_exception_without_its_tag_is_an_error_to_to_string() {
    check(
        r"
        row('with the tag', () => tag(new DOMException('m')) === '[object DOMException]');
        row('the tag', () => {
            const d = Object.getOwnPropertyDescriptor(DOMException.prototype, Symbol.toStringTag);
            return d.value === 'DOMException' && !d.writable && !d.enumerable && d.configurable;
        });
        row('without', () => {
            const e = Object.setPrototypeOf(new DOMException('m'), null);
            return tag(e) === '[object Error]';
        });
        ",
    );
}

// ---------------------------------------------------------------------------
// Creation
// ---------------------------------------------------------------------------

/// T-TAG.
#[test]
fn every_constructed_error_has_error_data() {
    check(
        r"
        class F extends Error {}
        var made = {
            'new Error': () => new Error('x'),
            'new TypeError': () => new TypeError('x'),
            'new ReferenceError': () => new ReferenceError('x'),
            'new RangeError': () => new RangeError('x'),
            'new SyntaxError': () => new SyntaxError('x'),
            'new URIError': () => new URIError('x'),
            'Error()': () => Error('x'),
            'TypeError()': () => TypeError('x'),
            'new AggregateError': () => new AggregateError([], 'x'),
            'AggregateError()': () => AggregateError([]),
            'subclass of TypeError': () => new E('x'),
            'subclass of Error': () => new F(),
        };
        for (const [name, make] of Object.entries(made)) {
            row(name, () => tag(make()) === '[object Error]' || tag(make()));
        }
        ",
    );
}

/// T-TAG-CTL. The prototypes and an object that only inherits from one have no
/// `[[ErrorData]]` (ECMA-262 §20.5.3).
#[test]
fn an_error_prototype_in_the_chain_is_not_error_data() {
    check(
        r"
        for (const [name, o] of [
            ['Object.create(Error.prototype)', Object.create(Error.prototype)],
            ['Error.prototype', Error.prototype],
            ['TypeError.prototype', TypeError.prototype],
            ['AggregateError.prototype', AggregateError.prototype],
        ]) {
            row(name, () => tag(o) === '[object Object]' || tag(o));
        }
        row('thrown by the engine', () => tag(caught()) === '[object Error]');
        row('@@toStringTag wins', () => {
            var e = new Error('m');
            e[Symbol.toStringTag] = 'X';
            return tag(e) === '[object X]';
        });
        ",
    );
}

/// T-SUB-PROTO.
#[test]
fn a_subclass_instance_keeps_the_prototype_of_new_target() {
    check(
        r"
        row('subclass', () => {
            var e = new E('m');
            return proto(e) === E.prototype && e instanceof TypeError && e.message === 'm';
        });
        ",
    );
}

/// T-ANY. PerformPromiseAny (ECMA-262 §27.5.4.3.1) rejects with "a newly created
/// AggregateError object".
#[test]
fn the_promise_any_rejection_has_error_data() {
    assert_eq!(
        eval_global_string(
            "globalThis.out = 'pending';
             Promise.any([Promise.reject(1)]).then(
                 () => { globalThis.out = 'fulfilled'; },
                 (e) => { globalThis.out = Object.prototype.toString.call(e); });",
            "out"
        ),
        "[object Error]"
    );
}

/// T-WASM. WASM JS API §5.10: each class implements the NativeError object
/// structure.
#[test]
fn wasm_errors_have_error_data() {
    check(
        r"
        for (const name of ['CompileError', 'LinkError', 'RuntimeError']) {
            row(name, () => tag(new WebAssembly[name]('m')) === '[object Error]');
        }
        row('thrown by the bridge', () => {
            var e = thrown(() => new WebAssembly.Module(new Uint8Array([0, 1, 2, 3])));
            return e instanceof WebAssembly.CompileError && tag(e) === '[object Error]';
        });
        ",
    );
}

/// T-PROMO-UPGRADE. Pins a known deviation: HTML §4.13.5 *upgrade an element*
/// step 11.3 constructs C, whose `super()` reaches a native constructor and creates
/// a fresh object, so step 11.4's SameValue test fails, the element is not upgraded
/// and has no member of the other interface. The VM passes the element itself to
/// the constructor, which must not take its kind away (`tagName` is brand-checked)
/// nor give it the state of a second interface. The PR that gives a derived
/// constructor its own receiver
/// (R-JS, `docs/plans/2026-11-vm-native-construct-contract.md` §4.2) turns this
/// test to the spec outcome.
#[test]
fn a_native_constructor_leaves_an_element_receiver_an_element() {
    for (superclass, probe, expected) in [
        ("TypeError", "el.name", "TypeError"),
        ("DOMException", "Error.isError(el)", "false"),
        (
            "DOMException",
            "refused(DOMException.prototype, 'name', 'get')",
            "TypeError",
        ),
        ("DOMRect", "Error.isError(el)", "false"),
        (
            "DOMRect",
            "refused(DOMRect.prototype, 'x', 'get')",
            "TypeError",
        ),
        (
            "DOMRect",
            "refused(DOMRect.prototype, 'x', 'set')",
            "TypeError",
        ),
        ("ImageData", "'width' in el", "false"),
        ("CountQueuingStrategy", "'highWaterMark' in el", "false"),
    ] {
        assert_eq!(
            upgraded_with(superclass, probe),
            format!("X-E {expected}"),
            "{superclass}: {probe}"
        );
    }
}

/// Upgrade an element whose class has `superclass` as its parent, and give its
/// `tagName` and `probe`.
fn upgraded_with(superclass: &str, probe: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm
        .eval(&format!(
            "var el = document.createElement('x-e');
             var reached = 0;
             class X extends HTMLElement {{
                 constructor() {{
                     super(...({superclass} === CountQueuingStrategy ? [{{ highWaterMark: 1 }}]
                         : {superclass} === ImageData ? [1, 1] : []));
                     reached += this === el ? 1 : 0;
                 }}
             }}
             var refused = (proto, name, accessor) => {{
                 const d = Object.getOwnPropertyDescriptor(proto, name);
                 try {{ d[accessor].call(el, 1); return 'nothing'; }} catch (e) {{ return e.name; }}
             }};
             customElements.define('x-e', X);
             Object.setPrototypeOf(X, {superclass});
             customElements.upgrade(el);
             reached === 1 ? el.tagName + ' ' + ({probe}) : 'the constructor did not get the element';"
        ))
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

// ---------------------------------------------------------------------------
// An error's own properties are an ordinary object's
// ---------------------------------------------------------------------------

/// T-ENUM.
#[test]
fn every_kind_of_error_enumerates_alike() {
    check(
        r#"
        function view(e) {
            var reads = 0, out = [];
            e.a = 1; e[2] = 'two'; e.b = 2;
            hid(e, 'hid', 9);
            acc(e, 'acc', () => { reads++; return 7; }, true);
            var pairs = (o) => Object.entries(o).map((p) => p.join('=')).join();
            for (const op of [
                () => { var k = []; for (var i in e) k.push(i); return k.join(); },
                () => Object.keys(e).join(),
                () => Object.values(e).join(),
                () => pairs(e),
                () => { var o = { ...e }; reads *= 10; return pairs(o); },
                () => { var o = Object.assign({}, e); reads *= 10; return pairs(o); },
                () => Object.getOwnPropertyNames(e).join(),
                () => JSON.stringify(e),
            ]) {
                reads = 0;
                out.push(op() + '#' + reads);
            }
            return out.join(' ');
        }
        var want = '2,a,b,acc#0 2,a,b,acc#0 two,1,2,7#1 2=two,a=1,b=2,acc=7#1 '
            + '2=two,a=1,b=2,acc=7#10 2=two,a=1,b=2,acc=7#10 '
            + '2,name,message,a,b,hid,acc#0 {"2":"two","a":1,"b":2,"acc":7}#1';
        for (const [name, e] of [
            ['constructed', new ReferenceError('m')],
            ['subclass', new E('m')],
            ['caught', caught()],
            ['clone', structuredClone(new RangeError('m'))],
        ]) {
            row(name, () => { var got = view(e); return got === want || got; });
        }
        "#,
    );
}

/// T-DEFINE.
#[test]
fn every_kind_of_error_takes_definitions_alike() {
    check(
        r"
        for (const [name, make] of [['constructed', () => new RangeError('m')], ['caught', caught]]) {
            var e = make();
            row(name + ' data', () => {
                Object.defineProperty(e, 'd', { value: 1, configurable: false });
                var d = Object.getOwnPropertyDescriptor(e, 'd');
                return d.value === 1 && !d.writable && !d.enumerable && !d.configurable;
            });
            row(name + ' accessor', () => {
                Object.defineProperty(e, 'g', { get() { return this === e; }, enumerable: true });
                return e.g === true;
            });
            row(name + ' refusal', () =>
                thrown(() => Object.defineProperty(e, 'd', { value: 2 })) instanceof TypeError
                && e.d === 1);
            row(name + ' index', () => {
                Object.defineProperty(e, '3', { value: 'i', enumerable: true });
                return e[3] === 'i' && Object.keys(e).join() === '3,g';
            });
        }
        row('class field', () => {
            class F extends Error { f = 1; }
            var e = new F();
            return e.f === 1 && Object.keys(e).join() === 'f';
        });
        ",
    );
}

/// T-GROUP-UNIT. The membership has no effect a script can see.
#[test]
fn plain_own_properties_are_those_of_ordinary_error_and_platform_object() {
    let mut vm = Vm::new();
    for (source, plain) in [
        ("({})", true),
        ("new Error('m')", true),
        ("new DOMRect()", true),
        ("[]", false),
        ("Object('s')", false),
        ("(function () { return arguments; })()", false),
    ] {
        let JsValue::Object(id) = vm.eval(source).unwrap() else {
            panic!("expected an object from {source}")
        };
        let kind = &vm.inner.get_object(id).kind;
        assert_eq!(kind.has_plain_own_properties(), plain, "{source}");
    }
}

// ---------------------------------------------------------------------------
// Structured clone: what an error is, and the clone's prototype
// ---------------------------------------------------------------------------

/// T-CLONE-KIND.
#[test]
fn the_clone_of_an_error_is_an_error() {
    check(
        r"
        var c = structuredClone(new TypeError('m'));
        row('tag', () => tag(c) === '[object Error]');
        row('prototype', () => c instanceof TypeError);
        row('name, message', () => c.name === 'TypeError' && c.message === 'm');
        ",
    );
}

/// T-CLONE-FAKE. HTML §2.7.4 step 25: without `[[ErrorData]]` these are ordinary
/// objects.
#[test]
fn an_object_that_only_inherits_from_an_error_prototype_clones_as_a_plain_object() {
    check(
        r"
        var forged = Object.create(Error.prototype);
        forged.k = 1;
        for (const [name, o] of [['forged', forged], ['E.prototype', E.prototype],
            ['AggregateError.prototype', AggregateError.prototype]]) {
            row(name, () => {
                var c = structuredClone(o);
                return !(c instanceof Error) && proto(c) === Object.prototype
                    && tag(c) === '[object Object]';
            });
        }
        row('enumerable property', () => structuredClone(forged).k === 1);
        var forge = () => Object.create(Error.prototype);
        row('enumerable accessor is copied as a value', () => {
            var c = structuredClone(acc(forge(), 'g', () => 7, true));
            return Object.getOwnPropertyDescriptor(c, 'g').value === 7;
        });
        row('throwing accessor', () =>
            thrown(() => structuredClone(acc(forge(), 'g', () => { throw S; }, true))) === S);
        row('stack set by script', () => {
            var o = forge();
            o.stack = 'x';
            return structuredClone(o).stack === 'x';
        });
        row('function stack', () => {
            var o = forge();
            o.stack = fn;
            return uncloneable(o);
        });
        row('E.prototype has a hidden function', () =>
            typeof E.prototype.constructor === 'function'
            && !own(structuredClone(E.prototype), 'constructor'));
        ",
    );
}

/// T-CLONE-THROWN.
#[test]
fn the_clone_of_an_engine_error_is_an_error() {
    check(
        r"
        row('caught', () => {
            var c = structuredClone(caught());
            return c instanceof TypeError && c.name === 'TypeError' && tag(c) === '[object Error]';
        });
        ",
    );
}

/// T-CLONE-SUB. HTML §2.7.7 StructuredDeserialize step 22 chooses the prototype
/// by the serialized name.
#[test]
fn a_subclass_instance_clones_as_the_error_its_name_selects() {
    check(
        r"
        var c = structuredClone(new E('m'));
        row('tag', () => tag(c) === '[object Error]');
        row('prototype', () => c instanceof TypeError && proto(c) === TypeError.prototype
            && !(c instanceof E));
        row('message', () => c.message === 'm');
        ",
    );
}

/// T-CLONE-REPROTO.
#[test]
fn an_error_with_a_replaced_prototype_clones_as_an_error() {
    check(
        r"
        for (const [name, make] of [['constructed', () => new TypeError('m')], ['caught', caught]]) {
            for (const p of [{ marker: 1 }, null]) {
                row(name + (p ? ' on an object' : ' on null'), () => {
                    var e = make(), message = e.message;
                    Object.setPrototypeOf(e, p);
                    var c = structuredClone(e);
                    return tag(c) === '[object Error]' && proto(c) === Error.prototype
                        && c.message === message && c.marker === undefined;
                });
            }
        }
        ",
    );
}

/// T-CLONE-WASM. The class names are not among the seven of HTML §2.7.4 step
/// 18.2, so the clone is on %Error.prototype%.
#[test]
fn a_wasm_error_clones_as_an_error() {
    check(
        r"
        for (const name of ['CompileError', 'LinkError', 'RuntimeError']) {
            row(name, () => {
                var c = structuredClone(new WebAssembly[name]('m'));
                return !(c instanceof WebAssembly[name]) && proto(c) === Error.prototype
                    && c.message === 'm' && tag(c) === '[object Error]';
            });
        }
        ",
    );
}

/// T-CLONE-AGG. As for the Wasm names.
#[test]
fn an_aggregate_error_clones_as_an_error() {
    check(
        r"
        var c = structuredClone(new AggregateError([], 'm'));
        row('prototype', () => !(c instanceof AggregateError) && proto(c) === Error.prototype);
        row('message', () => c.message === 'm');
        row('tag', () => tag(c) === '[object Error]');
        ",
    );
}

// ---------------------------------------------------------------------------
// Structured clone: the name (HTML §2.7.4 steps 18.1-18.2)
// ---------------------------------------------------------------------------

/// T-NAME-UNIT. While the native errors share one prototype, no script sees which
/// name was chosen.
#[test]
fn seven_names_are_serialized_and_every_other_value_is_error() {
    let mut vm = Vm::new();
    for (text, want) in [
        ("Error", ErrorName::Error),
        ("EvalError", ErrorName::EvalError),
        ("RangeError", ErrorName::RangeError),
        ("ReferenceError", ErrorName::ReferenceError),
        ("SyntaxError", ErrorName::SyntaxError),
        ("TypeError", ErrorName::TypeError),
        ("URIError", ErrorName::UriError),
        ("AggregateError", ErrorName::Error),
        ("CompileError", ErrorName::Error),
    ] {
        let name = JsValue::String(vm.inner.strings.intern(text));
        assert_eq!(serialized_error_name(&vm.inner, name), want, "{text}");
    }
    for name in [JsValue::Undefined, JsValue::Number(1.0)] {
        assert_eq!(serialized_error_name(&vm.inner, name), ErrorName::Error);
    }
}

/// T-CLONE-NAME-GET.
#[test]
fn the_name_is_read_by_get_once() {
    check(
        r"
        var n = 0;
        for (const [kind, make] of plainAndSub) {
            for (const enumerable of [true, false]) {
                var label = kind + (enumerable ? ' enumerable' : ' hidden');
                row(label, () => {
                    n = 0;
                    structuredClone(acc(make(), 'name', () => { n++; return 'TypeError'; }, enumerable));
                    return n === 1 || n;
                });
                row(label + ' throws', () =>
                    thrown(() => structuredClone(acc(make(), 'name', () => { throw S; }, enumerable))) === S);
            }
        }
        // The constructors define an own `name`, which would hide this one.
        class G extends TypeError { get name() { n++; return 'TypeError'; } }
        class T extends TypeError { get name() { throw S; } }
        row('inherited', () => {
            var e = new G('m');
            delete e.name;
            n = 0;
            structuredClone(e);
            return n === 1 || n;
        });
        row('inherited throws', () => {
            var e = new T('m');
            delete e.name;
            return thrown(() => structuredClone(e)) === S;
        });
        ",
    );
}

/// T-CLONE-NAME-NONSTRING. Step 18.2 compares the value; it does not convert it.
#[test]
fn a_name_that_is_not_a_string_selects_error() {
    check(
        r"
        row('object', () => {
            var e = new TypeError('m');
            e.name = Object.create({ toString() { throw 1; } });
            return proto(structuredClone(e)) === Error.prototype;
        });
        ",
    );
}

/// T-CLONE-NAME-STALE. Step 28.4.1 reads the containing object's values one at a
/// time, so a write made by the name getter is seen.
#[test]
fn a_name_getter_can_write_the_containing_object() {
    check(
        r"
        row('later property', () => {
            var e = new Error('m'), o = { e, k: 1 };
            acc(e, 'name', () => { o.k = 2; return 'Error'; }, false);
            var k = structuredClone(o).k;
            return k === 2 || k;
        });
        ",
    );
}

// ---------------------------------------------------------------------------
// Structured clone: own properties. HTML §2.7.4 step 18.7 leaves open which
// accompanying data is attached, so these pin VM-defined choices.
// ---------------------------------------------------------------------------

/// T-CLONE-OWN.
#[test]
fn an_error_clones_the_enumerable_properties_a_plain_object_would() {
    check(
        r"
        for (const [kind, make] of plainAndSub) {
            row(kind + ' 1 hidden and Symbol-keyed functions', () => {
                var s = Symbol('s'), e = hid(make(), 'h', fn);
                e[s] = fn;
                var c = structuredClone(e);
                return !own(c, 'h') && !own(c, s);
            });
            row(kind + ' 2 hidden and Symbol-keyed data', () => {
                var s = Symbol('s'), e = hid(make(), 'h', 5);
                e[s] = 5;
                var c = structuredClone(e);
                return !own(c, 'h') && !own(c, s);
            });
            row(kind + ' 3 accessor', () => {
                var n = 0, c = structuredClone(acc(make(), 'k', () => { n++; return 7; }, true));
                var d = Object.getOwnPropertyDescriptor(c, 'k');
                return d !== undefined && d.value === 7 && n === 1;
            });
            row(kind + ' 4 data', () => {
                var e = make();
                e.code = 42; e.status = 404; e[2] = 'two';
                var c = structuredClone(e);
                return c.code === 42 && c.status === 404 && c[2] === 'two'
                    && Object.keys(c).join() === '2,code,status' || Object.keys(c).join();
            });
            row(kind + ' 5 throwing accessor', () =>
                thrown(() => structuredClone(acc(make(), 'k', () => { throw S; }, true))) === S);
            row(kind + ' 6 no snapshot of values', () => {
                var e = make();
                e.p = { get g() { e.z = 2; return 1; } };
                e.z = 1;
                var z = structuredClone(e).z;
                return z === 2 || z;
            });
            row(kind + ' 7 stack', () => {
                var e = make();
                e.stack = 'x';
                return structuredClone(e).stack === 'x';
            });
            row(kind + ' 7 function stack', () => {
                var e = make();
                e.stack = fn;
                return uncloneable(e);
            });
            row(kind + ' 8 order', () => {
                var e = make();
                e.k = 1; e.cause = 2;
                var keys = Object.keys(structuredClone(e)).join();
                return keys === 'cause,k' || keys;
            });
            row(kind + ' 9 attributes of another name', () => {
                var e = make();
                Object.defineProperty(e, 'code',
                    { value: 1, enumerable: true, writable: false, configurable: false });
                var d = Object.getOwnPropertyDescriptor(structuredClone(e), 'code');
                return d.value === 1 && d.writable && d.enumerable && d.configurable;
            });
        }
        ",
    );
}

/// T-CLONE-ACC. For `message` this is HTML §2.7.4 steps 18.3-18.4; `cause` and
/// `errors` follow the same rule (VM-defined). `name` is read with Get, and the
/// clone's is the one it selects (steps 18.1-18.2).
#[test]
fn an_accessor_under_one_of_the_four_names_is_not_copied() {
    check(
        r"
        for (const [kind, make] of plainAndSub) {
            for (const [key, calls] of [['message', 0], ['cause', 0], ['errors', 0], ['name', 1]]) {
                row(kind + ' ' + key, () => {
                    var n = 0;
                    var c = structuredClone(acc(make(), key, () => { n++; return 'TypeError'; }, true));
                    var ok = key === 'name' ? c.name === 'TypeError' : !own(c, key);
                    return ok && n === calls || 'own ' + own(c, key) + ', calls ' + n;
                });
            }
        }
        ",
    );
}

/// T-CLONE-MSG. HTML §2.7.4 steps 18.3-18.4: an own data `message` is converted
/// with ToString; §2.7.7 steps 22.10-22.11 make the clone's writable,
/// non-enumerable and configurable. A `name` that is no String selects `Error`.
#[test]
fn a_message_is_converted_and_only_a_string_name_is_copied() {
    check(
        r"
        function msg(e, v, hidden) {
            if (hidden) return hid(e, 'message', v);
            Object.defineProperty(e, 'message',
                { value: v, enumerable: true, writable: true, configurable: true });
            return e;
        }
        function converts(label, e, expected) {
            row(label, () => {
                var d = Object.getOwnPropertyDescriptor(structuredClone(e), 'message');
                return d !== undefined && d.value === expected && !d.enumerable
                    && d.writable && d.configurable || 'got ' + (d && String(d.value));
            });
        }
        for (const [kind, make] of plainAndSub) {
            for (const hidden of [false, true]) {
                var at = kind + (hidden ? ' hidden ' : ' own ');
                converts(at + 'function', msg(make(), fn, hidden), String(fn));
                converts(at + 'object', msg(make(), { toString() { return 't'; } }, hidden),
                    't');
                converts(at + 'undefined', msg(make(), undefined, hidden), 'undefined');
                row(at + 'Symbol', () => {
                    var x = thrown(() => structuredClone(msg(make(), Symbol('s'), hidden)));
                    return x.name === 'TypeError' && !(x instanceof DOMException) || String(x.name);
                });
                row(at + 'toString throws', () => thrown(() => structuredClone(
                    msg(make(), { toString() { throw S; } }, hidden))) === S);
                row(at + 'order and count', () => {
                    var log = [], e = make();
                    e.cause = { get g() { log.push('cause'); return 1; } };
                    msg(e, { toString() { log.push('toString'); return 'm'; } }, hidden);
                    acc(e, 'name', () => { log.push('name'); return 'Error'; }, false);
                    structuredClone(e);
                    return log.join() === 'name,toString,cause' || log.join();
                });
                row(at + 'function name', () => {
                    var e = make();
                    if (hidden) hid(e, 'name', fn); else e.name = fn;
                    var c = structuredClone(e);
                    return !own(c, 'name') && proto(c) === Error.prototype;
                });
            }
            row(kind + ' number name', () => {
                var e = make();
                e.name = 5;
                return !own(structuredClone(e), 'name');
            });
        }
        row('no message', () => !own(structuredClone(new TypeError()), 'message'));
        ",
    );
}

/// T-CLONE-MSG-GC: the source survives a `toString` that drops every script
/// reference to it and collects.
#[test]
fn a_message_to_string_may_drop_the_error_and_collect() {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    let got = vm
        .eval(
            "class E extends TypeError {}
             var out = [];
             for (const Ctor of [TypeError, E]) {
                 for (const enumerable of [false, true]) {
                     const o = {};
                     o.e = new Ctor('m');
                     o.e.cause = { n: 1 };
                     o.e.code = 7;
                     Object.defineProperty(o.e, 'message', { enumerable, configurable: true,
                         value: { toString() {
                             delete o.e;
                             gc();
                             for (let i = 0; i < 100; i++) ({ filler: [i] });
                             return 'text';
                         } } });
                     const c = structuredClone(o.e);
                     out.push(c.message + ':' + c.cause.n + ':' + c.code);
                 }
             }
             out.join()",
        )
        .unwrap();
    let JsValue::String(id) = got else {
        panic!("expected a string, got {got:?}");
    };
    assert_eq!(vm.get_string(id), "text:1:7,text:1:7,text:1:7,text:1:7");
}

/// T-CLONE-CAUSE.
#[test]
fn cause_and_errors_are_cloned_deeply_whether_hidden_or_not() {
    check(
        r"
        for (const [kind, make, Agg] of [
            ['plain', () => new TypeError('m'), AggregateError],
            ['subclass', () => new E('m'), A],
        ]) {
            for (const hidden of [false, true]) {
                row(kind + (hidden ? ' hidden' : ' assigned') + ' cause', () => {
                    var e = make(), v = { n: 1 };
                    if (hidden) hid(e, 'cause', v); else e.cause = v;
                    var c = structuredClone(e), d = Object.getOwnPropertyDescriptor(c, 'cause');
                    return d !== undefined && d.value.n === 1 && d.value !== v
                        && d.enumerable === !hidden;
                });
            }
            row(kind + ' errors', () => {
                var v = { n: 1 }, c = structuredClone(new Agg([v], 'm'));
                return own(c, 'errors') && c.errors[0].n === 1 && c.errors[0] !== v
                    && c.message === 'm' && !Object.keys(c).length;
            });
            row(kind + ' hidden function cause', () => uncloneable(hid(make(), 'cause', fn)));
            row(kind + ' function in errors', () => uncloneable(new Agg([fn])));
            row(kind + ' getter in a hidden cause throws', () =>
                thrown(() => structuredClone(hid(make(), 'cause', { get g() { throw S; } }))) === S);
            row(kind + ' getter in errors throws', () =>
                thrown(() => structuredClone(new Agg([{ get g() { throw S; } }]))) === S);
            row(kind + ' errors written while cause is cloned', () => {
                var e = make();
                e.cause = { get g() { e.errors = 2; return 1; } };
                e.errors = 1;
                var got = structuredClone(e).errors;
                return got === 2 || got;
            });
        }
        ",
    );
}

/// T-CLONE-MEMO. HTML §2.7.4 step 27 records the error before anything it holds
/// is visited.
#[test]
fn a_shared_or_cyclic_error_is_cloned_once() {
    check(
        r"
        for (const [kind, make] of plainAndSub.concat([['caught', caught]])) {
            row(kind + ' assigned self cause', () => {
                var e = make();
                e.cause = e;
                var c = structuredClone(e);
                return c !== e && c.cause === c;
            });
            row(kind + ' hidden self cause', () => {
                var e = make();
                hid(e, 'cause', e);
                var c = structuredClone(e);
                return c !== e && c.cause === c;
            });
            row(kind + ' cycle through an object', () => {
                var e = make(), o = { e };
                e.o = o;
                var c = structuredClone(o);
                return c !== o && c.e.o === c;
            });
            row(kind + ' twice in an array', () => {
                var e = make(), c = structuredClone([e, e]);
                return c[0] !== e && c[0] === c[1];
            });
            row(kind + ' at two depths', () => {
                var e = make(), c = structuredClone({ a: e, b: { e } });
                return c.a !== e && c.a === c.b.e;
            });
        }
        ",
    );
}
