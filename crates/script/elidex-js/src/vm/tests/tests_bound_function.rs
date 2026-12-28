//! Tests for bound functions: `bind` and [[Construct]].

use super::{eval_number, eval_string, eval_throws};

#[test]
fn new_on_bound_function_returns_instance() {
    // §10.4.1.2: `new boundFn()` constructs via target, prepends bound_args.
    assert_eq!(
        eval_string(
            "function F(a, b) { this.sum = a + b; }
             var bf = F.bind(null, 10);
             var r = new bf(5);
             String(r.sum);"
        ),
        "15"
    );
}

#[test]
fn new_on_nested_bound_chain() {
    // Bound chain: all bound_args prepended in outer-to-inner order.
    assert_eq!(
        eval_string(
            "function F(a, b, c) { this.vals = [a,b,c].join(','); }
             var bf = F.bind(null, 1).bind(null, 2);
             new bf(3).vals;"
        ),
        "1,2,3"
    );
}

#[test]
fn bind_honors_defineproperty_name() {
    // §20.2.3.2 step 8: bind reads target's current `.name` property via Get,
    // not the internal slot, so defineProperty overrides propagate.
    assert_eq!(
        eval_string(
            "function foo() {}
             Object.defineProperty(foo, 'name', { value: 'bar', configurable: true });
             foo.bind(null).name;"
        ),
        "bound bar"
    );
}

#[test]
fn bind_honors_defineproperty_length() {
    // §20.2.3.2 step 6 reads the target's own `length` property.
    assert_eq!(
        eval_number(
            "function f(a, b, c) {}
             Object.defineProperty(f, 'length', { value: 5, configurable: true });
             f.bind(null, 1).length;"
        ),
        4.0 // 5 - 1 bound arg = 4
    );
}

#[test]
fn bind_length_zero_for_non_number_property() {
    // §20.2.3.2 steps 4–6: non-Number `.length` → 0.
    assert_eq!(
        eval_number(
            "function f(a, b, c) {}
             Object.defineProperty(f, 'length', { value: 'nope', configurable: true });
             f.bind(null).length;"
        ),
        0.0
    );
}

#[test]
fn bind_length_propagates_infinity() {
    // §20.2.3.2 step 6.2 keeps a positive infinite target length.
    assert_eq!(
        eval_number(
            "function f() {}
             Object.defineProperty(f, 'length', { value: Infinity, configurable: true });
             f.bind(null, 1, 2, 3).length;"
        ),
        f64::INFINITY
    );
}

#[test]
fn bind_name_is_empty_for_a_non_string_name() {
    // §20.2.3.2 step 9.
    assert_eq!(
        eval_string(
            "function foo() {}
             Object.defineProperty(foo, 'name', { value: 42, configurable: true });
             foo.bind(null).name;"
        ),
        "bound "
    );
}

#[test]
fn bind_name_symbol_falls_back_to_empty() {
    // §20.2.3.2 step 9: non-String `name` → targetName = "".
    // (Symbol would otherwise throw in ToString; spec says treat as empty.)
    assert_eq!(
        eval_string(
            "function foo() {}
             Object.defineProperty(foo, 'name', { value: Symbol('bar'), configurable: true });
             foo.bind(null).name;"
        ),
        "bound "
    );
}

#[test]
fn bind_propagates_name_getter_throw() {
    // §20.2.3.2 step 8: `Get(target, "name")` is an abrupt completion
    // point.  If the getter throws, bind must propagate the exception
    // rather than silently falling back to the internal name.
    eval_throws(
        "function foo() {}
         Object.defineProperty(foo, 'name', {
             get() { throw new Error('name-getter-throws'); },
             configurable: true
         });
         foo.bind(null);",
    );
}

#[test]
fn bind_chain_depth_cap() {
    // Attacker-built chain beyond MAX_BIND_CHAIN_DEPTH should throw RangeError
    // on call.  Building the chain itself must also be stack-safe
    // (reading the target's `length` was previously recursive over the chain).
    eval_throws(
        "var f = function(){};
         for (var i = 0; i < 10001; i++) { f = f.bind(null); }
         f();",
    );
}
