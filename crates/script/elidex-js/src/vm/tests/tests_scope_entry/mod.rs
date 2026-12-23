//! Lexical scopes are entered where the analysis made them, and the functions
//! declared in one are initialized on entry (ECMA-262 §14.2.3
//! BlockDeclarationInstantiation, §10.2.11 FunctionDeclarationInstantiation).
//!
//! Split by the construct that makes the scope; this file holds the helpers.

mod branch_limits;
mod functions;
mod static_block;
mod switch;
mod try_statement;

use super::super::value::JsValue;
use super::super::Vm;

/// The string or number `source` evaluates to, or a description of the failure.
fn outcome(source: &str) -> String {
    describe(&mut Vm::new(), source)
}

fn describe(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source) {
        Ok(JsValue::String(id)) => vm.get_string(id),
        Ok(JsValue::Number(n)) => n.to_string(),
        Ok(other) => format!("{other:?}"),
        Err(e) => format!("{:?}: {}", e.kind, e.message),
    }
}

/// Compare every case before failing, so that one run shows all that differ.
fn check(cases: &[(impl AsRef<str>, impl AsRef<str>)], evaluate: impl Fn(&str) -> String) {
    let mut wrong = Vec::new();
    for (source, expected) in cases {
        let (source, expected) = (source.as_ref(), expected.as_ref());
        let got = evaluate(source);
        if got != expected {
            wrong.push(format!("got {got:?}, expected {expected:?}: {source}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A script, and its value.
pub(super) fn check_scripts(cases: &[(impl AsRef<str>, impl AsRef<str>)]) {
    check(cases, outcome);
}

/// A function body, and what it returns as a string or the name of the error it throws.
pub(super) fn check_bodies(cases: &[(impl AsRef<str>, impl AsRef<str>)]) {
    check(cases, |body| {
        outcome(&format!(
            "(function () {{ try {{ return '' + (function () {{ {body}\n }})(); }} \
             catch (e) {{ return e.name; }} }})()"
        ))
    });
}

/// A script, and the global `out` as a string once the microtasks have run.
fn check_settled(cases: &[(impl AsRef<str>, impl AsRef<str>)]) {
    check(cases, |source| {
        let mut vm = Vm::new();
        match vm.eval(source) {
            Ok(_) => describe(&mut vm, "'' + out"),
            Err(e) => format!("{:?}: {}", e.kind, e.message),
        }
    });
}

/// Check function declarations in each of `places`, statements with `BODY` where the
/// declarations go: they can be called before they are reached, and their names are not
/// visible outside.
fn check_declarations(places: &[impl AsRef<str>]) {
    let mut cases = Vec::new();
    for place in places {
        for (body, value) in [
            ("out = g(); function g() { return 'g'; }", "g"),
            ("out = g().next().value; function* g() { yield 'y'; }", "y"),
            ("out = typeof g().then; async function g() {}", "function"),
            ("let c = 'c'; out = g(); function g() { return c; }", "c"),
        ] {
            let statement = place.as_ref().replace("BODY", body);
            cases.push((
                format!("let out; {statement} return out + ':' + typeof g;"),
                format!("{value}:undefined"),
            ));
            cases.push((
                format!("let out; let g = 1; {statement} return out + ':' + g;"),
                format!("{value}:1"),
            ));
        }
    }
    check_bodies(&cases);
}
