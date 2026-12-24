use super::{eval, eval_bool, eval_number, eval_string, eval_throws};
use crate::vm::natives_json::{DEPTH_EXCEEDED_MSG, MAX_JSON_DEPTH};
use crate::vm::value::JsValue;

// ============================================================================
// JSON.stringify — primitives
// ============================================================================

#[test]
fn stringify_null() {
    assert_eq!(eval_string("JSON.stringify(null)"), "null");
}

#[test]
fn stringify_true() {
    assert_eq!(eval_string("JSON.stringify(true)"), "true");
}

#[test]
fn stringify_false() {
    assert_eq!(eval_string("JSON.stringify(false)"), "false");
}

#[test]
fn stringify_number() {
    assert_eq!(eval_string("JSON.stringify(42)"), "42");
    assert_eq!(eval_string("JSON.stringify(3.125)"), "3.125");
    assert_eq!(eval_string("JSON.stringify(-0)"), "0");
}

#[test]
fn stringify_number_exponent() {
    // 1e20 = 10^20 (21 digits, n=21 ≤ 21): integer form per ECMA-262 §6.1.6.1.20 step 6.
    assert_eq!(eval_string("JSON.stringify(1e20)"), "100000000000000000000");
    // 1e21 = 10^21 (22 digits, n=22 > 21): exponent form with '+'.
    assert_eq!(eval_string("JSON.stringify(1e21)"), "1e+21");
    assert_eq!(eval_string("JSON.stringify(1e100)"), "1e+100");
    // Small numbers use negative exponent form.
    assert_eq!(eval_string("JSON.stringify(1e-7)"), "1e-7");
    assert_eq!(eval_string("JSON.stringify(1.5e-10)"), "1.5e-10");
    // Numbers above 1e-6 stay in decimal form.
    assert_eq!(eval_string("JSON.stringify(0.000001)"), "0.000001");
}

#[test]
fn stringify_string() {
    assert_eq!(eval_string(r#"JSON.stringify("hello")"#), r#""hello""#);
}

#[test]
fn stringify_nan_infinity() {
    assert_eq!(eval_string("JSON.stringify(NaN)"), "null");
    assert_eq!(eval_string("JSON.stringify(Infinity)"), "null");
    assert_eq!(eval_string("JSON.stringify(-Infinity)"), "null");
}

#[test]
fn stringify_undefined_returns_undefined() {
    assert!(matches!(
        eval("JSON.stringify(undefined)"),
        Ok(JsValue::Undefined)
    ));
}

#[test]
fn stringify_function_returns_undefined() {
    assert!(matches!(
        eval("JSON.stringify(function(){})"),
        Ok(JsValue::Undefined)
    ));
}

// ============================================================================
// JSON.stringify — objects and arrays
// ============================================================================

#[test]
fn stringify_empty_object() {
    assert_eq!(eval_string("JSON.stringify({})"), "{}");
}

#[test]
fn stringify_empty_array() {
    assert_eq!(eval_string("JSON.stringify([])"), "[]");
}

#[test]
fn stringify_object() {
    assert_eq!(
        eval_string(r#"JSON.stringify({a: 1, b: "two"})"#),
        r#"{"a":1,"b":"two"}"#
    );
}

#[test]
fn stringify_array() {
    assert_eq!(eval_string("JSON.stringify([1, 2, 3])"), "[1,2,3]");
}

#[test]
fn stringify_nested() {
    assert_eq!(
        eval_string(r"JSON.stringify({a: [1, {b: 2}]})"),
        r#"{"a":[1,{"b":2}]}"#
    );
}

#[test]
fn stringify_array_with_undefined() {
    // undefined in arrays becomes "null"
    assert_eq!(
        eval_string("JSON.stringify([1, undefined, 3])"),
        "[1,null,3]"
    );
}

#[test]
fn stringify_object_skip_undefined() {
    // undefined values in objects are skipped
    assert_eq!(
        eval_string("JSON.stringify({a: 1, b: undefined, c: 3})"),
        r#"{"a":1,"c":3}"#
    );
}

#[test]
fn stringify_object_skip_function() {
    assert_eq!(
        eval_string("JSON.stringify({a: 1, b: function(){}, c: 3})"),
        r#"{"a":1,"c":3}"#
    );
}

// ============================================================================
// JSON.stringify — string escaping
// ============================================================================

#[test]
fn stringify_escape_quote() {
    assert_eq!(eval_string(r#"JSON.stringify('a"b')"#), r#""a\"b""#);
}

#[test]
fn stringify_escape_backslash() {
    assert_eq!(eval_string(r#"JSON.stringify("a\\b")"#), r#""a\\b""#);
}

#[test]
fn stringify_escape_newline() {
    assert_eq!(eval_string(r#"JSON.stringify("a\nb")"#), r#""a\nb""#);
}

#[test]
fn stringify_escape_tab() {
    assert_eq!(eval_string(r#"JSON.stringify("a\tb")"#), r#""a\tb""#);
}

// ============================================================================
// JSON.stringify — space argument
// ============================================================================

#[test]
fn stringify_space_number() {
    assert_eq!(
        eval_string("JSON.stringify({a: 1}, null, 2)"),
        "{\n  \"a\": 1\n}"
    );
}

#[test]
fn stringify_space_string() {
    assert_eq!(
        eval_string(r#"JSON.stringify({a: 1}, null, "\t")"#),
        "{\n\t\"a\": 1\n}"
    );
}

#[test]
fn stringify_space_array() {
    assert_eq!(
        eval_string("JSON.stringify([1, 2], null, 2)"),
        "[\n  1,\n  2\n]"
    );
}

#[test]
fn stringify_space_nested() {
    assert_eq!(
        eval_string("JSON.stringify({a: {b: 1}}, null, 2)"),
        "{\n  \"a\": {\n    \"b\": 1\n  }\n}"
    );
}

// ============================================================================
// JSON.stringify — replacer
// ============================================================================

#[test]
fn stringify_replacer_function() {
    assert_eq!(
        eval_string(
            r#"JSON.stringify({a: 1, b: 2}, function(key, value) {
                if (key === "b") return undefined;
                return value;
            })"#
        ),
        r#"{"a":1}"#
    );
}

#[test]
fn stringify_replacer_array() {
    assert_eq!(
        eval_string(r#"JSON.stringify({a: 1, b: 2, c: 3}, ["a", "c"])"#),
        r#"{"a":1,"c":3}"#
    );
}

#[test]
fn stringify_replacer_array_includes_non_enumerable() {
    // Replacer array includes non-enumerable properties per spec
    // (§25.5.4.5 uses Get, not filtered by enumerability).
    assert_eq!(
        eval_string(
            r#"var obj = {a: 1};
            Object.defineProperty(obj, 'b', { value: 2, enumerable: false });
            JSON.stringify(obj, ["a", "b"])"#
        ),
        r#"{"a":1,"b":2}"#
    );
}

// ============================================================================
// JSON.stringify — key enumeration order
// ============================================================================

#[test]
fn stringify_key_order_numeric_first() {
    // Array-index keys come first in ascending numeric order per ES spec.
    assert_eq!(
        eval_string(r#"JSON.stringify({"1": 1, "0": 0})"#),
        r#"{"0":0,"1":1}"#
    );
}

#[test]
fn stringify_key_order_mixed() {
    // Numeric keys first, then other keys in insertion order.
    assert_eq!(
        eval_string(r#"JSON.stringify({"b": 2, "1": 1, "a": 3, "0": 0})"#),
        r#"{"0":0,"1":1,"b":2,"a":3}"#
    );
}

// ============================================================================
// JSON.stringify — toJSON
// ============================================================================

#[test]
fn stringify_to_json() {
    assert_eq!(
        eval_string(
            r#"var obj = { toJSON: function() { return "custom"; } };
            JSON.stringify(obj)"#
        ),
        r#""custom""#
    );
}

#[test]
fn stringify_to_json_with_key() {
    assert_eq!(
        eval_string(
            r#"var obj = { a: { toJSON: function(key) { return key + "!"; } } };
            JSON.stringify(obj)"#
        ),
        r#"{"a":"a!"}"#
    );
}

#[test]
fn stringify_to_json_non_callable_ignored() {
    // Non-callable toJSON is ignored per spec (IsCallable check).
    assert_eq!(
        eval_string(r"JSON.stringify({ toJSON: {} })"),
        r#"{"toJSON":{}}"#
    );
}

// ============================================================================
// JSON.stringify — Symbol handling
// ============================================================================

#[test]
fn stringify_symbol_value_skip() {
    // Symbol values in objects are skipped.
    assert_eq!(
        eval_string("JSON.stringify({a: 1, b: Symbol('x'), c: 3})"),
        r#"{"a":1,"c":3}"#
    );
    // Symbol values in arrays become "null".
    assert_eq!(
        eval_string("JSON.stringify([1, Symbol('x'), 3])"),
        "[1,null,3]"
    );
}

#[test]
fn stringify_symbol_key_skip() {
    // Symbol-keyed properties are not enumerated.
    assert_eq!(
        eval_string(
            r"var obj = {};
            obj.a = 1;
            obj[Symbol('hidden')] = 2;
            obj.b = 3;
            JSON.stringify(obj)"
        ),
        r#"{"a":1,"b":3}"#
    );
}

// ============================================================================
// JSON.stringify — accessor property (getter)
// ============================================================================

#[test]
fn stringify_getter() {
    assert_eq!(
        eval_string(
            r"var obj = {};
            Object.defineProperty(obj, 'x', { get: function() { return 42; }, enumerable: true });
            obj.y = 10;
            JSON.stringify(obj)"
        ),
        r#"{"x":42,"y":10}"#
    );
}

// ============================================================================
// JSON.stringify — BigInt TypeError
// ============================================================================

#[test]
fn stringify_bigint_throws() {
    eval_throws("JSON.stringify(1n)");
    eval_throws("JSON.stringify({a: 1n})");
    eval_throws("JSON.stringify([1n])");
}

// ============================================================================
// JSON.stringify — circular reference
// ============================================================================

#[test]
fn stringify_circular_throws() {
    eval_throws("var a = {}; a.self = a; JSON.stringify(a)");
    eval_throws("var a = []; a.push(a); JSON.stringify(a)");
}

// ============================================================================
// Wrapper objects (new Number / new String / new Boolean)
// ============================================================================
// §25.5.4.2 step 4: wrapper objects unwrap to their primitive value.
// These cover the no-override path; the full `? ToNumber` / `? ToString`
// via a user-overridden valueOf/toString (step 4.b/4.c) is covered in
// `tests_wrapper_coercion.rs`.

#[test]
fn stringify_new_string_wrapper() {
    assert_eq!(eval_string("JSON.stringify(new String('x'))"), "\"x\"");
    assert_eq!(eval_string("JSON.stringify(new String(''))"), "\"\"");
}

#[test]
fn stringify_new_string_wrapper_in_array() {
    assert_eq!(
        eval_string("JSON.stringify([new String('a'), new String('b')])"),
        "[\"a\",\"b\"]"
    );
}

#[test]
fn stringify_new_string_wrapper_in_object() {
    assert_eq!(
        eval_string("JSON.stringify({k: new String('v')})"),
        "{\"k\":\"v\"}"
    );
}

// ============================================================================
// JSON.parse — primitives
// ============================================================================

#[test]
fn parse_null() {
    assert!(matches!(eval("JSON.parse('null')"), Ok(JsValue::Null)));
}

#[test]
fn parse_true() {
    assert!(eval_bool("JSON.parse('true')"));
}

#[test]
fn parse_false() {
    assert!(!eval_bool("JSON.parse('false')"));
}

#[test]
fn parse_number() {
    assert_eq!(eval_number("JSON.parse('42')"), 42.0);
    assert_eq!(eval_number("JSON.parse('3.125')"), 3.125);
    assert_eq!(eval_number("JSON.parse('-1')"), -1.0);
    assert_eq!(eval_number("JSON.parse('1e2')"), 100.0);
}

#[test]
fn parse_string() {
    assert_eq!(eval_string(r#"JSON.parse('"hello"')"#), "hello");
}

#[test]
fn parse_string_escapes() {
    assert_eq!(eval_string(r#"JSON.parse('"a\\nb"')"#), "a\nb");
    assert_eq!(eval_string(r#"JSON.parse('"a\\tb"')"#), "a\tb");
    assert_eq!(eval_string(r#"JSON.parse('"a\\"b"')"#), "a\"b");
}

#[test]
fn parse_string_unicode_escape() {
    assert_eq!(eval_string(r#"JSON.parse('"\\u0041"')"#), "A");
}

#[test]
fn parse_string_surrogate_pair() {
    // Surrogate pair \uD83D\uDE00 → 😀
    assert_eq!(
        eval_string(r#"JSON.parse('"\\uD83D\\uDE00"')"#),
        "\u{1F600}"
    );
}

#[test]
fn parse_lone_surrogate_round_trip() {
    // Lone surrogate preserved through parse → stringify round-trip.
    assert_eq!(
        eval_string(r#"JSON.stringify(JSON.parse('"\\uD800"'))"#),
        r#""\ud800""#
    );
}

// ============================================================================
// JSON.parse — objects and arrays
// ============================================================================

#[test]
fn parse_empty_object() {
    assert!(matches!(eval("JSON.parse('{}')"), Ok(JsValue::Object(_))));
}

#[test]
fn parse_empty_array() {
    assert!(matches!(eval("JSON.parse('[]')"), Ok(JsValue::Object(_))));
}

#[test]
fn parse_object_property_access() {
    assert_eq!(eval_number(r#"JSON.parse('{"a": 1}').a"#), 1.0);
    assert_eq!(eval_string(r#"JSON.parse('{"a": "hello"}').a"#), "hello");
}

#[test]
fn parse_array_element_access() {
    assert_eq!(eval_number("JSON.parse('[1, 2, 3]')[1]"), 2.0);
}

#[test]
fn parse_nested() {
    assert_eq!(eval_number(r#"JSON.parse('{"a": {"b": 42}}').a.b"#), 42.0);
    assert_eq!(eval_number("JSON.parse('[[1, 2], [3]]')[0][1]"), 2.0);
}

#[test]
fn parse_duplicate_keys_last_wins() {
    // Duplicate keys: last value wins per spec + web compat.
    assert_eq!(eval_number(r#"JSON.parse('{"a": 1, "a": 2}').a"#), 2.0);
}

// ============================================================================
// JSON.parse — error cases
// ============================================================================

#[test]
fn parse_syntax_error_empty() {
    eval_throws("JSON.parse('')");
}

#[test]
fn parse_syntax_error_trailing() {
    eval_throws("JSON.parse('42 foo')");
}

#[test]
fn parse_syntax_error_invalid() {
    eval_throws("JSON.parse('undefined')");
    eval_throws("JSON.parse('{a: 1}')"); // unquoted key
}

// ============================================================================
// JSON.parse — reviver
// ============================================================================

#[test]
fn parse_reviver_transform() {
    assert_eq!(
        eval_number(
            r#"JSON.parse('{"a": 1, "b": 2}', function(key, value) {
                if (typeof value === "number") return value * 10;
                return value;
            }).a"#
        ),
        10.0
    );
}

#[test]
fn parse_reviver_delete() {
    // Returning undefined from reviver deletes the property.
    assert_eq!(
        eval_string(
            r#"var obj = JSON.parse('{"a": 1, "b": 2}', function(key, value) {
                if (key === "b") return undefined;
                return value;
            });
            JSON.stringify(obj)"#
        ),
        r#"{"a":1}"#
    );
}

#[test]
fn parse_reviver_delete_non_configurable_silent() {
    // §25.5.2.4 step 7.c.i: reviver's `[[Delete]]` must return `false`
    // silently on non-configurable properties, not throw.  The DeleteOperator
    // (§13.5.1.2) is what throws in strict mode — not the abstract op.
    // Regression guard: if `try_delete_property` were to throw on
    // non-configurable, `JSON.parse` would erroneously abort.
    assert_eq!(
        eval_string(
            r#"JSON.parse('{"a": 1, "b": 2}', function(key, value) {
                if (key === "a") {
                    Object.defineProperty(this, "b", { configurable: false });
                    return value;
                }
                if (key === "b") return undefined; // silent delete failure
                return value;
            });
            "ok""#
        ),
        "ok"
    );
}

#[test]
fn parse_reviver_array() {
    assert_eq!(
        eval_number(
            r#"JSON.parse('[1, 2, 3]', function(key, value) {
                if (typeof value === "number") return value + 1;
                return value;
            })[0]"#
        ),
        2.0
    );
}

// ----------------------------------------------------------------------------
// reviver-built graphs: `internalize` recursion is bounded by MAX_JSON_DEPTH
// ----------------------------------------------------------------------------

/// Run `body` (JS statements ending in an expression that may throw) and
/// report `"<name>|<message>"` of the caught error, or `"no-throw"`.
fn caught(body: &str) -> String {
    eval_string(&format!(
        "var __r; try {{ {body}; __r = 'no-throw'; }} catch (e) {{ __r = e.name + '|' + e.message; }} __r"
    ))
}

fn depth_msg() -> String {
    format!("RangeError|{DEPTH_EXCEEDED_MSG}")
}

// Cells run on the libtest thread (2 MiB): see `MAX_JSON_DEPTH`'s docstring for why cap-10 is the ratchet.

/// JS reviver that, on key `a`, installs an acyclic chain of `n` nested
/// objects as `this.b` (deepest `depth` reached = n + 1, root at depth 0).
fn chain_reviver(n: usize) -> String {
    format!(
        "JSON.parse('{{\"a\":1,\"b\":2}}', function (k, v) {{
            if (k === 'a') {{
                var top = {{}}; var cur = top;
                for (var i = 0; i < {n}; i++) {{ cur.x = {{}}; cur = cur.x; }}
                this.b = top;
            }}
            return v;
        }})"
    )
}

#[test]
fn parse_reviver_cyclic_graph_throws_range_error() {
    // T-CYCLE: a reviver that installs a cycle must surface a catchable
    // RangeError, not abort the process via Rust-stack overflow.
    assert_eq!(
        caught(
            r#"JSON.parse('{"a":1,"b":2}', function (k, v) {
                if (k === 'a') { const o = {}; o.self = o; this.b = o; }
                return v;
            })"#
        ),
        depth_msg()
    );
}

#[test]
fn parse_reviver_deep_acyclic_chain_within_cap_ok() {
    // T-DEEP-OK: just inside the cap must not throw.
    assert_eq!(caught(&chain_reviver(MAX_JSON_DEPTH - 10)), "no-throw");
}

#[test]
fn parse_reviver_deep_acyclic_chain_over_cap_throws() {
    // T-DEEP-OVER: past the cap.
    assert_eq!(caught(&chain_reviver(MAX_JSON_DEPTH + 100)), depth_msg());
}

// ============================================================================
// JSON round-trip
// ============================================================================

#[test]
fn json_roundtrip() {
    assert_eq!(
        eval_string(r#"JSON.stringify(JSON.parse('{"a": [1, true, null, "x"]}'))"#),
        r#"{"a":[1,true,null,"x"]}"#
    );
}

#[test]
fn parse_reviver_visits_each_non_array_kind() {
    assert!(eval_bool(
        r#"
        function check(o) {
            o.k = 4;
            let visits = 0;
            const result = JSON.parse('{"first":0,"next":null}', function(key, value) {
                if (key === 'first') this.next = o;
                if (key === 'k' && this === o) { visits++; return value + 1 }
                return value;
            });
            return result.next === o && visits === 1 && o.k === 5;
        }
        let thrown;
        try { null.x } catch(e) { thrown = e }
        [new Error('x'), thrown, new Date(0), /x/, Object(1), Object('ab'),
         function(){}, new Map(), {}].every(check) && !check([])
    "#
    ));
}

#[test]
fn parse_reviver_string_indices_and_live_values() {
    assert!(eval_bool(
        r#"
        const s = Object('ab');
        s.k = 1;
        let log = '';
        JSON.parse('[0,0]', function(key, value) {
            if (this === s) {
                log += key + value;
                if (key === '0') { s.k = 2; s.extra = 9; return 'x' }
                if (key === '1') return undefined;
                return value + 1;
            }
            if (key === '0') this[1] = s;
            return value;
        });
        log === '0a1bk2' && s[0] === 'a' && s[1] === 'b' && s.k === 3
    "#
    ));
}

#[cfg(feature = "engine")]
#[test]
fn parse_reviver_typed_index_reads_and_writes() {
    assert!(eval_bool(
        r#"
        const a = new Uint8Array([3, 5]);
        let visits = 0;
        JSON.parse('[0,0]', function(key, value) {
            if (this === a) {
                visits++;
                return key === '0' ? value + 256 + 1 : undefined;
            }
            if (key === '0') this[1] = a;
            return value;
        });
        visits === 2 && a[0] === 4 && a[1] === 5
    "#
    ));
}
