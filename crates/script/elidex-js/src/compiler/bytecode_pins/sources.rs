//! The pinned sources. Both corpora come from the same lists.

/// A Use Strict Directive, as the first line of a source.
pub(super) const DIRECTIVE: &str = "'use strict';\n";

pub(super) struct Source {
    pub name: String,
    pub text: String,
}

/// Stores to the name `x`: name, statement, and whether it declares `x` with
/// `var`.
const STORES: &[(&str, &str, bool)] = &[
    ("assign", "x = 1;", false),
    ("assign-chain", "x = y = 1;", false),
    ("assign-value", "y(x = 1);", false),
    ("add", "x += 1;", false),
    ("sub", "x -= 1;", false),
    ("mul", "x *= 2;", false),
    ("div", "x /= 2;", false),
    ("mod", "x %= 2;", false),
    ("exp", "x **= 2;", false),
    ("shl", "x <<= 1;", false),
    ("shr", "x >>= 1;", false),
    ("ushr", "x >>>= 1;", false),
    ("bit-and", "x &= 1;", false),
    ("bit-or", "x |= 1;", false),
    ("bit-xor", "x ^= 1;", false),
    ("logical-and", "x &&= 1;", false),
    ("logical-or", "x ||= 1;", false),
    ("nullish", "x ??= 1;", false),
    ("pre-inc", "++x;", false),
    ("post-inc", "x++;", false),
    ("pre-dec", "--x;", false),
    ("post-dec", "x--;", false),
    ("update-value", "y(x++, ++x, x--, --x);", false),
    ("var-init", "var x = 1;", true),
    ("for-of", "for (x of [1]) {}", false),
    ("for-in", "for (x in { a: 1 }) {}", false),
    ("for-var-of", "for (var x of [1]) {}", true),
    ("for-var-in", "for (var x in { a: 1 }) {}", true),
    ("for-init", "for (x = 0; x < 1; x += 1) {}", false),
    ("for-var-init", "for (var x = 0; x < 1; x++) {}", true),
    ("for-of-array-pattern", "for ([x] of [[1]]) {}", false),
    (
        "for-of-object-pattern",
        "for ({ a: x = 2 } of [{}]) {}",
        false,
    ),
    ("array-pattern", "[x] = [1];", false),
    ("array-default", "[x = 2] = [];", false),
    ("array-rest", "[y, ...x] = [1, 2];", false),
    ("array-nested", "[[x] = [2]] = [];", false),
    ("object-pattern", "({ a: x } = { a: 1 });", false),
    ("object-shorthand", "({ x } = { x: 1 });", false),
    ("object-default", "({ x = 2 } = {});", false),
    ("object-computed", "({ [y]: x } = {});", false),
    ("object-rest", "({ a: y, ...x } = { a: 1, b: 2 });", false),
    ("var-array-pattern", "var [x = 2, ...y] = [];", true),
    ("var-object-pattern", "var { a: x = 2, ...y } = {};", true),
    ("call-right", "x = y();", false),
    ("call-right-compound", "x += y();", false),
    ("call-right-logical", "x ||= y();", false),
    ("assign-right-compound", "x += y = 1;", false),
];

/// The place where every one of [`STORES`] stands: each store to a global name
/// that nothing in the source declares.
const EVERY_STORE: &str = "global-top";

/// The stores of the other places, one for each way to emit a store.
const FEW_STORES: &[&str] = &[
    "assign",
    "assign-value",
    "add",
    "logical-or",
    "pre-inc",
    "post-dec",
    "var-init",
    "for-of",
    "for-in",
    "array-default",
    "object-rest",
    "var-object-pattern",
];

/// Where the statement of a store stands: name, the text before and after it,
/// and whether a `var x` is allowed there.
const PLACES: &[(&str, &str, &str, bool)] = &[
    ("global-top", "", "", true),
    ("global-in-function", "function f() { ", " }", true),
    ("local", "function f() { var x = 0; ", " }", true),
    (
        "captured",
        "function f() { var x = 0; function g() { return x; } ",
        " }",
        true,
    ),
    (
        "upvalue",
        "function f() { var x = 0; return function g() { x; ",
        " }; }",
        false,
    ),
    ("top-let", "let x = 0; ", "", false),
    ("top-const", "const x = 0; ", "", false),
    ("let-in-function", "function f() { let x = 0; ", " }", false),
    (
        "const-in-function",
        "function f() { const x = 0; ",
        " }",
        false,
    ),
    ("parameter", "function f(x) { ", " }", true),
    ("own-name", "(function x() { ", " });", true),
];

/// Stores whose right side suspends.
const SUSPENDING: &[(&str, &str)] = &[
    ("yield-assign", "function* g() { x = yield 1; }"),
    ("yield-compound", "function* g() { x += yield 1; }"),
    ("yield-logical", "function* g() { x &&= yield 1; }"),
    ("yield-default", "function* g() { [x = yield 1] = []; }"),
    ("yield-local", "function* g() { var x; x = yield 1; }"),
    ("yield-var", "function* g() { var x = yield 1; }"),
    ("yield-delegate", "function* g() { x = yield* []; }"),
    ("await-assign", "async function g() { x = await y; }"),
    ("await-compound", "async function g() { x += await y; }"),
    ("await-logical", "async function g() { x ??= await y; }"),
    (
        "await-default",
        "async function g() { ({ x = await y } = {}); }",
    ),
    ("await-local", "async function g() { var x; x = await y; }"),
    ("await-for", "async function g() { for await (x of y) {} }"),
];

/// Every other construct.
const OTHERS: &[(&str, &str)] = &[
    ("property/assign", "o.x = 1; o[k] = 1;"),
    ("property/compound", "o.x += 1; o[k] += 1;"),
    ("property/logical", "o.x &&= 1; o.x ||= 1; o.x ??= 1;"),
    (
        "property/logical-element",
        "o[k] &&= 1; o[k] ||= 1; o[k] ??= 1;",
    ),
    ("property/update", "o.x++; ++o.x; o.x--; --o.x;"),
    ("property/update-element", "o[k]++; ++o[k]; o[k]--; --o[k];"),
    ("property/delete", "delete o.x; delete o[k];"),
    ("property/pattern", "[o.x] = [1]; ({ a: o[k] } = {});"),
    (
        "property/for-head",
        "for (o.x of [1]) {} for (o[k] in o) {}",
    ),
    (
        "property/in-function",
        "function f(o, k) { o.x = 1; o[k] += 1; o.x ??= 2; o[k]++; delete o.x; }",
    ),
    ("this/top", "this; this.x = 1;"),
    ("this/function", "function f() { this.x = 1; return this; }"),
    ("this/method", "({ m() { return this; } });"),
    ("this/arrow", "(() => this);"),
    (
        "this/arrow-in-function",
        "function f() { return () => this; }",
    ),
    (
        "arguments/read",
        "function f() { return arguments.length; }",
    ),
    (
        "arguments/read-with-parameter",
        "function f(a) { return arguments[0]; }",
    ),
    (
        "arguments/element-write",
        "function f(a) { arguments[0] = 2; return a; }",
    ),
    (
        "arguments/parameter-write",
        "function f(a) { a = 2; return arguments[0]; }",
    ),
    (
        "arguments/without-parameters",
        "function f() { arguments[0] = 1; }",
    ),
    (
        "arguments/in-arrow",
        "function f(a) { a = 2; return () => arguments; }",
    ),
    (
        "arguments/default-parameter",
        "function f(a = 1) { a = 2; return arguments; }",
    ),
    (
        "arguments/rest-parameter",
        "function f(...a) { a = 2; return arguments; }",
    ),
    ("call/plain", "f(); f(1, 2);"),
    ("call/method", "o.m(); o[k](1); o?.m();"),
    ("call/spread", "f(...a); o.m(...a); new F(...a);"),
    ("call/new", "new F(1);"),
    ("call/tagged", "f`a${1}`; o.m`b`;"),
    ("call/in-function", "function g(f, o) { f(); o.m(); }"),
    ("function/declaration", "function f() { x = 1; }"),
    ("function/expression", "(function () { x = 1; });"),
    ("function/named-expression", "(function f() { x = 1; });"),
    ("function/arrow-expression", "(() => (x = 1));"),
    ("function/arrow-block", "(() => { x = 1; });"),
    ("function/async-arrow-expression", "(async () => (x = 1));"),
    (
        "function/async-arrow-block",
        "(async () => { x = await 1; });",
    ),
    ("function/generator", "function* g() { x = 1; }"),
    ("function/async", "async function g() { x = 1; }"),
    (
        "function/async-generator",
        "async function* g() { x = yield 1; }",
    ),
    ("function/method", "({ m() { x = 1; } });"),
    ("function/computed-key", "({ [(x = 'k')]() {} });"),
    (
        "function/accessor",
        "({ get p() { x = 1; return x; }, set p(v) { x = v; } });",
    ),
    ("block/declaration", "{ function g() { x = 1; } g(); }"),
    ("block/if", "if (y) { function g() { x = 1; } }"),
    (
        "block/in-function",
        "function f() { { function g() { x = 1; } g(); } return typeof g; }",
    ),
    (
        "block/switch",
        "switch (y) { case 0: function g() { x = 1; } break; }",
    ),
    ("typeof/global", "typeof x;"),
    ("typeof/in-function", "function f() { return typeof x; }"),
    ("typeof/let", "let x; typeof x;"),
    ("typeof/parameter", "function f(x) { return typeof x; }"),
    ("typeof/property", "typeof o.x;"),
    ("assign-paren", "(x) = 1;"),
    ("assign-function", "x = function () {};"),
    ("pattern-default-assign", "[y = (x = 1)] = [];"),
    ("param-default-assign", "function f(a = (x = 1)) {}"),
    (
        "class-in-function",
        "function f() { class A extends (x = B) { [x = 1]() {} [x = 2] = (x = 3); static { x = 4; } } x = 5; }",
    ),
];

/// Global stores in the code of a class, which is strict in any script
/// (ECMA-262 §11.2.2).
const CLASSES: &[(&str, &str)] = &[
    ("class/constructor", "class C { constructor() { x = 1; } }"),
    (
        "class/derived-constructor",
        "class C extends B { constructor() { super(); x = 1; } }",
    ),
    (
        "class/method",
        "class C { m() { x = 1; } static s() { x += 1; } }",
    ),
    (
        "class/accessor",
        "class C { get p() { return (x = 1); } set p(v) { x = v; } }",
    ),
    (
        "class/field",
        "class C { f = (x = 1); static s = (x += 1); }",
    ),
    ("class/static-block", "class C { static { x = 1; x++; } }"),
    ("class/heritage", "class C extends (x = B) {}"),
    ("class/computed-key", "class C { [(x = 'k')]() {} }"),
    (
        "class/expression",
        "(class { m() { [x] = [1]; for (x of y) {} } });",
    ),
];

/// Sources in which a directive makes one function strict and not the code
/// around it.
const NESTED: &[(&str, &str)] = &[
    (
        "nested/function-only",
        "x = 1; function f() { 'use strict'; x = 2; } x = 3;",
    ),
    (
        "nested/outer-only",
        "function o() { 'use strict'; x = 1; function i() { x = 2; } }",
    ),
    (
        "nested/inner-only",
        "function o() { function i() { 'use strict'; x = 1; } x = 2; }",
    ),
    (
        "nested/strict-arrow",
        "() => { \"use strict\"; x = 1; }; x = 2;",
    ),
    (
        "nested/param-default",
        "function f() { \"use strict\"; function g(a = (x = 1)) {} } x = 2;",
    ),
];

/// The sources of both corpora, without a directive.
fn shared() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for &(place, before, after, var_allowed) in PLACES {
        for &(store, statement, is_var) in STORES {
            let wanted = place == EVERY_STORE || FEW_STORES.contains(&store);
            if wanted && (var_allowed || !is_var) {
                out.push((
                    format!("{place}/{store}"),
                    format!("{before}{statement}{after}"),
                ));
            }
        }
    }
    let suspending = SUSPENDING
        .iter()
        .map(|&(name, text)| (format!("suspend/{name}"), text.to_string()));
    out.extend(suspending);
    out.extend(owned(OTHERS));
    out.extend(owned(CLASSES));
    out
}

fn owned(list: &'static [(&str, &str)]) -> impl Iterator<Item = (String, String)> {
    list.iter()
        .map(|&(name, text)| (name.to_string(), text.to_string()))
}

pub(super) fn strict_sources() -> Vec<Source> {
    shared()
        .into_iter()
        .map(|(name, text)| Source {
            name,
            text: format!("{DIRECTIVE}{text}"),
        })
        .collect()
}

pub(super) fn non_strict_sources() -> Vec<Source> {
    shared()
        .into_iter()
        .chain(owned(NESTED))
        .map(|(name, text)| Source { name, text })
        .collect()
}
