//! What a string that the pool has no room for gives (VM-defined: ECMA-262 sets
//! no limit on the strings of an agent).

#![cfg(feature = "engine")]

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
