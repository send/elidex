//! The scope of a CaseBlock (ECMA-262 §14.12.4): all clauses share it, the
//! discriminant is outside it, and its functions exist before the first comparison.

use super::{check_bodies, check_declarations, check_scripts};

#[test]
fn declarations_in_a_case_are_bound() {
    check_bodies(&[
        ("switch (1) { case 1: const y = 5; return y; }", "5"),
        ("switch (1) { case 1: { const y = 5; return y; } }", "5"),
        (
            "switch (1) { case 1: for (let i = 0; i < 2; i++) { if (i) return i; } }",
            "1",
        ),
        (
            "switch (1) { case 1: const y = 5; return [1].map(() => y)[0]; }",
            "5",
        ),
        (
            "switch (1) { case 1: class K { m() { return 7; } } return new K().m(); }",
            "7",
        ),
    ]);
    check_scripts(&[("let r; switch (1) { case 1: const y = 5; r = y; } r;", "5")]);
}

#[test]
fn outer_binding_of_the_same_name_is_kept() {
    check_bodies(&[
        (
            "const y = 9; switch (1) { case 1: const y = 5; } return y;",
            "9",
        ),
        (
            "let y = 9, r; switch (1) { case 1: let y = 5; { r = y; } } return r + ':' + y;",
            "5:9",
        ),
        (
            "let y = 9, r; switch (1) { case 1: let y = 5; for (let i = 0; i < 1; i++) r = y; } \
             return r + ':' + y;",
            "5:9",
        ),
        (
            "let y = 1; switch (3) { case 1: let y = 2; } return y;",
            "1",
        ),
    ]);
}

#[test]
fn case_expression_reads_the_shared_scope() {
    check_bodies(&[
        (
            "let x = 0; switch (0) { case x: return 'outer'; case 1: let x = 1; }",
            "ReferenceError",
        ),
        (
            "let y = 'outer'; switch (2) { default: let y = 'd'; case 2: return y; }",
            "ReferenceError",
        ),
    ]);
}

#[test]
fn clauses_around_default_and_fallthrough() {
    check_bodies(&[
        (
            "let r = ''; switch (9) { case 1: r += 'a'; default: const y = 'd'; r += y; \
             case 2: r += y; } return r;",
            "dd",
        ),
        (
            "switch (1) { case 1: let y = 1; case 2: y += 1; case 3: return y; }",
            "2",
        ),
        (
            "let r = 0; for (let i = 0; i < 3; i++) { \
               switch (i) { case 1: let k = i; if (k === 1) continue; } r += i; } return r;",
            "2",
        ),
        (
            "let r = 0; switch (1) { case 1: let k = 3; r = k; break; default: r = 9; } return r;",
            "3",
        ),
    ]);
}

/// A write to a `const` of an unselected clause is compiled, not run.
#[test]
fn const_store_in_a_clause() {
    check_bodies(&[
        (
            "let x = 0; switch (0) { case 1: const x = 2; x = 3; } return x;",
            "0",
        ),
        (
            "let x = 0; try { switch (1) { case 1: const x = 2; x = 3; } } \
             catch (e) { return e.name + ':' + x; }",
            "TypeError:0",
        ),
    ]);
}

#[test]
fn functions_of_every_clause_exist_before_the_first_comparison() {
    check_bodies(&[
        (
            "function f(g) { switch (0) { case 0: return typeof g; case 1: function g() {} } } \
             return f(() => 0);",
            "function",
        ),
        (
            "function f(g) { switch (0) { case 0: return typeof g; case 1: function g() {} } } \
             return f(1);",
            "function",
        ),
        (
            "function f(g) { switch (1) { case typeof g === 'function' ? 1 : 0: return 'hit'; \
               default: function g() {} return 'miss'; } } return f(1);",
            "hit",
        ),
        (
            "function f(g) { switch (typeof g) { case 'number': return typeof g; \
               case 1: function g() {} } } return f(1);",
            "function",
        ),
        (
            "switch (0) { case 0: let c = 5; return g(); case 1: function g() { return c; } }",
            "5",
        ),
        (
            "switch (0) { case 0: return g().next().value; case 1: function* g() { yield 'y'; } }",
            "y",
        ),
        (
            "switch (0) { case 0: return typeof g().then; case 1: async function g() {} }",
            "function",
        ),
        (
            "let g = 1; switch (0) { case 0: function g() {} } return g;",
            "1",
        ),
        // A block inside a clause has its own function.
        (
            "function f(g) { switch (0) { case 0: { return typeof g; function g() {} } } } \
             return f(1);",
            "function",
        ),
    ]);
}

#[test]
fn function_declarations_in_a_clause() {
    check_declarations(&[
        "switch (0) { case 0: BODY }",
        "switch (0) { default: BODY }",
        "switch (0) { case 0: { BODY } }",
    ]);
}

/// Closures made by two runs of one clause have a binding each.  The first case is the same
/// shape with a block, which the clause has to match.
#[test]
fn closures_of_two_iterations() {
    let mut cases = Vec::new();
    for body in [
        "{ let c = 0; r.push(() => ++c); }",
        "switch (0) { case 0: let c = 0; r.push(() => ++c); }",
    ] {
        cases.push((
            format!(
                "function make() {{ const r = []; for (let i = 0; i < 2; i++) {{ {body} }} return r; }} \
                 const r = make(); return r[0]() + ',' + r[1]();"
            ),
            "1,1",
        ));
        cases.push((
            format!(
                "function make() {{ let c = 'outer'; const r = []; \
                   for (let i = 0; i < 2; i++) {{ {body} }} r.push(() => c); return r; }} \
                 const r = make(); return r[0]() + ',' + r[1]() + ',' + r[2]();"
            ),
            "1,1,outer",
        ));
    }
    check_bodies(&cases);
}
