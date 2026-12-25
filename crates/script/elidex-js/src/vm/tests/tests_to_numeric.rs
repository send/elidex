//! ToNumeric (ECMA-262 §7.1.3) in update, binary, unary and relational
//! operators, and StringToBigInt (§7.1.16).

use super::super::value::JsValue;
use super::{eval, Vm};

/// The text of what the function body returns, or the name of the error it
/// throws. The name, not `instanceof`: the built-in error constructors share one
/// prototype in this VM.
fn run(body: &str) -> String {
    let source = format!(
        "function run(f) {{ \
            try {{ return String(f()); }} catch (e) {{ return e.name; }} \
        }} \
        run(function () {{ {body} }});"
    );
    let mut vm = Vm::new();
    match vm.eval(&source) {
        Ok(JsValue::String(id)) => vm.get_string(id),
        other => format!("{other:?}"),
    }
}

/// Every row is run before the assertion, so one failure lists them all.
#[track_caller]
fn check<B: AsRef<str>, E: AsRef<str>>(rows: &[(B, E)]) {
    let failures: Vec<String> = rows
        .iter()
        .filter_map(|(body, expected)| {
            let (body, expected) = (body.as_ref(), expected.as_ref());
            let got = run(body);
            (got != expected).then(|| format!("{body}\n    expected {expected}, got {got}"))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} rows:\n{}",
        failures.len(),
        rows.len(),
        failures.join("\n")
    );
}

// ─── Update expressions (§13.4.2.1–§13.4.5.1) ───────────────────────────

#[test]
fn captured_string_update_is_numeric() {
    check(&[
        (
            "var x = '5'; (() => { x++; })(); return typeof x + ':' + x;",
            "number:6",
        ),
        (
            "var x = '5'; (() => { x--; })(); return typeof x + ':' + x;",
            "number:4",
        ),
        (
            "var x = '5'; var r = (() => ++x)(); return typeof r + ':' + r;",
            "number:6",
        ),
        (
            "var x = '5'; var r = (() => x++)(); return typeof r + ':' + r;",
            "number:5",
        ),
        (
            "var n = 0; var x = { valueOf() { n++; return 5; } }; \
             var r = (() => x++)(); return typeof r + ',' + n;",
            "number,1",
        ),
    ]);
}

/// `x++`, `++x`, `x--` and `--x` on a local, a captured variable, a property
/// and an element, for a BigInt and for an object whose value is one.
#[test]
fn bigint_update_in_every_form() {
    let mut rows = Vec::new();
    for value in ["5n", "{ valueOf() { return 5n; } }"] {
        for (op, result, stored) in [
            ("R++", "5", "6"),
            ("++R", "6", "6"),
            ("R--", "5", "4"),
            ("--R", "4", "4"),
        ] {
            for (declare, target, captured) in [
                (format!("var x = {value};"), "x", false),
                (format!("var x = {value};"), "x", true),
                (format!("var o = {{ p: {value} }};"), "o.p", false),
                (format!("var o = {{ p: {value} }};"), "o['p']", false),
            ] {
                let update = op.replace('R', target);
                let update = if captured {
                    format!("(() => {update})()")
                } else {
                    update
                };
                rows.push((
                    format!(
                        "{declare} var r = {update}; \
                         return typeof r + ':' + r + ',' + typeof {target} + ':' + {target};"
                    ),
                    format!("bigint:{result},bigint:{stored}"),
                ));
            }
        }
    }
    check(&rows);
}

/// PutValue (§6.2.5.6) step 3: a write to a property of a primitive is a
/// TypeError.
#[test]
fn update_of_a_primitive_property_throws() {
    check(&[
        ("var s = 5; s.x++;", "TypeError"),
        ("var s = 5; --s.x;", "TypeError"),
        ("var s = 'ab'; s.length++;", "TypeError"),
        ("var s = true; s.x--;", "TypeError"),
    ]);
}

#[test]
fn update_controls() {
    check(&[
        ("var x = 5; (() => { x++; })(); return x;", "6"),
        ("var x = 5; var r = x++; return r + ',' + x;", "5,6"),
        (
            "var n = 0; var x = { valueOf() { n++; return 5; } }; x++; return n + ',' + x;",
            "1,6",
        ),
        (
            "var n = 0; var o = { p: { valueOf() { n++; return 5; } } }; o.p++; \
             return n + ',' + o.p;",
            "1,6",
        ),
        (
            "var n = 0; var o = { p: { valueOf() { n++; return 5; } } }; o['p']++; \
             return n + ',' + o.p;",
            "1,6",
        ),
        // ToNumeric precedes the rejected PutValue of a `const`.
        (
            "var n = 0; const x = { valueOf() { n++; return 1; } }; \
             try { (() => { x++; })(); } catch (e) { return n + ',' + (e.name === 'TypeError'); }",
            "1,true",
        ),
        // The slot still holds the object of the last iteration when the
        // second one reads it before its declaration.
        (
            "var n = 0; \
             for (var i = 0; i < 2; i++) { \
                 if (i === 1) { \
                     try { x++; } catch (e) { return (e.name === 'ReferenceError') + ',' + n; } \
                 } \
                 let x = { valueOf() { n++; return 1; } }; \
                 var g = () => x; \
             }",
            "true,0",
        ),
        (
            "var o = null; try { o.x++; } catch (e) { \
                 return (e.name === 'TypeError') + ':' + e.message; }",
            "true:Cannot read property 'x' of null",
        ),
        (
            "var o; try { o.x++; } catch (e) { \
                 return (e.name === 'TypeError') + ':' + e.message; }",
            "true:Cannot read property 'x' of undefined",
        ),
    ]);
}

// ─── Binary and unary operators (§13.15.3, §13.5) ───────────────────────

/// Objects whose value is `6n` and `2n`.
const SIX_AND_TWO: &str = "var a = { valueOf() { return 6n; } }, b = { valueOf() { return 2n; } };";

#[test]
fn binary_operators_on_objects_that_give_bigints() {
    let rows: Vec<(String, &str)> = [
        ("-", "bigint:4"),
        ("*", "bigint:12"),
        ("/", "bigint:3"),
        ("%", "bigint:0"),
        ("**", "bigint:36"),
        ("&", "bigint:2"),
        ("|", "bigint:6"),
        ("^", "bigint:4"),
        ("<<", "bigint:24"),
        (">>", "bigint:1"),
        (">>>", "TypeError"),
    ]
    .into_iter()
    .map(|(op, expected)| {
        (
            format!("{SIX_AND_TWO} var r = a {op} b; return typeof r + ':' + r;"),
            expected,
        )
    })
    .collect();
    check(&rows);
}

/// §13.15.3 steps 3–5: both conversions precede the comparison of the types.
#[test]
fn binary_operators_convert_both_operands_before_the_type_check() {
    let mut rows = Vec::new();
    for op in ["-", "*", "/", "%", "**", "&", "|", "^", "<<", ">>", ">>>"] {
        // The exception of the right conversion comes out.
        rows.push((
            format!("return 1n {op} {{ valueOf() {{ throw new RangeError(); }} }};"),
            "RangeError".to_string(),
        ));
        // Left, right, then the TypeError of the mix.
        rows.push((
            format!(
                "var log = []; \
                 var a = {{ valueOf() {{ log.push('l'); return 1n; }} }}; \
                 var b = {{ valueOf() {{ log.push('r'); return 1; }} }}; \
                 try {{ a {op} b; }} catch (e) {{ return (e.name === 'TypeError') + ':' + log; }}"
            ),
            "true:l,r".to_string(),
        ));
    }
    check(&rows);
}

#[test]
fn compound_assignment_and_unary_operators_on_objects_that_give_bigints() {
    check(&[
        (
            format!("{SIX_AND_TWO} a -= b; return typeof a + ':' + a;"),
            "bigint:4",
        ),
        (
            format!("{SIX_AND_TWO} var r = -a; return typeof r + ':' + r;"),
            "bigint:-6",
        ),
        (
            format!("{SIX_AND_TWO} var r = ~a; return typeof r + ':' + r;"),
            "bigint:-7",
        ),
    ]);
}

#[test]
fn binary_and_unary_controls() {
    check(&[
        (
            format!("{SIX_AND_TWO} var r = a + b; return typeof r + ':' + r;"),
            "bigint:8",
        ),
        (
            "var r = -{ valueOf() { return 5; } }; return typeof r + ':' + r;".to_string(),
            "number:-5",
        ),
        (format!("{SIX_AND_TWO} return +a;"), "TypeError"),
        (
            "var log = []; \
             var a = { valueOf() { log.push('l'); return 7; } }; \
             var b = { valueOf() { log.push('r'); return 2; } }; \
             var r = [a - b, a >>> b]; return r + ':' + log;"
                .to_string(),
            "5,1:l,r,l,r",
        ),
        ("return 1n - 1;".to_string(), "TypeError"),
        ("return 1n >>> 0n;".to_string(), "TypeError"),
    ]);
}

// ─── Relational operators (§13.10.1, IsLessThan §7.2.12) ────────────────

#[test]
fn relational_operators_convert_to_primitive_first() {
    check(&[
        ("return ['a'] < ['b'];", "true"),
        ("return new String('b') > new String('a');", "true"),
        ("return ({ toString() { return 'b'; } }) > 'a';", "true"),
        ("return [2] < [10];", "false"),
        ("return ({ valueOf() { return 2n; } }) > 1;", "true"),
    ]);
}

/// §7.2.12 steps 4–5: a BigInt against a String reads the String with
/// StringToBigInt, and every operator is false for an unreadable one.
#[test]
fn relational_operators_read_a_string_as_a_bigint() {
    check(&[
        ("return 9007199254740992n < '9007199254740993';", "true"),
        ("return '9007199254740993' > 9007199254740992n;", "true"),
        ("return 0n < '1.5';", "false"),
        ("return 0n <= '1.5';", "false"),
        ("return '1.5' >= 0n;", "false"),
        ("return '1.5' <= 2n;", "false"),
    ]);
}

#[test]
fn relational_operators_on_objects_that_give_bigints_keep_source_order() {
    let rows: Vec<(String, String)> = [
        ("<", "false"),
        ("<=", "false"),
        (">", "true"),
        (">=", "true"),
    ]
    .into_iter()
    .map(|(op, result)| {
        (
            format!(
                "var log = []; \
                 var a = {{ valueOf() {{ log.push('a'); return 2n; }} }}; \
                 var b = {{ valueOf() {{ log.push('b'); return 1n; }} }}; \
                 var r = a {op} b; return r + ':' + log;"
            ),
            format!("{result}:a,b"),
        )
    })
    .collect();
    check(&rows);
}

#[test]
fn relational_controls() {
    let mut rows: Vec<(String, String)> = Vec::new();
    for op in ["<", "<=", ">", ">="] {
        // The left operand is converted first.
        rows.push((
            format!(
                "var log = []; \
                 var a = {{ valueOf() {{ log.push('a'); return 2; }} }}; \
                 var b = {{ valueOf() {{ log.push('b'); return 2; }} }}; \
                 a {op} b; return log;"
            ),
            "a,b".into(),
        ));
        for operands in [
            ["Symbol()", "1"],
            ["1", "Symbol()"],
            ["Symbol()", "1n"],
            ["'a'", "Symbol()"],
        ] {
            let [x, y] = operands;
            rows.push((format!("return {x} {op} {y};"), "TypeError".into()));
        }
    }
    for (source, expected) in [
        ("0n < NaN", "false"),
        ("0n >= NaN", "false"),
        ("'10' < '9'", "true"),
        ("2n < '3'", "true"),
        ("true < 2", "true"),
        ("0n >= '1.5'", "false"),
        ("0n > '1.5'", "false"),
        ("-1n < 'x'", "false"),
        ("'x' < 1n", "false"),
    ] {
        rows.push((format!("return {source};"), expected.into()));
    }
    check(&rows);
}

// ─── StringToBigInt (§7.1.16) ───────────────────────────────────────────

#[test]
fn bigint_function_reads_the_string_grammar() {
    let mut rows: Vec<(String, String)> = [("", "0"), ("   ", "0"), ("\\t\\n", "0")]
        .into_iter()
        .map(|(text, value)| (format!("return BigInt('{text}');"), value.to_string()))
        .collect();
    for text in [
        "-0x1F", "+0x1F", "-0b1", "-0o7", "0x+1", "0x-1", "0x1_F", "1_000", "1__0", "-+5", "+-5",
    ] {
        rows.push((format!("return BigInt('{text}');"), "SyntaxError".into()));
    }
    check(&rows);
}

#[test]
fn bigint_function_controls() {
    let mut rows: Vec<(String, String)> = [
        (" 12 ", "12"),
        ("+5", "5"),
        ("-5", "-5"),
        ("-0", "0"),
        ("007", "7"),
        ("0x1F", "31"),
        ("0X1f", "31"),
        ("0o17", "15"),
        ("0O17", "15"),
        ("0b101", "5"),
        ("0B101", "5"),
        ("\\uFEFF\\u202812\\u2028\\uFEFF", "12"),
    ]
    .into_iter()
    .map(|(text, value)| (format!("return BigInt('{text}');"), value.to_string()))
    .collect();
    for text in [
        "-", "+", "0x", "0b2", "0o8", "1 2", "1.5", "1e3", "1n", "_1",
    ] {
        rows.push((format!("return BigInt('{text}');"), "SyntaxError".into()));
    }
    // A literal has its own grammar, with separators.
    rows.push((
        "return (1_000n === 1000n) + ',' + 0x1_Fn;".into(),
        "true,31".into(),
    ));
    check(&rows);
}

#[test]
fn abstract_equality_reads_a_string_as_a_bigint() {
    check(&[
        ("return 0n == '';", "true"),
        ("return ' ' == 0n;", "true"),
        ("return 1000n == '1_000';", "false"),
        ("return -31n == '-0x1F';", "false"),
        ("return -5n == '+-5';", "false"),
    ]);
}

#[test]
fn abstract_equality_controls() {
    let result = eval("1000n == '1000' && -31n == ' -31 ' && 31n == '0x1F' && 0n != '-'");
    assert!(matches!(result, Ok(JsValue::Boolean(true))), "{result:?}");
}

#[cfg(feature = "engine")]
#[test]
fn bigint_array_from_reads_strings_as_bigints() {
    check(&[
        ("return BigInt64Array.from([''])[0];", "0"),
        ("return BigInt64Array.from(['1_0']);", "SyntaxError"),
    ]);
}

#[cfg(feature = "engine")]
#[test]
fn bigint_array_from_controls() {
    check(&[("return BigInt64Array.from([' 0x10 '])[0];", "16")]);
}

/// ToBigInt64 (§7.1.17) of the initial value of an `i64` global.
#[cfg(feature = "engine")]
#[test]
fn i64_global_reads_a_string_as_a_bigint() {
    check(&[
        (
            "return new WebAssembly.Global({ value: 'i64' }, '').value;",
            "0",
        ),
        (
            "return new WebAssembly.Global({ value: 'i64' }, '1_000').value;",
            "SyntaxError",
        ),
    ]);
}
