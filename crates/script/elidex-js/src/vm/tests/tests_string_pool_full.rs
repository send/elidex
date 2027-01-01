//! What a string that the pool has no room for gives (VM-defined: ECMA-262 sets
//! no limit on the strings of an agent).

#![cfg(feature = "engine")]

use super::super::error::CONCATENATION_LIMIT_MSG;
use super::super::host::serialized_value::{deserialize_from_storage, serialize_for_storage};
use super::super::value::{JsValue, StringId, VmError, VmErrorKind};
use super::super::Vm;

/// What `body` gives while the pool takes no new string.
fn while_full<T>(vm: &mut Vm, body: impl FnOnce(&mut Vm) -> T) -> T {
    vm.inner.strings.simulate_full_pool();
    let result = body(vm);
    vm.inner.strings.end_full_pool_simulation();
    result
}

fn set_string(vm: &mut Vm, name: &str, text: &str) -> StringId {
    let id = vm.inner.strings.intern(text);
    vm.set_global(name, JsValue::String(id));
    id
}

#[track_caller]
fn assert_range_error(result: Result<JsValue, VmError>, message: &str) {
    let error = result.unwrap_err();
    assert!(matches!(error.kind, VmErrorKind::RangeError), "{error:?}");
    assert_eq!(&*error.message, message);
}

// ── Refusals of natives ────────────────────────────────────────────

#[test]
fn a_stored_value_without_room_for_its_strings_is_a_range_error() {
    let mut vm = Vm::new();
    let known = vm.eval("['known text', '']").unwrap();
    let known = serialize_for_storage(&mut vm.inner, known).unwrap();
    let mut other = Vm::new();
    let unheard = other.eval("['unheard text']").unwrap();
    let unheard = serialize_for_storage(&mut other.inner, unheard).unwrap();
    while_full(&mut vm, |vm| {
        assert!(deserialize_from_storage(&mut vm.inner, known).is_ok());
        assert_range_error(
            deserialize_from_storage(&mut vm.inner, unheard),
            "the string pool is full",
        );
    });
}

#[test]
fn a_module_name_without_room_is_a_resource_limit() {
    let mut vm = Vm::new();
    let error = while_full(&mut vm, |vm| {
        vm.parse_module("import { unheardOf } from 'x'")
            .unwrap_err()
    });
    assert!(error.is_resource_limit(), "{error:?}");
    assert_eq!(
        &*error.message,
        "there is no room for the names of the module"
    );
}

#[test]
fn a_json_string_without_room_is_a_range_error() {
    let mut vm = Vm::new();
    set_string(&mut vm, "input", r#"["known text",""]"#);
    vm.eval("function parse() { return JSON.parse(input); } parse()")
        .unwrap();
    while_full(&mut vm, |vm| {
        assert!(vm.eval("parse()").is_ok());
    });
    for text in [r#""unheard text""#, r#"{"unheard key":1}"#] {
        set_string(&mut vm, "input", text);
        while_full(&mut vm, |vm| {
            assert_range_error(vm.eval("parse()"), "JSON string exceeds capacity");
        });
    }
}

#[cfg(feature = "compat-webapi")]
#[test]
fn an_escaped_string_without_room_is_a_range_error() {
    let mut vm = Vm::new_with_mode(elidex_plugin::EngineMode::BrowserCompat);
    for (function, input, output) in [("escape", "q9 z", "q9%20z"), ("unescape", "q9%21z", "q9!z")]
    {
        set_string(&mut vm, "input", "");
        vm.eval(&format!(
            "function convert() {{ return {function}(input); }} convert()"
        ))
        .unwrap();
        let empty = while_full(&mut vm, |vm| vm.eval("convert()").unwrap());
        assert_eq!(empty, JsValue::String(vm.inner.well_known.empty));
        set_string(&mut vm, "input", input);
        while_full(&mut vm, |vm| {
            assert_range_error(vm.eval("convert()"), "String allocation failed");
        });
        let known = vm.inner.strings.intern(output);
        let result = while_full(&mut vm, |vm| vm.eval("convert()").unwrap());
        assert_eq!(result, JsValue::String(known));
    }
}

// ── Concatenation ──────────────────────────────────────────────────

/// `+` and the template literal, each given the two operands.
type Concatenate = fn(&mut Vm, JsValue, JsValue) -> Result<JsValue, VmError>;

const CONCATENATIONS: [(&str, Concatenate); 2] = [
    ("+", |vm, a, b| vm.inner.op_add(a, b)),
    ("template", |vm, a, b| {
        vm.inner.stack.extend([a, b]);
        vm.inner.op_template_concat(2)?;
        Ok(vm.inner.stack.pop().unwrap())
    }),
];

/// Pairs of operands, each with their concatenation.  The pool has none of the
/// concatenations, nor the text of an operand that is no string.  The pairs
/// whose concatenation is such a text come last.
fn operands(vm: &mut Vm) -> Vec<(JsValue, JsValue, &'static str)> {
    let empty = JsValue::String(vm.inner.well_known.empty);
    let x = JsValue::String(vm.inner.strings.intern("x"));
    let yz = JsValue::String(vm.inner.strings.intern("yz"));
    let number = JsValue::Number(-12345.5);
    let bigint = JsValue::BigInt(vm.inner.bigints.alloc((-987_654_321).into()));
    vec![
        (x, yz, "xyz"),
        (x, number, "x-12345.5"),
        (number, x, "-12345.5x"),
        (x, bigint, "x-987654321"),
        (bigint, x, "-987654321x"),
        (empty, number, "-12345.5"),
        (number, empty, "-12345.5"),
        (empty, bigint, "-987654321"),
    ]
}

#[test]
fn a_concatenation_without_room_is_a_resource_limit() {
    for (what, concatenate) in CONCATENATIONS {
        let mut vm = Vm::new();
        for (a, b, text) in operands(&mut vm) {
            assert_eq!(vm.inner.strings.lookup(text), None, "{what} {text}");
            let depth = vm.inner.stack.len();
            let error = while_full(&mut vm, |vm| concatenate(vm, a, b)).unwrap_err();
            assert!(error.is_resource_limit(), "{what} {text}: {error:?}");
            assert_eq!(&*error.message, CONCATENATION_LIMIT_MSG, "{what} {text}");
            assert_eq!(vm.inner.stack.len(), depth, "{what} {text}");
        }
    }
}

#[test]
fn a_concatenation_that_the_pool_has_needs_no_room() {
    for (what, concatenate) in CONCATENATIONS {
        let mut vm = Vm::new();
        for (a, b, text) in operands(&mut vm) {
            let known = vm.inner.strings.intern(text);
            for operand in ["-12345.5", "-987654321"] {
                if text.contains('x') {
                    assert_eq!(vm.inner.strings.lookup(operand), None, "{what} {text}");
                }
            }
            let result = while_full(&mut vm, |vm| concatenate(vm, a, b));
            assert_eq!(result.unwrap(), JsValue::String(known), "{what} {text}");
        }
    }
}

#[test]
fn a_concatenation_enters_only_its_result_in_the_pool() {
    for (what, concatenate) in CONCATENATIONS {
        let mut vm = Vm::new();
        let x = JsValue::String(vm.inner.strings.intern("x"));
        let before = vm.inner.strings.len();
        let result = concatenate(&mut vm, x, JsValue::Number(1e21)).unwrap();
        let text = vm.inner.strings.lookup("x1e+21").map(JsValue::String);
        assert_eq!(Some(result), text, "{what}");
        assert_eq!(vm.inner.strings.len(), before + 1, "{what}");
    }
}

#[test]
fn a_failed_concatenation_is_an_ordinary_throw() {
    let limit = format!(
        "e instanceof RangeError && e.name === 'RangeError' && \
         e.message === '{CONCATENATION_LIMIT_MSG}'"
    );
    for expression in ["a + b", "`${a}${b}`"] {
        let mut vm = Vm::new();
        // The script below has the message too, so look before it runs.
        let message = vm.inner.strings.lookup(CONCATENATION_LIMIT_MSG);
        assert!(message.is_some(), "a new pool has the message");
        set_string(&mut vm, "a", "");
        let b = vm.inner.strings.intern("yz");
        vm.set_global("b", JsValue::String(b));
        // The first run enters every name of the script in the pool.
        vm.eval(&format!(
            "var inner, finals, outer, rejections, steps, next, result;
             var isLimit = e => {limit};
             function* generate() {{ yield 1; yield {expression}; }}
             async function reject() {{ return {expression}; }}
             function go() {{
                 inner = finals = outer = rejections = steps = 0;
                 result = null;
                 try {{
                     try {{ result = {expression}; }}
                     catch (e) {{ inner += isLimit(e) ? 1 : 100; }}
                     finally {{ finals++; }}
                 }} catch (e) {{ outer++; }}
                 reject().then(() => {{}}, e => {{ rejections += isLimit(e) ? 1 : 100; }});
                 const g = generate();
                 g.next();
                 try {{ g.next(); }} catch (e) {{ steps += isLimit(e) ? 1 : 100; }}
                 if (g.next().done) steps += 10;
             }}
             function after() {{ next = b; }}
             go(); after(); isLimit({{}}); isLimit(new RangeError('yz'));"
        ))
        .unwrap();
        vm.eval("next = null").unwrap();
        set_string(&mut vm, "a", "x");
        while_full(&mut vm, |vm| {
            vm.eval("go()").unwrap();
            vm.eval("after()").unwrap();
        });
        for (name, expected) in [
            ("inner", 1.0),
            ("finals", 1.0),
            ("outer", 0.0),
            ("rejections", 1.0),
            ("steps", 11.0),
        ] {
            let got = vm.get_global(name);
            assert_eq!(got, Some(JsValue::Number(expected)), "{expression}: {name}");
        }
        assert_eq!(vm.get_global("result"), Some(JsValue::Null), "{expression}");
        assert_eq!(vm.get_global("next"), Some(JsValue::String(b)));
    }
}
