//! Every expression leaves exactly one value on the operand stack.
//!
//! An expression that leaves an extra value looks right where nothing lies
//! above or below it (`var x = a ?? b`): locals are read by slot, and the end
//! of a frame cuts its operands off. So each case here is evaluated between
//! two other values, as an array element and as an argument of a call, where
//! a value too many or too few moves a neighbour or the callee.

use super::eval_global_string;
use crate::ast::ExprKind;
use std::collections::BTreeSet;

/// An expression, the code around the statement that evaluates it (`@` is
/// that statement), and the expected `String(value)`. The value is `None`
/// where the VM has only a stub or where its text says nothing.
struct Case {
    around: &'static str,
    expr: &'static str,
    value: Option<&'static str>,
}

/// The kinds that a valid program has: every arm of [`kind_name`] but `Error`
/// and `Spread`. The spread of a list, a call or an object is part of the node
/// around it, not an expression.
const KINDS: usize = 28;

const PRELUDE: &str = "globalThis.out = 'not reached'; \
    function show(l) { return [l[0], String(l[1]), l[2], l.length].join('|'); } \
    function g(a, b, c) { return show(arguments.length === 3 ? [a, b, c] : []); } \
    function id(x) { return x; } \
    var o = { x: 4, n: null, u: undefined, m(a) { return a; }, self() { return this === o; } }; \
    var one = 1, zero = 0, nul = null, und, str = 's', arr = [4, 5], big = 3n;";

const fn case(expr: &'static str, value: &'static str) -> Case {
    Case {
        around: "@",
        expr,
        value: Some(value),
    }
}

const fn shape_only(around: &'static str, expr: &'static str) -> Case {
    Case {
        around,
        expr,
        value: None,
    }
}

fn check(case: &Case) {
    for statement in [
        "globalThis.out = show([7, (E), 8]);",
        "globalThis.out = g(7, (E), 8);",
    ] {
        let source = source_of(case, statement);
        let out = eval_global_string(&source, "out");
        match case.value {
            Some(value) => assert_eq!(out, format!("7|{value}|8|3"), "in: {source}"),
            None => assert!(
                out.starts_with("7|") && out.ends_with("|8|3"),
                "got {out} in: {source}"
            ),
        }
    }
}

fn source_of(case: &Case, statement: &str) -> String {
    let statement = statement.replace('E', case.expr);
    format!("{PRELUDE} {}", case.around.replace('@', &statement))
}

/// `??`, `||` and `&&`, on the path that evaluates the right side and on the
/// one that does not, wherever an operand can stand.
const LOGICAL: &[Case] = &[
    case("1 ?? 2", "1"),
    case("null ?? 2", "2"),
    case("und ?? 2", "2"),
    case("zero ?? 2", "0"),
    case("nul ?? und", "undefined"),
    case("und ?? nul", "null"),
    case("1 || 2", "1"),
    case("0 || 2", "2"),
    case("0 && 2", "0"),
    case("1 && 2", "2"),
    // Nested on either side.
    case("(nul ?? und) ?? 3", "3"),
    case("(nul ?? 2) ?? 3", "2"),
    case("nul ?? (und ?? 3)", "3"),
    case("nul ?? (2 ?? 3)", "2"),
    case("(nul ?? 0) || (und ?? 5)", "5"),
    case("(one && nul) ?? 6", "6"),
    // Under an operator, with the operand on either side.
    case("10 + (nul ?? 5)", "15"),
    case("10 + (one ?? 5)", "11"),
    case("(nul ?? 5) * 2", "10"),
    case("-(nul ?? 5)", "-5"),
    case("typeof (nul ?? 5)", "number"),
    case("(nul ?? 5) === (5 ?? 6)", "true"),
    case("(nul ?? 0) ? 1 : (nul ?? 2)", "2"),
    // As an argument, an element, a value, a key, a callee, an object.
    case("id(1 ?? 2)", "1"),
    case("id(nul ?? 2)", "2"),
    case("id(...(nul ?? arr))", "4"),
    case("o.m(1 ?? 2)", "1"),
    case("o.m(nul ?? 2)", "2"),
    case("new Array(1 ?? 2, nul ?? 2).join('-')", "1-2"),
    case("[1 ?? 2, nul ?? 2, ...(nul ?? arr)].join('-')", "1-2-4-5"),
    case("({ a: 1 ?? 2, [nul ?? 'b']: nul ?? 2 }).b", "2"),
    case("o['x' ?? 'n']", "4"),
    case("o[nul ?? 'x']", "4"),
    case("(nul ?? id)(6)", "6"),
    case("(id ?? nul)(6)", "6"),
    case("(nul ?? o).x", "4"),
    case("(nul ?? o)?.x", "4"),
    case("(nul ?? o).self()", "true"),
    case("o?.m(nul ?? 6)", "6"),
    case("o?.[nul ?? 'x']", "4"),
    case("`a${nul ?? 'b'}c${1 ?? 2}d`", "abc1d"),
    case("(nul ?? 1, one ?? 2)", "1"),
    // On the right side of an assignment.
    case("o.x = nul ?? 9", "9"),
    case("o[nul ?? 'x'] = 1 ?? 9", "1"),
    case("o[nul ?? 'x'] += nul ?? 9", "13"),
    case("o.n ??= nul ?? 9", "9"),
    case("one += nul ?? 9", "10"),
    // In a default value and in a class.
    case("((a = nul ?? 3) => a ?? 4)()", "3"),
    case("(class { static p = nul ?? 3 }).p", "3"),
    case(
        "(class { static [nul ?? 'p']() { return 1 ?? 2; } }).p()",
        "1",
    ),
];

/// At least one expression of every [`ExprKind`], and each form that
/// compiles in a way of its own.
const EVERY_KIND: &[Case] = &[
    case("one", "1"),
    case("NaN", "NaN"),
    case("'s'", "s"),
    case("12n", "12"),
    case("/a/g", "/a/g"),
    case("[1, , ...arr]", "1,,4,5"),
    case("({ a: 1, ...o, get b() { return 2; }, ['c']: 3 }).c", "3"),
    case("typeof function () {}", "function"),
    case("(() => 3)()", "3"),
    case("(class { static s = 3; static m() {} f = 1; })['s']", "3"),
    case("typeof class extends Array {}", "function"),
    case("`a${one}b`", "a1b"),
    case("``", ""),
    case("-one", "-1"),
    case("+str", "NaN"),
    case("!one", "false"),
    case("~one", "-2"),
    case("typeof one", "number"),
    case("typeof missing", "undefined"),
    case("void one", "undefined"),
    case("delete o.x", "true"),
    case("delete o['x']", "true"),
    case("delete one.x", "true"),
    case("one++", "1"),
    case("++one", "2"),
    case("one--", "1"),
    case("o.x++", "4"),
    case("--o.x", "3"),
    case("arr[0]++", "4"),
    case("++arr[one]", "6"),
    case("one + 2", "3"),
    case("one - 2", "-1"),
    case("3 * 2", "6"),
    case("3 / 2", "1.5"),
    case("5 % 3", "2"),
    case("2 ** 3", "8"),
    case("one << 3", "8"),
    case("-8 >> 1", "-4"),
    case("8 >>> 1", "4"),
    case("6 & 3", "2"),
    case("6 | 3", "7"),
    case("6 ^ 3", "5"),
    case("one == '1'", "true"),
    case("one != 1", "false"),
    case("one === 1", "true"),
    case("one !== 1", "false"),
    case("one < 2", "true"),
    case("one <= 0", "false"),
    case("one > 0", "true"),
    case("one >= 2", "false"),
    case("'x' in o", "true"),
    case("arr instanceof Array", "true"),
    case("one = 5", "5"),
    case("one += 5", "6"),
    case("one **= 5", "1"),
    case("one &&= 5", "5"),
    case("zero &&= 5", "0"),
    case("one ||= 5", "1"),
    case("zero ||= 5", "5"),
    case("one ??= 5", "1"),
    case("und ??= 5", "5"),
    case("o.x = 5", "5"),
    case("o.x -= 5", "-1"),
    case("o.x &&= 5", "5"),
    case("o.n &&= 5", "null"),
    case("o.x ||= 5", "4"),
    case("o.n ||= 5", "5"),
    case("o.x ??= 5", "4"),
    case("o.n ??= 5", "5"),
    case("arr[0] = 5", "5"),
    case("arr[0] *= 5", "20"),
    case("arr[0] &&= 5", "5"),
    case("arr[2] &&= 5", "undefined"),
    case("arr[0] ||= 5", "4"),
    case("arr[2] ||= 5", "5"),
    case("arr[0] ??= 5", "4"),
    case("arr[2] ??= 5", "5"),
    case("[one, zero] = arr", "4,5"),
    case("[o.x, arr[0]] = arr", "5,5"),
    case("[, o[str]] = arr", "4,5"),
    case("[one, ...zero] = arr", "4,5"),
    case("[...o.x] = arr", "4,5"),
    case("[...o[str]] = arr", "4,5"),
    case("[[one], { length: o.x }] = [arr, arr]", "4,5,4,5"),
    case("[one = 3, o.x = 2] = [und, und]", ","),
    case("[] = arr", "4,5"),
    case("({ x: one, ['n']: zero } = o)", "[object Object]"),
    case("({ x: o.n, [str]: o[str] } = o)", "[object Object]"),
    case("({ length: one, ...zero } = arr)", "4,5"),
    case("({ length: one, ...o.x } = arr)", "4,5"),
    case("({ length: one, ...o[str] } = arr)", "4,5"),
    case("({} = arr)", "4,5"),
    case("one ? 2 : 3", "2"),
    case("zero ? 2 : 3", "3"),
    case("o.x", "4"),
    case("o['x']", "4"),
    case("str.length", "1"),
    case("o?.x", "4"),
    case("nul?.x", "undefined"),
    case("o?.['x']", "4"),
    case("nul?.['x']", "undefined"),
    case("o?.self()", "true"),
    case("nul?.self()", "undefined"),
    case("id?.(3)", "3"),
    case("nul?.(3)", "undefined"),
    case("id?.(...arr)", "4"),
    case("o.m?.(3)", "3"),
    case("o.u?.(3)", "undefined"),
    case("o?.x.y", "undefined"),
    case("nul?.x.y", "undefined"),
    case("(o?.n)?.x", "undefined"),
    case("id()", "undefined"),
    case("id(3)", "3"),
    case("id(...arr)", "4"),
    case("id(3, ...arr)", "3"),
    case("o.m(3)", "3"),
    case("o['m'](3)", "3"),
    case("o.m(...arr)", "4"),
    case("new Array(1, 2).length", "2"),
    case("new Array(...arr).length", "2"),
    case("(1, 2, 3)", "3"),
    shape_only("@", "this"),
    shape_only("@", "import('x')"),
    shape_only("@", "import('x', {})"),
    shape_only("@", "id`a${one}b`"),
    Case {
        around: "(function () { @ })();",
        expr: "new.target",
        value: Some("undefined"),
    },
    Case {
        around: "(function* () { @ })().next();",
        expr: "function* () { yield 1; }().next().value",
        value: Some("1"),
    },
    Case {
        around: "var it = (function* () { @ })(); it.next(); it.next(5);",
        expr: "yield 1",
        value: Some("5"),
    },
    Case {
        around: "var it = (function* () { @ })(); it.next(); it.next(5);",
        expr: "yield",
        value: Some("5"),
    },
    Case {
        around: "var it = (function* () { @ })(); it.next(); it.next(); it.next();",
        expr: "yield* arr",
        value: Some("undefined"),
    },
    Case {
        around: "(async function () { @ })();",
        expr: "await 5",
        value: Some("5"),
    },
    Case {
        around: "(async function () { @ })();",
        expr: "(await nul) ?? await 5",
        value: Some("5"),
    },
    shape_only(
        "class A { constructor() { this.a = 1; } } \
         new (class extends A { constructor() { @ } })();",
        "super()",
    ),
    shape_only(
        "class A { constructor() { this.a = 1; } } \
         new (class extends A { constructor() { @ } })();",
        "super(...arr)",
    ),
    shape_only("class C { #p; static t(v) { @ } } C.t({});", "#p in v"),
];

#[test]
fn logical_operators_leave_one_value() {
    for case in LOGICAL {
        check(case);
    }
}

#[test]
fn every_kind_of_expression_leaves_one_value() {
    for case in EVERY_KIND {
        check(case);
    }
}

/// `??` repeated in one frame, where each evaluation would add its own.
#[test]
fn nullish_coalescing_in_a_loop() {
    let source = "globalThis.out = ''; var t = 0; \
        for (var i = 0; i < 1000; i++) { t += i ?? 0; t += null ?? 1; } \
        globalThis.out = String(t);";
    assert_eq!(eval_global_string(source, "out"), "500500");
}

/// The right side runs only when the left side is null or undefined
/// (ECMA-262 §13.13.1, CoalesceExpression steps 3-4).
#[test]
fn nullish_coalescing_evaluates_the_right_side_only_when_needed() {
    let source = "globalThis.out = ''; var log = []; \
        function t(name, v) { log.push(name); return v; } \
        [t('a', 1) ?? t('b', 2), t('c', null) ?? t('d', 3), t('e', 0) ?? t('f', 4)]; \
        globalThis.out = log.join('');";
    assert_eq!(eval_global_string(source, "out"), "acde");
}

/// The name of a kind. No wildcard arm: a new kind does not compile until it
/// is named here, and the test below then asks for a case that uses it.
fn kind_name(kind: &ExprKind) -> &'static str {
    match kind {
        ExprKind::Identifier(_) => "Identifier",
        ExprKind::Literal(_) => "Literal",
        ExprKind::This => "This",
        ExprKind::Super => "Super",
        ExprKind::Array(_) => "Array",
        ExprKind::Object(_) => "Object",
        ExprKind::Function(_) => "Function",
        ExprKind::Class(_) => "Class",
        ExprKind::Template(_) => "Template",
        ExprKind::TaggedTemplate { .. } => "TaggedTemplate",
        ExprKind::Unary { .. } => "Unary",
        ExprKind::Update { .. } => "Update",
        ExprKind::Binary { .. } => "Binary",
        ExprKind::Logical { .. } => "Logical",
        ExprKind::Assignment { .. } => "Assignment",
        ExprKind::Conditional { .. } => "Conditional",
        ExprKind::Member { .. } => "Member",
        ExprKind::OptionalChain { .. } => "OptionalChain",
        ExprKind::Call { .. } => "Call",
        ExprKind::New { .. } => "New",
        ExprKind::DynamicImport { .. } => "DynamicImport",
        ExprKind::Arrow(_) => "Arrow",
        ExprKind::Spread(_) => "Spread",
        ExprKind::Yield { .. } => "Yield",
        ExprKind::Await(_) => "Await",
        ExprKind::Sequence(_) => "Sequence",
        ExprKind::MetaProperty(_) => "MetaProperty",
        ExprKind::Paren(_) => "Paren",
        ExprKind::PrivateIn { .. } => "PrivateIn",
        ExprKind::Error => "Error",
    }
}

#[test]
fn the_cases_use_every_kind_of_expression() {
    let mut seen = BTreeSet::new();
    for case in EVERY_KIND.iter().chain(LOGICAL) {
        let source = source_of(case, "(E);");
        let parsed = crate::parse_script(&source);
        assert!(parsed.errors.is_empty(), "{:?} in: {source}", parsed.errors);
        seen.extend(parsed.program.exprs.iter().map(|e| kind_name(&e.kind)));
    }
    assert!(!seen.contains("Error") && !seen.contains("Spread"));
    assert_eq!(seen.len(), KINDS, "kinds in the cases: {seen:?}");
}
