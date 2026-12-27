//! What an assignment pattern refuses: at run time a store that cannot be made
//! and a null source, and before the script runs a tree that is not a pattern.
//!
//! ECMA-262 §13.15.5 Destructuring Assignment, §6.2.5.6 PutValue.

use super::super::value::JsValue;
use super::super::Vm;
use super::eval_string;
use super::tests_destructuring_declaration::{check_bodies, run_in};
use crate::compiler::{compile_script, CompileErrorKind};
use crate::parse_script;
use crate::vm::CompileOptions;

/// `(body, expected log)`, with the helpers of the declaration cases.
fn check_logs(cases: &[(&str, &str)]) {
    let cells: Vec<_> = cases
        .iter()
        .map(|(body, expected)| ((*body).to_string(), (*expected).to_string()))
        .collect();
    check_bodies(&cells);
}

// ── V3: stores that are refused ──────────────────────────────

#[test]
fn v3_a_refused_store_closes_the_iterator() {
    check_logs(&[
        (
            "const c = 1; [c] = it(1, 2)",
            "iter,next,ret,caught:TypeError",
        ),
        (
            "(() => { const c = 1; [c] = it(1, 2) })()",
            "iter,next,ret,caught:TypeError",
        ),
        (
            "const c = 1; [...c] = it(1)",
            "iter,next,next,caught:TypeError",
        ),
        (
            "(() => { [l] = it(1, 2); let l })()",
            "iter,next,ret,caught:ReferenceError",
        ),
        ("[nope] = it(1, 2)", "iter,next,ret,caught:ReferenceError"),
        ("[...nope] = it(1)", "iter,next,next,caught:ReferenceError"),
        // The default runs first.
        (
            "[nope = f()] = it(undefined)",
            "iter,next,f,ret,caught:ReferenceError",
        ),
    ]);
}

#[test]
fn v3_a_const_of_the_script_is_not_written() {
    for (kind, expected) in [("const", "TypeError1"), ("let", "none2")] {
        let source = format!(
            "{kind} c = 1; var e = 'none'; try {{ [c] = [2] }} catch (x) {{ e = x.name }} e + c"
        );
        assert_eq!(eval_string(&source), expected);
    }
}

/// The name is resolved before the value is read (§13.15.5.5 AssignmentElement
/// step 1.a), so what the read creates is not found.
#[test]
fn v3_a_name_created_by_the_read_stays_unresolvable() {
    for (body, expected) in [
        (
            "[made] = odd(() => { globalThis.made = 1; return {value: 2, done: false} })",
            "iter,next,ret,caught:ReferenceError",
        ),
        (
            "({x: made} = {get x() { globalThis.made = 1; return 2 }})",
            "caught:ReferenceError",
        ),
        (
            "[made = (globalThis.made = 1, 2)] = []",
            "caught:ReferenceError",
        ),
        (
            "({...made} = {get x() { globalThis.made = 1; return 2 }})",
            "caught:ReferenceError",
        ),
    ] {
        let mut vm = Vm::new();
        assert_eq!(run_in(&mut vm, body), expected, "{body}");
        assert_eq!(vm.eval("made").unwrap(), JsValue::Number(1.0), "{body}");
    }
}

#[test]
fn v3_a_target_with_no_store_yet_throws_before_the_step() {
    let private = "assignment to a private name is not yet supported";
    let parent = "assignment to a super property is not yet supported";
    let mut cells = Vec::new();
    for (statement, log, message) in [
        ("[this.#p, a] = it(1, 2)", "iter,ret,", private),
        ("[...this.#p] = it(1)", "iter,ret,", private),
        ("[super.x = f()] = it(1)", "iter,ret,", parent),
        ("({x: this.#p} = {})", "", private),
        ("({[f()]: super.x, a} = {})", "f,", parent),
        ("({...super.x} = {})", "", parent),
    ] {
        cells.push((
            format!(
                "var a; class B {{}} class D extends B {{ #p; m() {{ {statement} }} }}
                 try {{ new D().m() }} catch (e) {{ log.push(e.message) }}"
            ),
            format!("{log}{message}"),
        ));
    }
    check_bodies(&cells);
}

/// A `const` refuses the write and keeps its value, and the same script with
/// `let` writes: at the function of the binding and one and two closures in.
#[test]
fn v3b_a_const_is_not_written_and_a_let_is() {
    let mut cells = Vec::new();
    for (pattern, written) in [
        ("[x] = [2]", "2"),
        ("({a: x} = {a: 2})", "2"),
        ("[...x] = [2]", "[2]"),
        ("({...x} = {a: 2})", r#"{"a":2}"#),
    ] {
        for depth in 0..3 {
            let call = (0..depth).fold(pattern.to_string(), |code, _| {
                format!("(() => {{ {code} }})()")
            });
            for (kind, expected) in [
                ("const", "TypeError,1".to_string()),
                ("let", format!("none,{written}")),
            ] {
                cells.push((
                    format!(
                        "(() => {{
                             {kind} x = 1;
                             let e = 'none';
                             try {{ {call} }} catch (error) {{ e = error.name }}
                             log.push(e, JSON.stringify(x));
                         }})()"
                    ),
                    expected,
                ));
            }
        }
    }
    check_bodies(&cells);
}

// ── R1: null and undefined ───────────────────────────────────

/// §13.15.5.2: the check is before any key or target.
#[test]
fn r1_an_object_pattern_requires_an_object_coercible_value() {
    let mut cells = Vec::new();
    for source in ["null", "undefined"] {
        for pattern in [
            "{}",
            "{...r}",
            "{...boom().x}",
            "{[f()]: a}",
            "{0: a}",
            "{x: boom().x}",
            "{x: a[f()]}",
            "{x: a}",
            "{x: [a = f()]}",
        ] {
            cells.push((
                format!("var a, r; ({pattern} = {source})"),
                "caught:TypeError".to_string(),
            ));
        }
    }
    cells.push((
        "var a; [boom().x] = null".to_string(),
        "caught:TypeError".to_string(),
    ));
    for source in ["{}", "1"] {
        cells.push((
            format!("({{}} = {source}); log.push('ok')"),
            "ok".to_string(),
        ));
    }
    check_bodies(&cells);
}

// ── E1: trees that are not patterns ──────────────────────────

/// §13.15.5.1, §8.6.4. The parser accepts these, so the compiler refuses them
/// in the code that it compiles, and nothing of the script runs. Slot for the
/// code that it skips: `#11-vm-parser-early-error-completeness`.
#[test]
fn e1_an_invalid_target_refuses_the_whole_script() {
    let mut wrong = Vec::new();
    for form in [
        "[f()] = a",
        "[1] = a",
        "[a + 1] = b",
        "[o?.x] = a",
        "({a: o?.x} = b)",
        "[...o?.x] = a",
        "({...o?.x} = a)",
        "[this] = a",
        "[eval] = a",
        "[(arguments)] = a",
        "({eval} = a)",
        "({arguments = 1} = a)",
        "({a: eval} = b)",
        "({...eval} = b)",
        "[...eval] = b",
        "[([a])] = b",
        "[({a})] = b",
        "({a: ({b})} = c)",
        "[...([a])] = b",
        "[a += 1] = b",
        "[(a = 1)] = b",
        "({a: (b = 1)} = c)",
        "({...{a}} = b)",
        "({...[a]} = b)",
        "({...({a})} = b)",
        "[...a, b] = c",
        "[...a = 1] = b",
        "({...a, b} = c)",
        "({...a = 1} = b)",
        "({a() {}} = b)",
        "({get a() {}} = b)",
        "({set a(v) {}} = b)",
        "({#p: a} = b)",
        "for ([eval] of c) ;",
        "for ([f()] in c) ;",
        "for ({a: 1} of c) ;",
        "a = [[1] = b] = c",
    ] {
        if !parse_script(form).errors.is_empty() {
            wrong.push(format!("the parser refuses {form}"));
            continue;
        }
        for source in [form.to_string(), format!("function g() {{ {form} }}")] {
            match compile_script(&source, CompileOptions::not_installed()) {
                Err(error) if error.kind == CompileErrorKind::Syntax => {}
                other => wrong.push(format!("{source}: {}", other.is_ok())),
            }
            let mut vm = Vm::new();
            let ran = vm.eval(&format!("globalThis.ran = 1; {source}"));
            if ran.is_ok() || vm.get_global("ran").is_some() {
                wrong.push(format!("{source}: the script ran"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The compound operators take no pattern.
#[test]
fn e1_only_the_plain_operator_takes_a_pattern() {
    for source in ["[a] += 1", "({a} ||= 1)", "[a] ??= b"] {
        assert!(!parse_script(source).errors.is_empty(), "{source}");
    }
}
