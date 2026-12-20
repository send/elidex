//! The scopes of a `try` statement (ECMA-262 §14.15.3): the body, the catch
//! clause and the finalizer have one each, whichever way the finalizer is entered.
//!
//! An exit out of a `try` still leaves its exception handler behind
//! (`#11-vm-abrupt-exit-leaves-handler-and-operands`), so nothing here throws in
//! the same frame after such an exit.

use super::{check_bodies, check_declarations, check_settled};

/// Statements that run a finalizer, with `BODY` for it, one per way of entering it.
const WAYS_IN: &[&str] = &[
    "try {} finally { BODY }",
    "try {} catch (e) {} finally { BODY }",
    "try { throw 0; } catch (e) {} finally { BODY }",
    "try { try { throw 0; } finally { BODY } } catch (e) {}",
    "try { try { throw 0; } catch (e) { throw 1; } finally { BODY } } catch (e) {}",
    "(function () { try { return 0; } finally { BODY } })();",
    "(function () { try { throw 0; } catch (e) { return 0; } finally { BODY } })();",
    "while (true) { try { break; } finally { BODY } }",
    "for (let n = 0; n < 1; n++) { try { continue; } finally { BODY } }",
    "(function () { try { try { return 0; } finally {} } finally { BODY } })();",
    "(function () { try { try { return 0; } finally { BODY } } finally {} })();",
];

#[test]
fn declarations_in_a_finalizer_are_bound() {
    check_bodies(&[
        (
            "let r = 0; try {} finally { for (let i = 0; i < 3; i++) r += i; } return r;",
            "3",
        ),
        (
            "let r = 0; try {} catch (e) {} finally { const k = 4; r = k; } return r;",
            "4",
        ),
        (
            "const k = 9; try {} finally { const k = 4; } return k;",
            "9",
        ),
        // These were right before finalizers had a scope.
        (
            "let r = 0; try {} finally { var k = 4; r = k; } return r;",
            "4",
        ),
        (
            "let r = 0; try {} finally { [1, 2].forEach((v) => { const w = v; r += w; }); } return r;",
            "3",
        ),
        (
            "let r = 0; try { throw 0; } catch (e) { const k = 4; r = k; } return r;",
            "4",
        ),
        (
            "const k = 9; try { const k = 4; } finally { return k; }",
            "9",
        ),
        (
            "let x = 'o'; try { throw 'c'; } catch (x) { x = 'w'; } return x;",
            "o",
        ),
    ]);
}

/// Every part has an `x` of its own, read and written directly and through a closure.
#[test]
fn each_part_sees_its_own_binding() {
    let finalizer = "let x = 'f'; x += '!'; (() => { x += '?'; })(); log.push(x);";
    let cases = [
        (
            "let x = 'o'; try { let x = 't'; log.push(x); } finally { FIN } log.push(x);",
            "t,f!?,o",
        ),
        (
            "let outer; function f() { let x = 'o'; outer = () => x; \
               try { let x = 't'; return x; } finally { FIN } } log.push(f(), outer());",
            "f!?,t,o",
        ),
        (
            "let x = 'o'; while (true) { try { let x = 't'; log.push(x); break; } finally { FIN } } \
             log.push(x);",
            "t,f!?,o",
        ),
        (
            "let x = 'o'; for (let i = 0; i < 1; i++) { \
               try { let x = 't'; log.push(x); continue; } finally { FIN } } log.push(x);",
            "t,f!?,o",
        ),
        (
            "let x = 'o'; try { try { let x = 't'; throw x; } finally { FIN } } \
             catch (e) { log.push(e); } log.push(x);",
            "f!?,t,o",
        ),
        (
            "let x = 'o'; try { throw 'c'; } catch (x) { x += '2'; log.push(x); } finally { FIN } \
             log.push(x);",
            "c2,f!?,o",
        ),
        (
            "let outer; function f() { let x = 'o'; outer = () => x; \
               try { throw 'c'; } catch (x) { return x; } finally { FIN } } log.push(f(), outer());",
            "f!?,c,o",
        ),
        (
            "let x = 'o'; try { try { throw 'c'; } catch (x) { throw x + '2'; } finally { FIN } } \
             catch (e) { log.push(e); } log.push(x);",
            "f!?,c2,o",
        ),
        (
            "let outer; function f() { let x = 'o'; outer = () => x; \
               try { try { let x = 't'; return x; } finally { let x = 'i'; log.push(x); } } \
               finally { FIN } } log.push(f(), outer());",
            "i,f!?,t,o",
        ),
    ];
    let cases: Vec<_> = cases
        .iter()
        .flat_map(|(body, expected)| {
            let body = body.replace("FIN", finalizer);
            [
                (
                    format!("const log = []; {body} return log.join();"),
                    *expected,
                ),
                (
                    format!("const log = []; class C {{ static {{ {body} }} }} return log.join();"),
                    *expected,
                ),
            ]
        })
        .collect();
    check_bodies(&cases);
}

#[test]
fn const_store_in_a_finalizer() {
    check_bodies(&[
        (
            "let x = 0; try {} finally { const x = 2; if (false) x = 3; } return 1;",
            "1",
        ),
        (
            "let x = 0; try { try {} finally { const x = 2; x = 3; } } \
             catch (e) { return e.name + ':' + x; }",
            "TypeError:0",
        ),
    ]);
}

#[test]
fn generator_resumed_into_a_finalizer() {
    let generator =
        "function* g() { let x = 1; try { yield 0; } finally { let x = 2; yield x; } return x; } \
         const it = g(); it.next(); ";
    let cases = [
        ("return it.next().value + ',' + it.next().value;", "2,1"),
        ("return it.return(9).value + ',' + it.next().value;", "2,9"),
        (
            "const first = it.throw('e').value; \
             try { it.next(); } catch (e) { return first + ',' + e; }",
            "2,e",
        ),
    ];
    let cases: Vec<_> = cases
        .iter()
        .map(|(body, expected)| (format!("{generator}{body}"), *expected))
        .collect();
    check_bodies(&cases);
}

#[test]
fn await_in_a_try_and_its_finalizer() {
    check_settled(&[
        (
            "async function f(p) { let x = 1; const log = []; \
               try { await p; } catch (e) { log.push(e); } \
               finally { let x = 2; await null; log.push(x); } \
               log.push(x); return log.join(); } \
             (async () => { const a = await f(Promise.resolve()); \
               const b = await f(Promise.reject('no')); globalThis.out = a + '|' + b; })();",
            "2,1|no,2,1",
        ),
        (
            "const log = []; \
             async function f() { let x = 1; \
               try { await Promise.reject('no'); } finally { let x = 2; await null; log.push(x); } } \
             f().catch((e) => { log.push(e); globalThis.out = log.join(); });",
            "2,no",
        ),
    ]);
}

/// Closures made by two runs of a finalizer have a binding each, as with a block in front of
/// the `try`.
#[test]
fn closures_of_two_runs() {
    let mut cases = Vec::new();
    for body in [
        "{ let c = 0; r.push(() => ++c); } try {} finally {}",
        "try {} finally { let c = 0; r.push(() => ++c); }",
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
                "function make() {{ const r = []; {body} return r[0]; }} \
                 const a = make(), b = make(); return a() + ',' + a() + ',' + b();"
            ),
            "1,2,1",
        ));
    }
    check_bodies(&cases);
}

#[test]
fn function_declarations_in_a_try_body() {
    check_declarations(&["try { BODY } finally {}", "try { BODY } catch (e) {}"]);
}

#[test]
fn function_declarations_in_a_catch_clause() {
    check_declarations(&[
        "try { throw 0; } catch (e) { BODY }",
        "try { throw 0; } catch { BODY }",
        "try { throw 0; } catch (e) { BODY } finally {}",
    ]);
    // The parameter is bound before the functions are made (§14.15.2 steps 5 and 7).
    check_bodies(&[(
        "try { throw 'p'; } catch (e) { return g(); function g() { return e; } }",
        "p",
    )]);
}

#[test]
fn function_declarations_in_a_finalizer() {
    check_declarations(WAYS_IN);
    check_bodies(&[(
        "function f(g) { try {} finally { return typeof g; function g() {} } } return f(1);",
        "function",
    )]);
}

/// A block, a `try` and a `switch` inside a finalizer have functions of their own.
#[test]
fn function_declarations_nested_in_a_finalizer() {
    check_declarations(&[
        "try {} finally { { BODY } }",
        "try {} finally { try { BODY } finally {} }",
        "try {} finally { try { throw 0; } catch (e) { BODY } }",
        "try {} finally { switch (0) { case 0: BODY } }",
    ]);
}
