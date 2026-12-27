//! Tests for Function.prototype methods (ES2020 \u00a719.2.3).

/// Assert that `expr` throws the TypeError of the method's own receiver check.
fn assert_not_a_function(expr: &str) {
    assert_eq!(
        super::eval_string(&format!(
            "try {{ {expr}; 'no error' }} catch (e) {{ e.name + ': ' + e.message }}"
        )),
        "TypeError: not a function",
        "{expr}"
    );
}

// ---------------------------------------------------------------------------
// Function.prototype.call (\u00a719.2.3.3)
// ---------------------------------------------------------------------------

#[test]
fn call_basic_this_arg() {
    assert_eq!(
        super::eval_number("var obj = { x: 42 }; function f() { return this.x; } f.call(obj);"),
        42.0
    );
}

#[test]
fn call_with_multiple_args() {
    assert_eq!(
        super::eval_number("function f(a, b, c) { return a + b + c; } f.call(null, 10, 20, 30);"),
        60.0
    );
}

#[test]
fn call_this_arg_with_args() {
    assert_eq!(
        super::eval_number(
            "var obj = { x: 100 }; function f(a) { return this.x + a; } f.call(obj, 5);"
        ),
        105.0
    );
}

#[test]
fn call_no_args_this_undefined() {
    // §20.2.3.3 step 3: thisArg defaults to undefined.
    assert_eq!(
        super::eval_string("function f() { return typeof this; } f.call();"),
        "undefined"
    );
}

#[test]
fn call_on_non_function_throws() {
    // §20.2.3.1 step 1: IsCallable(this) must be true, else TypeError.
    // Use `Function.prototype.call.call(42)` to bypass property lookup
    // on the primitive and exercise the IsCallable branch directly.
    assert_not_a_function("Function.prototype.call.call(42)");
}

// ---------------------------------------------------------------------------
// Function.prototype.apply (\u00a719.2.3.1)
// ---------------------------------------------------------------------------

#[test]
fn apply_basic_array_args() {
    assert_eq!(
        super::eval_number("function f(a, b) { return a + b; } f.apply(null, [10, 20]);"),
        30.0
    );
}

#[test]
fn apply_with_this_arg() {
    assert_eq!(
        super::eval_number(
            "var obj = { x: 7 }; function f(a) { return this.x * a; } f.apply(obj, [6]);"
        ),
        42.0
    );
}

#[test]
fn apply_null_args_array() {
    // apply with null argsArray means no arguments passed.
    assert_eq!(
        super::eval_number("function f() { return arguments.length; } f.apply(null, null);"),
        0.0
    );
}

#[test]
fn apply_undefined_args_array() {
    assert_eq!(
        super::eval_number("function f() { return arguments.length; } f.apply(null, undefined);"),
        0.0
    );
}

#[test]
fn apply_empty_array() {
    assert_eq!(
        super::eval_number("function f() { return arguments.length; } f.apply(null, []);"),
        0.0
    );
}

#[test]
fn apply_on_non_function_throws() {
    // §20.2.3.3 step 1: IsCallable(this) must be true.
    assert_not_a_function("Function.prototype.apply.call({}, null, [])");
}

// ---------------------------------------------------------------------------
// Function.prototype.bind (\u00a719.2.3.2)
// ---------------------------------------------------------------------------

#[test]
fn bind_basic_this_arg() {
    assert_eq!(
        super::eval_number(
            "var obj = { x: 42 }; function f() { return this.x; } var g = f.bind(obj); g();"
        ),
        42.0
    );
}

#[test]
fn bind_with_partial_args() {
    assert_eq!(
        super::eval_number("function f(a, b) { return a + b; } var g = f.bind(null, 10); g(20);"),
        30.0
    );
}

#[test]
fn bind_additional_args_appended() {
    assert_eq!(
        super::eval_number(
            "function f(a, b, c) { return a + b + c; } var g = f.bind(null, 1, 2); g(3);"
        ),
        6.0
    );
}

#[test]
fn bind_nested() {
    assert_eq!(
        super::eval_number(
            "function f(a, b, c) { return a + b + c; } var g = f.bind(null, 10); var h = g.bind(null, 20); h(30);"
        ),
        60.0
    );
}

#[test]
fn bind_on_non_function_throws() {
    // §20.2.3.2 step 2: IsCallable(Target) must be true.
    assert_not_a_function("Function.prototype.bind.call(42, null)");
}

#[test]
fn bind_preserves_this_across_calls() {
    assert_eq!(
        super::eval_number(
            "var obj = { x: 99 }; function f() { return this.x; } var g = f.bind(obj); g() + g();"
        ),
        198.0
    );
}

#[test]
fn bind_partial_application_multiple_calls() {
    // Bound function with partial args should work correctly across multiple calls.
    assert_eq!(
        super::eval_string(
            "function f(a, b) { return a + '-' + b; } var g = f.bind(null, 'hello'); g('world');"
        ),
        "hello-world"
    );
}

// ---------------------------------------------------------------------------
// Function.prototype.toString (\u00a719.2.3.5)
// ---------------------------------------------------------------------------

#[test]
fn tostring_named_function() {
    let s = super::eval_string("function foo() {} foo.toString();");
    assert!(
        s.contains("foo"),
        "toString should contain function name, got: {s}"
    );
    assert!(
        s.contains("function"),
        "toString should contain 'function', got: {s}"
    );
}

#[test]
fn tostring_anonymous_function() {
    let s = super::eval_string("(function() {}).toString();");
    assert!(
        s.contains("function"),
        "anonymous function toString should contain 'function', got: {s}"
    );
}

#[test]
fn tostring_bound_function() {
    let s = super::eval_string("function foo() {} var g = foo.bind(null); g.toString();");
    assert!(
        s.contains("bound") || s.contains("native code"),
        "bound function toString should contain 'bound' or 'native code', got: {s}"
    );
}

// ---------------------------------------------------------------------------
// BoundFunction dispatch
// ---------------------------------------------------------------------------

#[test]
fn bound_array_push_call() {
    // Using call on a bound version of Array.prototype.push.
    assert_eq!(
        super::eval_number(
            "var a = [1, 2]; var push = Array.prototype.push.bind(a); push(3); a.length;"
        ),
        3.0
    );
}

#[test]
fn bound_function_preserves_partial_application() {
    assert_eq!(
        super::eval_number(
            "function add(a, b) { return a + b; } var add5 = add.bind(null, 5); add5(10) + add5(20);"
        ),
        40.0 // 15 + 25
    );
}

#[test]
fn bound_method_keeps_this() {
    assert_eq!(
        super::eval_number(
            "var obj = { x: 10, get: function() { return this.x; } }; var g = obj.get.bind(obj); g();"
        ),
        10.0
    );
}

// ---------------------------------------------------------------------------
// Function.prototype on prototype chain
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Edge cases
// ---------------------------------------------------------------------------

#[test]
fn call_with_primitive_this_stays_primitive() {
    // `this` is not coerced (§10.2.1.2) in any code, until
    // `#11-vm-legacy-this-coercion`.
    assert_eq!(
        super::eval_string("function f() { return typeof this; } f.call(42);"),
        "number"
    );
}

#[test]
fn apply_with_primitive_this_stays_primitive() {
    assert_eq!(
        super::eval_string("function f() { return typeof this; } f.apply('hello', []);"),
        "string"
    );
}

// ── bind length/name (§20.2.3.2 steps 4–10) ─────────────────────────

#[test]
fn bind_length_reflects_remaining_params() {
    assert_eq!(
        super::eval_number("function f(a, b, c) {} f.bind(null).length;"),
        3.0
    );
    assert_eq!(
        super::eval_number("function f(a, b, c) {} f.bind(null, 1).length;"),
        2.0
    );
    assert_eq!(
        super::eval_number("function f(a, b, c) {} f.bind(null, 1, 2, 3).length;"),
        0.0
    );
}

#[test]
fn bind_length_is_zero_for_a_non_number_length() {
    // §20.2.3.2 step 6.b: only a Number target length is counted.
    for value in ["'5'", "true", "'nope'", "Symbol()"] {
        assert_eq!(
            super::eval_number(&format!(
                "function f() {{}} \
                 Object.defineProperty(f, 'length', \
                     {{value: {value}, configurable: true}}); \
                 f.bind(null).length;"
            )),
            0.0,
            "{value}"
        );
    }
}

#[test]
fn bind_name_has_bound_prefix() {
    assert_eq!(
        super::eval_string("function foo() {} foo.bind(null).name;"),
        "bound foo"
    );
}

#[test]
fn bind_nested_name_has_double_bound() {
    assert_eq!(
        super::eval_string("function bar() {} bar.bind(null).bind(null).name;"),
        "bound bound bar"
    );
}

// ── toString nested BoundFunction ───────────────────────────────────

#[test]
fn tostring_double_bound() {
    assert_eq!(
        super::eval_string("function baz() {} baz.bind(null).bind(null).toString();"),
        "function () { [native code] }"
    );
}

// ── setPrototypeOf non-extensible ───────────────────────────────────

#[test]
fn set_prototype_of_frozen_throws() {
    super::eval_throws("var o = Object.freeze({}); Object.setPrototypeOf(o, {});");
}

#[test]
fn set_prototype_of_frozen_same_proto_ok() {
    // §20.1.2.23: setting the current [[Prototype]] on a non-extensible
    // object is allowed; verify both the return value and the post-state.
    assert!(super::eval_bool(
        "var p = {};
         var o = Object.create(p);
         Object.preventExtensions(o);
         Object.setPrototypeOf(o, p) === o && Object.getPrototypeOf(o) === p;"
    ));
}

// ── keys/values/entries null TypeError ──────────────────────────────

#[test]
fn object_keys_null_throws() {
    super::eval_throws("Object.keys(null);");
}

#[test]
fn object_values_undefined_throws() {
    super::eval_throws("Object.values(undefined);");
}

#[test]
fn object_entries_null_throws() {
    super::eval_throws("Object.entries(null);");
}

// ── getOwnPropertyNames includes array indices ─────────────────────

#[test]
fn get_own_property_names_array_indices() {
    assert!(super::eval_bool(
        "var names = Object.getOwnPropertyNames([1,2,3]); names.indexOf('0') >= 0 && names.indexOf('1') >= 0 && names.indexOf('2') >= 0;"
    ));
}

#[test]
fn apply_reads_descriptors_after_writes_and_mutations() {
    assert!(super::eval_bool(
        r"
        var a=[1], f=x=>x;
        Object.defineProperty(a,'0',{value:1,writable:true,configurable:true});
        a[0]=2;
        if (f.apply(null,a)!==2) throw 1;
        a.fill(3);
        f.apply(null,a)===3;
    "
    ));
}

#[test]
fn apply_uses_get_for_holes_and_captures_length_once() {
    assert!(super::eval_bool(
        r"
        function join(a,b,c){return a+','+b+','+c}
        var a=[,2,,], log=[];
        Object.setPrototypeOf(a,{0:1});
        var o={get length(){log.push('len');return 3},
               get '0'(){log.push(0);delete this[1];return 4},1:2,
               get '2'(){log.push(2);return 6}};
        join.apply(null,a)==='1,2,undefined' &&
          join.apply(null,o)==='4,undefined,6' && log.join()==='len,0,2';
    "
    ));
}

#[test]
fn apply_reads_argument_slots_and_promoted_descriptors() {
    assert!(super::eval_bool(
        r"
        function pair(x,y){return x+y}
        function run(){
            Object.defineProperty(arguments,'1',{get(){return 7}});
            return pair.apply(null,arguments);
        }
        run(3,4)===10;
    "
    ));
}

#[test]
fn apply_rejects_primitives_and_oversized_lists_before_index_access() {
    assert!(super::eval_bool(
        r"
        var f=()=>0, ok=false, reads=0;
        try{f.apply(null,'abc')}catch(e){ok=e instanceof TypeError}
        try{f.apply(null,{length:2**32,get '0'(){reads++;throw 1}})}
        catch(e){ok=ok && e instanceof RangeError}
        ok && reads===0;
    "
    ));
}

// ---------------------------------------------------------------------------
// The bound function's [[Prototype]] (§10.4.1.3 BoundFunctionCreate)
// ---------------------------------------------------------------------------

#[test]
fn bind_of_a_plain_function_has_function_prototype() {
    assert!(super::eval_bool(
        "function f() {} Object.getPrototypeOf(f.bind()) === Function.prototype;"
    ));
}

#[cfg(feature = "engine")]
#[test]
fn bind_of_a_typed_array_constructor_inherits_its_statics() {
    assert!(super::eval_bool(
        "var B = Uint8Array.bind(null);
         Object.getPrototypeOf(B) === Object.getPrototypeOf(Uint8Array)
             && B.from === Uint8Array.from;"
    ));
}

#[test]
fn bind_of_a_derived_class_has_the_parent_class() {
    assert!(super::eval_bool(
        "class A { static who() { return 'A'; } }
         class B extends A {}
         var C = B.bind(null);
         Object.getPrototypeOf(C) === A && C.who() === 'A';"
    ));
}

#[test]
fn bind_of_a_null_prototype_function_has_a_null_prototype() {
    assert!(super::eval_bool(
        "function f() {}
         Object.setPrototypeOf(f, null);
         var g = Function.prototype.bind.call(f, null);
         Object.getPrototypeOf(g) === null;"
    ));
}

#[test]
fn bind_twice_keeps_the_prototype() {
    assert!(super::eval_bool(
        "class A {}
         class B extends A {}
         Object.getPrototypeOf(B.bind(null).bind(null)) === A;"
    ));
}

#[test]
fn bind_reads_the_prototype_before_the_length_getter() {
    assert!(super::eval_bool(
        "var before = {}, after = {};
         function f() {}
         Object.setPrototypeOf(f, before);
         Object.defineProperty(f, 'length', {
             get() { Object.setPrototypeOf(f, after); return 1; }
         });
         var g = Function.prototype.bind.call(f, null);
         Object.getPrototypeOf(g) === before && Object.getPrototypeOf(f) === after;"
    ));
}

#[test]
fn bound_constructor_still_constructs() {
    assert!(super::eval_bool(
        "function F(x) { this.x = x; }
         var Bound = F.bind(null, 5);
         var o = new Bound();
         o.x === 5 && o instanceof F;"
    ));
}

#[test]
fn bind_keeps_the_prototype_alive_across_a_collection_in_the_length_getter() {
    use super::super::value::{JsValue, NativeContext, VmError};

    fn collect(
        ctx: &mut NativeContext<'_>,
        _this: JsValue,
        _args: &[JsValue],
    ) -> Result<JsValue, VmError> {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    }

    let mut vm = super::super::Vm::new();
    let gc = vm.inner.create_native_function("gc", collect);
    vm.set_global("gc", JsValue::Object(gc));
    // The old prototype is referenced by the bound function alone once the
    // getter has replaced it; the filler takes over any slot that was freed.
    let result = vm
        .eval(
            "var f = function () { return 7; };
             Object.setPrototypeOf(f, { marker: 'old' });
             var filler = [];
             Object.defineProperty(f, 'length', {
                 get() {
                     Object.setPrototypeOf(f, null);
                     gc();
                     for (var i = 0; i < 64; i++) filler.push({ marker: 'new' });
                     return 0;
                 }
             });
             var g = Function.prototype.bind.call(f, null);
             gc();
             for (var i = 0; i < 64; i++) filler.push({ marker: 'new' });
             Object.getPrototypeOf(g).marker === 'old' && g() === 7;",
        )
        .unwrap();
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn bind_propagates_a_throwing_length_getter() {
    use super::super::value::JsValue;

    let mut vm = super::super::Vm::new();
    let stack = vm.inner.stack.len();
    let thrown = vm
        .eval(
            "var sentinel = {};
             function f() {}
             Object.defineProperty(f, 'length', { get() { throw sentinel; } });
             var caught = false;
             try { f.bind(null); } catch (e) { caught = e === sentinel; }
             caught;",
        )
        .unwrap();
    assert_eq!(thrown, JsValue::Boolean(true));
    assert_eq!(vm.inner.stack.len(), stack);
    let later = vm.eval("(function (a) { return a; }).bind(null)(3) === 3;");
    assert_eq!(later.unwrap(), JsValue::Boolean(true));
}

#[test]
fn new_of_a_bound_derived_class_uses_the_target_prototype() {
    assert!(super::eval_bool(
        "class A {}
         class B extends A {}
         var o = new (B.bind(null))();
         Object.getPrototypeOf(o) === B.prototype && o instanceof B;"
    ));
}

// A bound function as a class heritage: `protoParent` is
// `Get(superclass, "prototype")` of the bound function itself.

#[test]
fn class_extends_a_bound_function_finds_the_inherited_prototype() {
    // `B.bind(null)` inherits from `A`, so the `prototype` it has is `A`'s.
    assert!(super::eval_bool(
        "class A {}
         class B extends A {}
         var Bound = B.bind(null);
         class C extends Bound {}
         var c = new C();
         Object.getPrototypeOf(C) === Bound
             && Object.getPrototypeOf(C.prototype) === A.prototype
             && c instanceof C && c instanceof A && !(c instanceof B);"
    ));
}

#[test]
fn class_extends_a_bound_function_with_its_own_prototype() {
    assert!(super::eval_bool(
        "class A {}
         class B extends A {}
         var Bound = B.bind(null);
         Object.defineProperty(Bound, 'prototype', { value: B.prototype });
         class C extends Bound {}
         Object.getPrototypeOf(C.prototype) === B.prototype && new C() instanceof B;"
    ));
}

#[test]
fn a_promise_made_by_a_bound_subclass_has_the_subclass_prototype() {
    // NewPromiseCapability constructs the bound function with itself as
    // newTarget, which `[[Construct]]` replaces with the target.
    assert!(super::eval_bool(
        "class P extends Promise {}
         var made = Promise.resolve.call(P.bind(null), 1);
         Object.getPrototypeOf(made) === P.prototype;"
    ));
}
