//! Tests for the error constructors and their prototypes: one prototype for
//! each class (ECMA-262 §20.5; WebAssembly JavaScript Interface §5.10), used by
//! script, by the errors the VM throws, and by the clone.
//!
//! A test with rows runs each in one VM and reports every row that failed.

use super::super::value::{JsValue, VmError, VmErrorKind};
use super::super::Vm;
use super::eval_string;

/// `row` records a row whose function does not return `true`. `native` holds the
/// eight classes of ECMA-262, `wasm` the three of WebAssembly, and `find` gives
/// the constructor of a name from either.
const PRELUDE: &str = r"
var bad = [];
function row(name, f) {
    var r;
    try { r = f(); } catch (x) { r = 'threw ' + String(x); }
    if (r !== true) bad.push(name + ': ' + String(r));
}
function proto(o) { return Object.getPrototypeOf(o); }
function own(o, k) { return Object.prototype.hasOwnProperty.call(o, k); }
function names(o) { return Object.getOwnPropertyNames(o).join(); }
function attrs(o, k) {
    var d = Object.getOwnPropertyDescriptor(o, k);
    if (d === undefined) return 'absent';
    return (d.writable ? 'W' : '-') + (d.enumerable ? 'E' : '-') + (d.configurable ? 'C' : '-');
}
function is(o, k, value, want) {
    var got = own(o, k) ? attrs(o, k) : 'absent';
    return got === want && o[k] === value || got + ' ' + String(o[k]);
}
function thrown(f) { try { f(); return 'nothing'; } catch (x) { return x; } }
var native = ['Error', 'EvalError', 'RangeError', 'ReferenceError', 'SyntaxError',
    'TypeError', 'URIError', 'AggregateError'];
var wasm = ['CompileError', 'LinkError', 'RuntimeError'];
function find(n) { return wasm.includes(n) ? WebAssembly[n] : globalThis[n]; }
";

/// Run `rows` in `vm` and fail with every row that did not hold.
fn check_in(vm: &mut Vm, realm: &str, rows: &str) {
    let source = format!("{PRELUDE}\n{rows}\nbad.join('\\n');");
    let JsValue::String(failed) = vm.eval(&source).unwrap() else {
        panic!("{realm}: the rows did not give a string")
    };
    let failed = vm.get_string(failed);
    assert!(failed.is_empty(), "failed rows ({realm}):\n{failed}");
}

fn check(rows: &str) {
    check_in(&mut Vm::new(), "window", rows);
}

/// Run `rows` in a window, a dedicated worker and a service worker.
#[cfg(feature = "engine")]
fn check_realms(rows: &str) {
    let url = |s: &str| url::Url::parse(s).unwrap();
    let credentials = elidex_net::CredentialsMode::SameOrigin;
    let mode = elidex_plugin::EngineMode::BrowserCompat;
    check(rows);
    let script = url("https://example.com/app/worker.js");
    let mut worker = Vm::new_worker(String::new(), script.clone(), true, credentials, mode);
    check_in(&mut worker, "dedicated worker", rows);
    let scope = url("https://example.com/");
    let mut service_worker = Vm::new_service_worker(scope, script, true, credentials, mode);
    check_in(&mut service_worker, "service worker", rows);
}

/// Without the engine there is one realm.
#[cfg(not(feature = "engine"))]
fn check_realms(rows: &str) {
    check(rows);
}

// ---------------------------------------------------------------------------
// The shape of the classes
// ---------------------------------------------------------------------------

/// T-SHAPE.
#[test]
fn each_class_has_its_own_prototype_and_constructor() {
    check_realms(
        r"
        row('distinct', () => new Set(native.map(n => find(n).prototype)).size === native.length);
        for (const n of native) {
            const base = n === 'Error';
            row(n + ' parent of the prototype', () =>
                proto(find(n).prototype) === (base ? Object.prototype : Error.prototype));
            row(n + ' parent of the constructor', () =>
                proto(find(n)) === (base ? Function.prototype : Error));
            row(n + ' constructor', () => is(find(n).prototype, 'constructor', find(n), 'W-C'));
            row(n + ' name', () => is(find(n).prototype, 'name', n, 'W-C'));
            row(n + ' message', () => is(find(n).prototype, 'message', '', 'W-C'));
            row(n + ' prototype', () => attrs(find(n), 'prototype') === '---');
            row(n + ' own name', () => is(find(n), 'name', n, '--C'));
            row(n + ' tag', () =>
                Object.prototype.toString.call(find(n).prototype) === '[object Object]');
        }
        ",
    );
}

/// T-WASM-SHAPE. The attributes of `constructor` are not asserted.
#[cfg(feature = "engine")]
#[test]
fn each_wasm_class_has_its_own_prototype_under_error() {
    check_realms(
        r"
        row('distinct', () => new Set(native.concat(wasm).map(n => find(n).prototype)).size
            === native.length + wasm.length);
        for (const n of wasm) {
            row(n + ' parent of the prototype', () => proto(find(n).prototype) === Error.prototype);
            row(n + ' parent of the constructor', () => proto(find(n)) === Error);
            row(n + ' constructor', () => own(find(n).prototype, 'constructor')
                && find(n).prototype.constructor === find(n));
            row(n + ' name', () => is(find(n).prototype, 'name', n, 'W-C'));
            row(n + ' message', () => is(find(n).prototype, 'message', '', 'W-C'));
            row(n + ' prototype', () => attrs(find(n), 'prototype') === '---');
            row(n + ' own name', () => is(find(n), 'name', n, '--C'));
            row(n + ' on the namespace', () => is(WebAssembly, n, find(n), 'W-C'));
        }
        ",
    );
}

// ---------------------------------------------------------------------------
// The objects the constructors make
// ---------------------------------------------------------------------------

/// T-MAKE.
#[test]
fn a_constructed_error_is_on_the_prototype_of_its_class() {
    let classes = if cfg!(feature = "engine") {
        "native.concat(wasm)"
    } else {
        "native"
    };
    check(&format!(
        r"
        for (const n of {classes}) {{
            const aggregate = n === 'AggregateError';
            const lead = aggregate ? [[]] : [];
            for (const [how, make] of [
                ['call', (...a) => find(n)(...lead, ...a)],
                ['new', (...a) => new (find(n))(...lead, ...a)],
            ]) {{
                for (const [given, args, want] of [
                    ['a message', ['m'], 'message'],
                    ['no message', [], ''],
                    ['undefined', [undefined], ''],
                ]) {{
                    row(n + ' ' + how + ' with ' + given, () => {{
                        var e = make(...args);
                        var own = want && aggregate ? want + ',errors'
                            : aggregate ? 'errors' : want;
                        if (proto(e) !== find(n).prototype) return 'prototype';
                        if (names(e) !== own) return 'own names ' + names(e);
                        return e.message === (want ? 'm' : '') || e.message;
                    }});
                }}
            }}
        }}
        "
    ));
}

/// T-AGG-NOARG. `AggregateError ( errors, message )` step 5, GetIterator of
/// `undefined`.
#[test]
fn aggregate_error_without_errors_throws_a_type_error() {
    check(
        r"
        for (const [how, f] of [
            ['call', () => AggregateError()],
            ['new', () => new AggregateError()],
        ]) {
            row(how, () => proto(thrown(f)) === TypeError.prototype);
        }
        ",
    );
}

// ---------------------------------------------------------------------------
// The errors the VM makes
// ---------------------------------------------------------------------------

/// T-THROW.
#[test]
fn an_error_the_vm_throws_is_on_the_prototype_of_its_class() {
    check(
        r"
        for (const [n, f] of [
            ['TypeError', () => null.x],
            ['ReferenceError', () => undeclaredName],
            ['RangeError', () => new Array(-1)],
            ['SyntaxError', () => JSON.parse('{')],
            ['URIError', () => decodeURIComponent('%')],
        ]) {
            row(n + ' prototype', () => proto(thrown(f)) === find(n).prototype);
            row(n + ' own names', () => names(thrown(f)) === 'message' || names(thrown(f)));
        }
        ",
    );
}

/// T-THROW-KIND. A new kind does not compile until it has its class here.
#[test]
fn each_kind_of_vm_error_is_thrown_as_its_class() {
    let mut vm = Vm::new();
    let name = vm.inner.strings.intern("DataError");
    let kinds = [
        VmErrorKind::TypeError,
        VmErrorKind::ReferenceError,
        VmErrorKind::RangeError,
        VmErrorKind::SyntaxError,
        VmErrorKind::UriError,
        VmErrorKind::InternalError,
        VmErrorKind::CompileError,
        VmErrorKind::ResourceLimit,
        VmErrorKind::ThrowValue(JsValue::Number(1.0)),
        VmErrorKind::DomException { name },
    ];
    for kind in kinds {
        let want = match &kind {
            VmErrorKind::TypeError => "TypeError",
            VmErrorKind::ReferenceError => "ReferenceError",
            VmErrorKind::RangeError | VmErrorKind::ResourceLimit => "RangeError",
            VmErrorKind::SyntaxError | VmErrorKind::CompileError => "SyntaxError",
            VmErrorKind::UriError => "URIError",
            // VM-defined: no spec has a class for it.
            VmErrorKind::InternalError => "Error",
            // The thrown value itself.
            VmErrorKind::ThrowValue(value) => {
                let value = *value;
                let error = VmError::throw(value);
                assert_eq!(vm.inner.vm_error_to_thrown(&error), value);
                continue;
            }
            // Built only with the engine; no class of ECMA-262.
            VmErrorKind::DomException { .. } => {
                if cfg!(not(feature = "engine")) {
                    continue;
                }
                "DOMException"
            }
        };
        let label = format!("{kind:?}");
        let error = VmError {
            kind,
            message: "m".to_string(),
        };
        let thrown = vm.inner.vm_error_to_thrown(&error);
        vm.set_global("made", thrown);
        let own = if want == "DOMException" {
            ""
        } else {
            "message"
        };
        check_in(
            &mut vm,
            &label,
            &format!(
                "row('prototype', () => proto(made) === {want}.prototype);
                 row('own names', () => names(made) === '{own}' || names(made));"
            ),
        );
    }
}

/// T-ANY. PerformPromiseAny (ECMA-262 §27.5.4.3.1), with no input and when the
/// last input rejects.
#[test]
fn the_promise_any_rejection_is_an_aggregate_error() {
    for input in ["[]", "[Promise.reject(1)]"] {
        let mut vm = Vm::new();
        vm.eval(&format!(
            "var reason; Promise.any({input}).catch(e => {{ reason = e; }});"
        ))
        .unwrap();
        check_in(
            &mut vm,
            input,
            r"
            row('prototype', () => proto(reason) === AggregateError.prototype);
            row('own names', () => names(reason) === 'message,errors' || names(reason));
            ",
        );
    }
}

/// T-WASM-BRIDGE.
#[cfg(feature = "engine")]
#[test]
fn an_error_of_the_wasm_bridge_is_on_the_prototype_of_its_class() {
    use super::super::test_helpers::bind_vm;
    use super::tests_wasm::{IMPORT_MODULE_BYTES_JS, TRAP_MODULE_BYTES_JS};

    let mut vm = Vm::new();
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let doc = dom.create_document_root();
    // An exported function runs on a bound VM.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(&format!(
        "var made = {{}};
         WebAssembly.compile(new Uint8Array([1, 2, 3, 4]).buffer)
             .catch(e => {{ made.CompileError = e; }});
         WebAssembly.instantiate({IMPORT_MODULE_BYTES_JS})
             .catch(e => {{ made.LinkError = e; }});
         WebAssembly.instantiate({TRAP_MODULE_BYTES_JS}).then(r => {{
             try {{ r.instance.exports.trap(); }} catch (e) {{ made.RuntimeError = e; }}
         }});"
    ))
    .unwrap();
    check_in(
        &mut vm,
        "window",
        r"
        for (const n of wasm) {
            row(n + ' prototype', () => proto(made[n]) === find(n).prototype);
            row(n + ' own names', () => names(made[n]) === 'message' || names(made[n]));
        }
        ",
    );
    vm.unbind();
}

/// T-SUBCLASS.
#[test]
fn a_subclass_inherits_from_the_class_it_extends() {
    check(
        r"
        class X extends RangeError {}
        var e = new X('m');
        row('instance', () => e instanceof X && e instanceof RangeError && e instanceof Error
            && !(e instanceof TypeError));
        row('prototype chain', () => proto(X.prototype) === RangeError.prototype);
        row('static chain', () => proto(X) === RangeError && X.isError === Error.isError);
        row('name', () => new X().name === 'RangeError' || new X().name);
        row('name on the prototype', () => {
            X.prototype.name = 'XError';
            return e.name === 'XError' && String(e) === 'XError: m' || String(e);
        });
        row('name set in the constructor', () => {
            class Y extends RangeError { constructor() { super('m'); this.name = 'Y'; } }
            var y = new Y();
            return own(y, 'name') && attrs(y, 'name') === 'WEC'
                && Object.keys(y).join() === 'name' || attrs(y, 'name');
        });
        ",
    );
}

/// T-NAME-CHANGED. The text of an uncaught error is VM-defined; `String(e)` is
/// ECMA-262 §20.5.3.4.
#[test]
fn the_name_of_an_error_is_the_name_on_its_prototype() {
    let mut vm = Vm::new();
    vm.eval("TypeError.prototype.name = 'X';").unwrap();
    let mut text_of = |source: &str| {
        let error = vm.eval(source).unwrap_err();
        vm.inner.exception_text(&error)
    };
    assert_eq!(text_of("throw new TypeError('m')"), "Uncaught X: m");
    assert_eq!(
        text_of("throw new RangeError('m')"),
        "Uncaught RangeError: m"
    );
    check_in(
        &mut vm,
        "window",
        "row('toString', () => String(new TypeError('m')) === 'X: m');",
    );
    assert_eq!(VmError::type_error("m").to_string(), "TypeError: m");
}

// ---------------------------------------------------------------------------
// Neighbours of the classes
// ---------------------------------------------------------------------------

/// T-CLONE. StructuredDeserialize (HTML §2.7.7) step 22 chooses the prototype
/// by the serialized name.
#[cfg(feature = "engine")]
#[test]
fn a_clone_is_on_the_prototype_its_name_selects() {
    let six = r"
        var six = native.filter(n => n !== 'AggregateError');
        for (const n of six) {
            row(n, () => {
                var c = structuredClone(new (find(n))('m'));
                if (proto(c) !== find(n).prototype) return 'prototype';
                return !own(c, 'name') && c.name === n || c.name;
            });
        }
        ";
    check(&format!(
        r"{six}
        row('a name set to another', () => {{
            var e = new TypeError('m');
            e.name = 'RangeError';
            return proto(structuredClone(e)) === RangeError.prototype;
        }});
        row('AggregateError', () =>
            proto(structuredClone(new AggregateError([]))) === Error.prototype);
        for (const n of wasm) {{
            row(n, () => proto(structuredClone(new (find(n))('m'))) === Error.prototype);
        }}
        "
    ));
    let url = url::Url::parse("https://example.com/app/worker.js").unwrap();
    let mut worker = Vm::new_worker(
        String::new(),
        url,
        true,
        elidex_net::CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    check_in(&mut worker, "dedicated worker", six);
}

/// T-DOMEX. Web IDL §3.14.1: the prototype of DOMException is under
/// %Error.prototype% and under no other error class.
#[cfg(feature = "engine")]
#[test]
fn a_dom_exception_is_an_error_of_no_native_class() {
    check(
        r"
        var e = new DOMException('m', 'SyntaxError');
        row('Error', () => e instanceof Error);
        for (const n of native.filter(n => n !== 'Error')) {
            row(n, () => !(e instanceof find(n)));
        }
        row('constructor', () => proto(DOMException) === Function.prototype);
        ",
    );
}

/// T-PROTO-FIXED. The `prototype` of an error constructor cannot be replaced.
#[test]
fn the_prototype_of_an_error_constructor_cannot_be_replaced() {
    check(
        r"
        class Sub extends TypeError {}
        for (const [n, C] of [['TypeError', TypeError], ['subclass', Sub]]) {
            const before = C.prototype;
            row(n + ' assign', () => thrown(() => { C.prototype = {}; }) instanceof TypeError);
            row(n + ' define', () => thrown(() =>
                Object.defineProperty(C, 'prototype', { value: {} })) instanceof TypeError);
            row(n + ' new', () => proto(new C()) === before);
        }
        ",
    );
}

/// T-IMPORT. A source that does not parse is a SyntaxError (ECMA-262 §16.1.5),
/// which `importScripts` rethrows when the script's muted errors is false, as it
/// is for a same-origin script (HTML §8.1.4.4 *run a classic script* step 8.1).
#[cfg(feature = "engine")]
#[test]
fn import_scripts_throws_a_syntax_error_for_a_source_that_does_not_parse() {
    use std::rc::Rc;

    use super::tests_worker::{js_response, with_worker_vm};

    let script = "https://example.com/app/worker.js";
    let helper = "https://example.com/app/helper.js";
    let response = js_response(helper, "application/javascript", b"var = ;");
    with_worker_vm("", script, true, |vm| {
        let handle = Rc::new(elidex_net::broker::NetworkHandle::mock_with_responses(
            vec![(url::Url::parse(helper).unwrap(), Ok(response))],
        ));
        vm.install_network_handle(handle);
        check_in(
            vm,
            "dedicated worker",
            r"
            var e = thrown(() => importScripts('helper.js'));
            row('prototype', () => proto(e) === SyntaxError.prototype || String(e));
            row('own names', () => names(e) === 'message' || names(e));
            ",
        );
    });
}

// ---------------------------------------------------------------------------
// The message and `toString`
// ---------------------------------------------------------------------------

#[test]
fn syntax_error_constructor() {
    assert_eq!(
        eval_string("var e = new SyntaxError('bad'); e.message;"),
        "bad"
    );
}

#[test]
fn uri_error_constructor() {
    assert_eq!(
        eval_string("var e = new URIError('malformed'); e.message;"),
        "malformed"
    );
}

#[test]
fn new_error_undefined_skips_message_property() {
    // §20.5.1.1 step 3: `new Error(undefined)` has no own `message`
    // (regression: previously set .message = "undefined" by
    // ToString-coercing undefined).
    assert_eq!(
        eval_string("Object.getOwnPropertyNames(new Error(undefined)).join(',');"),
        ""
    );
    // Explicit message is still installed.
    assert_eq!(eval_string("new Error('oops').message;"), "oops");
}

#[test]
fn error_to_string_includes_name_and_message() {
    // §20.5.3.4: Error.prototype.toString returns "name: message".
    assert_eq!(eval_string("new Error('oops').toString();"), "Error: oops");
    assert_eq!(
        eval_string("new TypeError('nope').toString();"),
        "TypeError: nope"
    );
    // No-message case: just the name (prototype's default message is "").
    assert_eq!(eval_string("new Error().toString();"), "Error");
    // §7.1.19 step 10 → §7.1.1.1 also routes `String(err)` through the
    // user-defined `toString()`, so it produces the same result.
    assert_eq!(eval_string("String(new Error('oops'));"), "Error: oops");
}
