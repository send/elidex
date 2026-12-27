//! An assignment to a global name holds the reference its left side resolved to
//! (ECMA-262 §13.15.2): what runs between the left side and the write does not
//! change whether the name resolved. The base of the reference is the whole
//! global environment, so the write asks the declarative record again
//! (§9.1.1.4.5).
//!
//! Where a declarative binding appears in between, a script loaded with
//! `importScripts` declares it.

#![cfg(feature = "engine")]

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use url::Url;

use super::super::Vm;
use super::assert_eval_string;
use super::tests_script_evaluation::{self as script_evaluation, run};
use super::tests_worker::{js_response, with_worker_vm, WORKER_URL};
use crate::bytecode::disasm::disassemble_script;
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

/// `script` as strict code. The twins of the tests of strict code run their
/// scripts without the directive: through [`not_strict`] or through
/// `script_evaluation::check_after`.
fn strict(script: &str) -> String {
    format!("'use strict'; {script}")
}

/// `script` with no directive, for the twins of the tests of strict code.
#[cfg(feature = "compat-webapi")]
fn not_strict(script: &str) -> String {
    script.to_string()
}

fn assert_true(vm: &mut Vm, source: &str) {
    assert_eval_string(vm, &strict(&format!("String({source})")), "true");
}

fn assert_refused(vm: &mut Vm, source: &str, name: &str) {
    script_evaluation::assert_refused(vm, &strict(source), name);
}

fn run_strict(vm: &mut Vm, scripts: &[&str]) {
    let scripts: Vec<String> = scripts.iter().map(|script| strict(script)).collect();
    run(vm, &scripts.iter().map(String::as_str).collect::<Vec<_>>());
}

fn check_after(scripts: &[&str], last: &str) {
    let mut vm = Vm::new();
    run_strict(&mut vm, scripts);
    assert_true(&mut vm, last);
}

/// Run `f` in a dedicated worker that can load each of `helpers` once.
pub(super) fn in_worker(helpers: &[(&str, &'static str)], f: impl FnOnce(&mut Vm)) {
    let responses = helpers
        .iter()
        .map(|&(name, body)| {
            let url = format!("https://example.com/app/{name}");
            let response = js_response(&url, "text/javascript", body.as_bytes());
            (Url::parse(&url).unwrap(), Ok(response))
        })
        .collect();
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(responses)));
        f(vm);
    });
}

/// Run `scripts`, each one script, in a worker that can load `helpers` once
/// each, then check `last`.
fn worker_check(helpers: &[(&str, &'static str)], scripts: &[&str], last: &str) {
    worker_reads(helpers, scripts, &format!("String({last})"), "true");
}

/// [`worker_check`] for a string: `last` evaluates to `expected`.
fn worker_reads(helpers: &[(&str, &'static str)], scripts: &[&str], last: &str, expected: &str) {
    worker_reads_as(strict, helpers, scripts, last, expected);
}

/// [`worker_reads`] with each source made into a script by `script`.
fn worker_reads_as(
    script: fn(&str) -> String,
    helpers: &[(&str, &'static str)],
    scripts: &[&str],
    last: &str,
    expected: &str,
) {
    // Leaked: the response takes a `&'static` body.
    let helpers: Vec<(&str, &'static str)> = helpers
        .iter()
        .map(|&(name, body)| (name, &*script(body).leak()))
        .collect();
    in_worker(&helpers, |vm| {
        let scripts: Vec<String> = scripts.iter().map(|source| script(source)).collect();
        run(vm, &scripts.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eval_string(vm, &script(last), expected);
    });
}

// ── The right side brings in or takes away the name ──────────

/// W8: the right side creates the name, and the assignment still throws.
#[test]
fn a_name_that_the_right_side_creates_stays_unresolvable() {
    check_after(
        &[],
        "(() => { try { m8 = (globalThis.m8 = 1, 2); return false } \
          catch (e) { return e instanceof ReferenceError && globalThis.m8 === 1 } })()",
    );
    let mut vm = Vm::new();
    assert_refused(&mut vm, "m8 = (globalThis.m8 = 1, 2)", "ReferenceError");
    assert_true(&mut vm, "m8 === 1");
}

/// The twin without the directive: the global object takes the value.
#[cfg(feature = "compat-webapi")]
#[test]
fn a_name_that_the_right_side_creates_is_written_without_the_directive() {
    script_evaluation::check_after(
        &["globalThis.r = (m8 = (globalThis.m8 = 1, 2));"],
        "r === 2 && globalThis.m8 === 2",
    );
}

/// W9: the right side deletes the name, also with the cache of the write
/// filled.
#[test]
fn a_name_that_the_right_side_deletes_is_not_written() {
    check_after(
        &["globalThis.g9 = 1"],
        "(() => { try { g9 = (delete globalThis.g9, 2); return false } \
          catch (e) { return e instanceof ReferenceError && !('g9' in globalThis) } })()",
    );
    check_after(
        &[
            "globalThis.g = 0; function f(v) { g = v() } f(() => 1); f(() => 1);",
            "globalThis.caught = null;
             try { f(() => { delete globalThis.g; return 2 }) } catch (e) { caught = e }",
        ],
        "caught instanceof ReferenceError && !('g' in globalThis)",
    );
}

/// The twin without the directive: the property is made again.
#[cfg(feature = "compat-webapi")]
#[test]
fn a_name_that_the_right_side_deletes_is_made_again_without_the_directive() {
    script_evaluation::check_after(
        &["globalThis.g9 = 1", "g9 = (delete globalThis.g9, 2)"],
        "Object.getOwnPropertyDescriptor(globalThis, 'g9').value === 2",
    );
    script_evaluation::check_after(
        &[
            "globalThis.g = 0; function f(v) { g = v() } f(() => 1); f(() => 1);",
            "f(() => { delete globalThis.g; return 2 })",
        ],
        "Object.getOwnPropertyDescriptor(globalThis, 'g').value === 2",
    );
}

/// The write goes to the property that the left side found, an accessor by
/// then.
#[test]
fn a_property_that_the_right_side_turns_into_an_accessor_gets_the_value() {
    for warm in ["", "f(() => 1); f(() => 1);"] {
        check_after(
            &[
                &format!("globalThis.a = 0; function f(v) {{ a = v() }} {warm}"),
                "globalThis.got = [];
                 f(() => {
                     Object.defineProperty(globalThis, 'a', {
                         configurable: true, get() { return 0 }, set(v) { got.push(v) } });
                     return 7;
                 });",
            ],
            "got.join() === '7'",
        );
    }
}

/// A name the left side did not find: no setter runs.
#[test]
fn an_accessor_that_the_right_side_creates_is_not_called() {
    for warm in [
        "",
        "globalThis.a = 0; f(() => 1); f(() => 1); delete globalThis.a;",
    ] {
        check_after(
            &[
                &format!("function f(v) {{ a = v() }} {warm}"),
                "globalThis.got = []; globalThis.caught = null;
                 try {
                     f(() => {
                         Object.defineProperty(globalThis, 'a', {
                             configurable: true, set(v) { got.push(v) } });
                         return 7;
                     });
                 } catch (e) { caught = e }",
            ],
            "caught instanceof ReferenceError && got.length === 0",
        );
    }
}

/// The twin without the directive: the setter gets the value.
#[cfg(feature = "compat-webapi")]
#[test]
fn an_accessor_that_the_right_side_creates_is_called_without_the_directive() {
    for warm in [
        "",
        "globalThis.a = 0; f(() => 1); f(() => 1); delete globalThis.a;",
    ] {
        script_evaluation::check_after(
            &[
                &format!("function f(v) {{ a = v() }} {warm}"),
                "globalThis.got = [];
                 f(() => {
                     Object.defineProperty(globalThis, 'a', {
                         configurable: true, set(v) { got.push(v) } });
                     return 7;
                 });",
            ],
            "got.join() === '7'",
        );
    }
}

/// A reference held by a suspended generator.
#[test]
fn a_generator_keeps_the_reference_across_a_yield() {
    check_after(
        &["globalThis.h = 0; function* gen() { h = yield 1 }
             const it = gen(); it.next(); delete globalThis.h;
             globalThis.caught = null;
             try { it.next(2) } catch (e) { caught = e }"],
        "caught instanceof ReferenceError && !('h' in globalThis)",
    );
}

/// The twin without the directive: the property is made again.
#[cfg(feature = "compat-webapi")]
#[test]
fn a_generator_makes_the_name_again_without_the_directive() {
    script_evaluation::check_after(
        &["globalThis.h = 0; function* gen() { h = yield 1 }
             const it = gen(); it.next(); delete globalThis.h; it.next(2);"],
        "globalThis.h === 2",
    );
}

// ── Compound, logical and update forms ───────────────────────

/// W10: an unresolvable name throws before the right side.
#[test]
fn a_compound_form_reads_before_the_right_side() {
    for op in ["+=", "??=", "||=", "&&="] {
        check_after(
            &[],
            &format!(
                "(() => {{ try {{ n10 {op} (globalThis.ran10 = 1); return false }} \
                  catch (e) {{ return e instanceof ReferenceError && !('ran10' in globalThis) }} \
                  }})()"
            ),
        );
    }
}

/// W10: a logical form leaves one value on both paths.
#[test]
fn a_logical_form_drops_its_reference() {
    check_after(
        &["globalThis.q10 = 1"],
        "[q10 ||= 2, 3].join() === '1,3' && [q10 &&= 5, 3].join() === '5,3' && q10 === 5 \
         && [q10 ??= 9, 3].join() === '5,3'",
    );
    check_after(
        &[
            "globalThis.q = 1; const f = () => { let out; for (let i = 0; i < 70000; i++) \
           { out = q ||= 2 } return out }",
        ],
        "f() === 1",
    );
}

/// A throw between the two ends of an assignment leaves no reference behind.
#[test]
fn a_throw_in_the_right_side_drops_the_reference() {
    check_after(
        &["globalThis.g = 0; function thrower() { throw 'no' }"],
        "[1, (() => { try { g = thrower() } catch (e) { return e } })(), 3].join() === '1,no,3' \
         && g === 0",
    );
}

#[test]
fn a_constant_and_an_uninitialized_name_throw_after_the_right_side() {
    check_after(
        &[
            "const c = 1; function f(v) { c = v() }
             globalThis.log = [];
             for (let i = 0; i < 2; i++) {
                 try { f(() => { log.push('ran'); return 2 }) } catch (e) { log.push(e.name) }
             }",
            "try { early = (log.push('ran'), 2) } catch (e) { log.push(e.name) }
             let early = 1;",
        ],
        "log.join() === 'ran,TypeError,ran,TypeError,ran,ReferenceError' && c === 1",
    );
    let mut vm = Vm::new();
    assert_refused(
        &mut vm,
        "early = (globalThis.ran = 1, 2); let early",
        "ReferenceError",
    );
    assert_true(&mut vm, "ran === 1");
}

/// L22: the reference has the global environment, whose SetMutableBinding
/// (§9.1.1.4.5) asks the declarative record when it writes. An unresolvable
/// reference stays one.
#[test]
fn a_lexical_name_that_the_right_side_declares_takes_the_write() {
    worker_reads(
        &[("q.js", "let q22 = 5")],
        &["globalThis.q22 = 1", "q22 = (importScripts('q.js'), 2)"],
        "[globalThis.q22, q22].join()",
        "1,2",
    );
    worker_check(
        &[("m.js", "let m22 = 5")],
        &["globalThis.caught = null;
           try { m22 = (importScripts('m.js'), 2) } catch (e) { caught = e }"],
        "caught instanceof ReferenceError && m22 === 5 && !('m22' in globalThis)",
    );
}

/// The twin of the second half: the unresolvable reference is written to the
/// global object, and the binding keeps its value.
#[cfg(feature = "compat-webapi")]
#[test]
fn a_lexical_name_that_the_right_side_declares_keeps_its_value_without_the_directive() {
    worker_reads_as(
        not_strict,
        &[("m.js", "let m22 = 5")],
        &["m22 = (importScripts('m.js'), 2)"],
        "[globalThis.m22, m22].join()",
        "2,5",
    );
}

/// The value comes from the property, read before the right side; the write
/// goes to the binding.
#[test]
fn a_lexical_name_that_appears_takes_a_compound_or_logical_write() {
    for (before, op, after) in [
        ("1", "+=", "3"),
        ("0", "||=", "2"),
        ("1", "&&=", "2"),
        ("null", "??=", "2"),
    ] {
        worker_reads(
            &[("x.js", "let x = 100")],
            &[
                &format!("globalThis.x = {before}"),
                &format!("x {op} (importScripts('x.js'), 2)"),
            ],
            "[String(globalThis.x), x].join()",
            &format!("{before},{after}"),
        );
    }
}

/// The conversion of the old value declares the name.
#[test]
fn a_lexical_name_that_a_conversion_declares_takes_the_update() {
    for (update, after) in [("u++", "2"), ("--u", "0"), ("u += 1", "2")] {
        worker_reads(
            &[("u.js", "let u = 5")],
            &[
                "globalThis.u = { valueOf() { importScripts('u.js'); return 1 } }",
                update,
            ],
            "[typeof globalThis.u, u].join()",
            &format!("object,{after}"),
        );
    }
}

/// An update whose conversion deletes the name.
#[test]
fn an_update_of_a_name_that_its_conversion_deletes_throws() {
    check_after(
        &[
            "globalThis.o11 = { valueOf() { delete globalThis.o11; return 1 } };
           globalThis.caught = null;
           try { o11++ } catch (e) { caught = e }",
        ],
        "caught instanceof ReferenceError && !('o11' in globalThis)",
    );
}

/// The write through a place whose caches are filled, while and after the name
/// is shadowed: the write whose right side declares the name and every later one
/// go to the binding.
#[test]
fn a_filled_cache_follows_the_shadowing() {
    worker_reads(
        &[("x.js", "let x = 5")],
        &[
            "globalThis.x = 0; function f(v) { x = v() } f(() => 1); f(() => 1);",
            "f(() => { importScripts('x.js'); return 3 });
             globalThis.first = [globalThis.x, x].join();
             f(() => 4); f(() => 4);",
        ],
        "[first, globalThis.x, x].join()",
        "1,3,1,4",
    );
}

/// The same place runs again, with the new binding, while the outer run holds
/// its reference to the global environment. The inner runs write the `let`; the
/// outer write comes after them and asks the declarative record too (§9.1.1.4.5
/// steps 1 and 2), so the `let` ends with 3 and the property keeps 1. A later
/// run writes the `let` too.
#[test]
fn the_outer_write_after_an_inner_run_of_the_place_takes_the_new_binding() {
    for (later, expected) in [("", "1,3"), ("f(() => 9)", "1,9")] {
        worker_reads(
            &[("x.js", "let x = 5")],
            &[
                "globalThis.x = 0; function f(v) { x = v() } f(() => 1); f(() => 1);",
                "f(() => { importScripts('x.js'); f(() => 7); f(() => 7); return 3 })",
                later,
            ],
            "[globalThis.x, x].join()",
            expected,
        );
    }
}

/// Two runs of the place hold a reference that they resolved before the name was
/// declared. The inner one writes after the declaration and must not cache the
/// property for the place, or the outer write would hit that cache.
#[test]
fn a_write_after_the_declaration_leaves_no_cache_of_the_property() {
    worker_reads(
        &[("x.js", "let x = 5")],
        &[
            "globalThis.x = 0; function f(v) { x = v() } f(() => 1); f(() => 1);",
            "f(() => { f(() => { importScripts('x.js'); return 7 }); return 3 })",
        ],
        "[globalThis.x, x].join()",
        "1,3",
    );
}

/// Places whose caches are filled, then another script declares the name:
/// their next runs write the `let`, and so do the ones after.
#[test]
fn a_filled_cache_does_not_write_the_property_of_a_shadowed_name() {
    let mut vm = Vm::new();
    run_strict(
        &mut vm,
        &[
            "globalThis.q = 0;
             function set(v) { q = v } function add() { q += 1 } function inc() { q++ }
             set(1); set(1); add(); add(); inc(); inc();",
            "let q = 10",
            "set(20); add(); inc();",
        ],
    );
    assert_eval_string(&mut vm, &strict("[globalThis.q, q].join()"), "5,22");
    run_strict(&mut vm, &["set(30); add(); inc();"]);
    assert_eval_string(&mut vm, &strict("[globalThis.q, q].join()"), "5,32");
}

/// The right side of each form, or the conversion of the old value for `++`,
/// brings in a binding of the name that takes no value: the error is that of the
/// binding (§9.1.1.1.5), and the property is not written.
fn a_new_binding_refuses_every_form(helper: &'static str, error: &str, binding: &str) {
    const LOAD: &str = "(() => { try { importScripts('x.js') } catch (e) {} })()";
    for (before, write, kept) in [
        ("1", format!("x = ({LOAD}, 2)"), "1"),
        ("1", format!("x += ({LOAD}, 2)"), "1"),
        ("0", format!("x ||= ({LOAD}, 2)"), "0"),
        (
            "{ valueOf() { try { importScripts('x.js') } catch (e) {} return 1 } }",
            "x++".to_string(),
            "object",
        ),
    ] {
        worker_reads(
            &[("x.js", helper)],
            &[
                &format!("globalThis.x = {before}"),
                &format!(
                    "globalThis.caught = 'nothing'; try {{ {write} }} catch (e) {{ caught = e.name }}"
                ),
            ],
            "[caught,
              typeof globalThis.x === 'object' ? 'object' : globalThis.x,
              (() => { try { return x } catch (e) { return e.name } })()].join()",
            &format!("{error},{kept},{binding}"),
        );
    }
}

#[test]
fn a_constant_that_appears_refuses_the_write() {
    a_new_binding_refuses_every_form("const x = 100", "TypeError", "100");
}

#[test]
fn an_uninitialized_binding_that_appears_refuses_the_write() {
    a_new_binding_refuses_every_form("throw 0; let x", "ReferenceError", "ReferenceError");
}

// ── `var` and patterns ───────────────────────────────────────

/// S24.
#[test]
fn a_pattern_consumes_the_reference_it_holds() {
    check_after(
        &["globalThis.seen24 = 0; var { a: r24 = (seen24 = 1) } = {}; var [t24 = 2] = [];"],
        "[r24, t24, seen24].join() === '1,2,1'",
    );
    check_after(
        &[
            "var out = []; for (let i = 0; i < 3; i++) { var { p = i * 2 } = {}; \
           var [q, ...r] = [i, i]; var { s, ...t } = { s: i, u: i }; \
           out.push(p, q, r[0], s, t.u) }",
        ],
        "out.join() === '0,0,0,0,0,2,1,1,1,1,4,2,2,2,2'",
    );
    check_after(
        &["var out = []; for (var [a] of [[1], [2]]) out.push(a); \
           for (var { b = 3 } in { k: 0 }) out.push(b); \
           for (var [c, d = c] = [4]; d; d = 0) out.push(c, d);"],
        "out.join() === '1,2,3,4,4'",
    );
}

/// L22 for `var` and assignment patterns: every name is resolved before its value is read and before
/// its default runs, and the write asks the declarative record again.
#[test]
fn a_lexical_name_that_appears_takes_a_var_or_pattern_write() {
    const LOAD: &str = "(importScripts('v.js'), 2)";
    let load_in_getter = "{ get k() { importScripts('v.js'); return 2 } }";
    let load_in_iterator = "{ [Symbol.iterator]() { return { next() { \
         importScripts('v.js'); return { value: 2, done: false } }, \
         return() { return {} } } } }";
    for declaration in [
        format!("var v = {LOAD}"),
        format!("for (var v = {LOAD}; false;) ;"),
        format!("var {{ a: v = {LOAD} }} = {{}}"),
        format!("var {{ v = {LOAD} }} = {{}}"),
        format!("var {{ ['a']: v = {LOAD} }} = {{}}"),
        format!("var [v = {LOAD}] = []"),
        format!("var {{ k: v }} = {load_in_getter}"),
        format!("var [v] = {load_in_iterator}"),
        format!("({{ a: v = {LOAD} }} = {{}})"),
        format!("({{ v = {LOAD} }} = {{}})"),
        format!("({{ ['a']: v = {LOAD} }} = {{}})"),
        format!("[v = {LOAD}] = []"),
        format!("[[v = {LOAD}]] = [[]]"),
        format!("({{ k: v }} = {load_in_getter})"),
        format!("[v] = {load_in_iterator}"),
        format!("for ([v = {LOAD}] of [[]]) ;"),
    ] {
        worker_reads(
            &[("v.js", "let v = 5")],
            &["globalThis.v = 1", &declaration],
            "[globalThis.v, v].join()",
            "1,2",
        );
    }
}

#[test]
fn a_lexical_name_that_appears_takes_a_rest_element() {
    let load_in_getter = "{ get k() { importScripts('v.js'); return 2 } }";
    let load_in_iterator = "{ [Symbol.iterator]() { let done = false; return { next() { \
         if (!done) importScripts('v.js'); const last = done; done = true; \
         return { value: 2, done: last } } } } }";
    for (declaration, read) in [
        (format!("var {{ ...v }} = {load_in_getter}"), "v.k"),
        (format!("var [...v] = {load_in_iterator}"), "v.join()"),
        (format!("({{ ...v }} = {load_in_getter})"), "v.k"),
        (format!("[...v] = {load_in_iterator}"), "v.join()"),
    ] {
        worker_reads(
            &[("v.js", "let v = 5")],
            &["globalThis.v = 1", &declaration],
            &format!("[globalThis.v, {read}].join()"),
            "1,2",
        );
    }
}

/// The key of a property and the initializer of the whole pattern run before
/// any name is resolved.
#[test]
fn what_runs_before_a_name_is_resolved_is_seen_by_it() {
    for declaration in [
        "var { [(importScripts('v.js'), 'a')]: v } = { a: 2 }",
        "var { a: v } = (importScripts('v.js'), { a: 2 })",
        "var [v] = (importScripts('v.js'), [2])",
        "({ [(importScripts('v.js'), 'a')]: v } = { a: 2 })",
        "({ a: v } = (importScripts('v.js'), { a: 2 }))",
        "[v] = (importScripts('v.js'), [2])",
    ] {
        worker_check(
            &[("v.js", "let v = 5")],
            &["globalThis.v = 1", declaration],
            "globalThis.v === 1 && v === 2",
        );
    }
}

// ── What is emitted ──────────────────────────────────────────

/// The pc and the name of each op of the listing, nested functions included.
fn ops(source: &str) -> Vec<(u32, String)> {
    disassemble_script(&compile_script(&strict(source), CompileOptions::not_installed()).unwrap())
        .lines()
        .filter_map(|line| {
            let (pc, rest) = line.trim().split_once(": ")?;
            let name = rest.split(' ').next()?;
            Some((pc.parse().ok()?, name.to_string()))
        })
        .collect()
}

fn count(source: &str, name: &str) -> usize {
    ops(source).iter().filter(|(_, op)| op == name).count()
}

#[test]
fn a_global_assignment_resolves_before_its_value() {
    for source in [
        "x = 1",
        "x += 1",
        "x ||= 1",
        "var x = 1",
        "var { x = 1 } = o",
        "({ x = 1 } = o)",
        "[x = 1] = o",
    ] {
        let names: Vec<String> = ops(source).into_iter().map(|(_, op)| op).collect();
        let at = |name: &str| names.iter().position(|op| op == name);
        let (resolve, value) = (at("ResolveGlobal"), at("PushI8"));
        assert!(resolve.is_some() && resolve < value, "{source}: {names:?}");
        assert_eq!(count(source, "SetGlobalRef"), 1, "{source}: {names:?}");
        assert_eq!(count(source, "SetGlobal"), 0, "{source}: {names:?}");
    }
}

/// W12 and what else has no reference.
#[test]
fn other_stores_hold_no_reference() {
    for source in [
        "function f() { let l = 1; l = 2; l += 3; l ||= 4; var [m = 5] = []; m = 6 }",
        "function f() { let l = 1; return () => { l = 2; l &&= 3 } }",
        "let a = 1; const b = 2; class C {}",
        "let [a = 1] = []; const { b } = {}",
        "for (x of []) {}",
        "for (var x of []) {}",
        "for (var x in {}) {}",
        "var x; x++",
    ] {
        assert_eq!(count(source, "ResolveGlobal"), 0, "{source}");
        assert_eq!(count(source, "SetGlobalRef"), 0, "{source}");
    }
}

/// The ops are on the line of the left side, not on the last line of the right.
#[test]
fn the_reference_ops_have_the_line_of_the_name() {
    for source in [
        "0;\nx\n=\n1;",
        "0;\nvar x\n=\n1;",
        "0;\nvar [x\n=\n1] = [];",
        "0;\n[x\n=\n1] = [];",
    ] {
        let script = compile_script(&strict(source), CompileOptions::not_installed()).unwrap();
        let found: Vec<u32> = ops(source)
            .into_iter()
            .filter(|(_, op)| op == "ResolveGlobal" || op == "SetGlobalRef")
            .map(|(pc, _)| {
                let span = script.top_level.source_map.lookup(pc).expect("a span");
                script.location(span.start).line
            })
            .collect();
        assert_eq!(found, [2, 2], "{source}");
    }
}
