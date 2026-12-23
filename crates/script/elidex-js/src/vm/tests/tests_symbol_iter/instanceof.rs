use super::eval_bool;

#[test]
fn instanceof_requires_an_object_and_then_a_callable_default() {
    for rhs in [
        "null",
        "42",
        "({prototype:{}})",
        "({[Symbol.hasInstance]:null})",
    ] {
        assert!(
            eval_bool(&format!(
                "try {{ 1 instanceof {rhs}; false }} catch(e) {{ e.name === 'TypeError' }}"
            )),
            "{rhs}"
        );
    }
}

#[test]
fn instanceof_nullish_handler_uses_the_default() {
    for value in ["null", "undefined"] {
        assert!(eval_bool(&format!(
            "function C() {{}} Object.defineProperty(C, Symbol.hasInstance, {{value:{value}}});
             new C() instanceof C"
        )));
    }
}

#[test]
fn instanceof_non_callable_handler_throws_even_on_a_callable_target() {
    assert!(eval_bool(
        "function C() {} Object.defineProperty(C, Symbol.hasInstance, {value:42});
         try { new C() instanceof C; false } catch(e) { e.name === 'TypeError' }"
    ));
}

#[test]
fn instanceof_resolves_handler_once_before_testing_callability() {
    assert!(eval_bool(
        "let count = 0;
         const target = { get [Symbol.hasInstance]() {
             count++; return function(x) { return this === target && x === 9 ? 'yes' : ''; };
         }};
         (9 instanceof target) && count === 1"
    ));
}

#[test]
fn instanceof_checks_prototype_only_for_object_values() {
    assert!(eval_bool(
        "function C() {} C.prototype = 1;
         let primitive = 1 instanceof C;
         try { ({}) instanceof C; false } catch(e) { !primitive && e.name === 'TypeError' }"
    ));
}

#[test]
fn instanceof_bound_forwards_to_target_before_inspecting_the_value() {
    assert!(eval_bool(
        "class C {} const B = C.bind(null);
         new C() instanceof B && !((function(){}) instanceof B)"
    ));
    assert!(eval_bool(
        "class C { static [Symbol.hasInstance](x) { return x === 1; } }
         1 instanceof C.bind(null).bind(null)"
    ));
}

#[test]
fn instanceof_intrinsic_descriptor_and_direct_call() {
    // Reach %Function.prototype% independently of the global Function constructor.
    assert!(eval_bool(
        "const fp = Object.getPrototypeOf(function(){});
         const d = Object.getOwnPropertyDescriptor(fp, Symbol.hasInstance);
         function C() {}
         d !== undefined && !d.writable && !d.enumerable && !d.configurable &&
         d.value.length === 1 && d.value.name === '[Symbol.hasInstance]' &&
         !d.value.call({}, {}) && d.value.call(C, new C())"
    ));
}

#[test]
fn instanceof_prototype_getter_observes_receiver_and_abrupt_completion() {
    assert!(eval_bool(
        "const ctor = () => {}; const marker = {}; let calls = 0;
         Object.defineProperty(ctor, 'prototype', {get() {
             calls++; if (this === ctor) throw marker;
         }});
         try { ({}) instanceof ctor; false } catch(e) { e === marker && calls === 1 }"
    ));
}

#[test]
fn instanceof_get_method_propagates_an_abrupt_getter() {
    assert!(eval_bool(
        "const marker = {}; const target = {get [Symbol.hasInstance]() { throw marker; }};
         try { 1 instanceof target; false } catch (e) { e === marker }"
    ));
}

#[cfg(feature = "engine")]
#[test]
fn instanceof_global_constructors() {
    use crate::vm::tests::tests_worker::{with_worker_vm, WORKER_URL};
    use crate::vm::tests::tests_worker_parent::with_main_vm;
    use crate::vm::{
        array_index::OwnSnapshot,
        construct_admission::is_constructor,
        value::{JsValue, PropertyKey},
        Vm,
    };

    fn check(vm: &mut Vm) -> Vec<String> {
        // Global bindings live in a separate table and need not appear
        // in Object.getOwnPropertyNames(globalThis). Inspect both stores.
        let global = vm.inner.global_object;
        let mut bindings = vm.inner.globals.clone();
        for key in OwnSnapshot::capture(&mut vm.inner, global)
            .unwrap()
            .into_keys()
        {
            let PropertyKey::String(name) = key.materialize(&mut vm.inner) else {
                continue;
            };
            if let Ok(value) = vm
                .inner
                .get_property_value(global, PropertyKey::String(name))
            {
                bindings.entry(name).or_insert(value);
            }
        }
        let mut failures = Vec::new();
        let mut saw_object = false;
        for (key, value) in bindings {
            let JsValue::Object(id) = value else { continue };
            let name = vm.get_string(key);
            // ECMA-262 §28.2.2: Proxy has no prototype property.
            if name == "Proxy" || !is_constructor(&vm.inner, id) {
                continue;
            }
            saw_object |= name == "Object";
            let lhs = vm.eval("({})").unwrap();
            if vm.inner.op_instanceof(lhs, value).is_err() {
                failures.push(name);
            }
        }
        failures.sort();
        assert!(saw_object);
        failures
    }

    let window = with_main_vm(check);
    let worker = with_worker_vm("", WORKER_URL, true, check);
    assert!(
        window.is_empty() && worker.is_empty(),
        "window {window:?}, worker {worker:?}"
    );
}
