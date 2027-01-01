//! ScriptEvaluation (ECMA-262 §16.1.6) and GlobalDeclarationInstantiation
//! (§16.1.7): what a script's top-level `var` and function declarations leave
//! on the global object, for the scripts after it too, and which declarations
//! are refused before anything is created.  Also `++` / `--` of a global name
//! (§13.4), which those declarations now are.

use super::super::Vm;
use super::{
    arm_gc_at_alloc, armed_gc_fired, assert_eval_bool, assert_eval_number, assert_eval_string,
    evaluate_module,
};
use crate::bytecode::disasm::{disassemble_module, disassemble_script};
use crate::vm::CompileOptions;

/// The attributes of an own property of the global object: `WEC`, `-` for a
/// false one, `a` for an accessor.
const ATTRS: &str = "globalThis.attrs = (name) => {
    const d = Object.getOwnPropertyDescriptor(globalThis, name);
    if (d === undefined) return 'absent';
    return ('value' in d ? (d.writable ? 'W' : '-') : 'a')
        + (d.enumerable ? 'E' : '-') + (d.configurable ? 'C' : '-');
};";

/// Run each of `scripts` as a script of its own; none may throw.
pub(super) fn run(vm: &mut Vm, scripts: &[&str]) {
    for script in scripts {
        if let Err(error) = vm.eval(script) {
            let text = vm.inner.exception_text(&error);
            panic!("{text}\n  script: {script}");
        }
    }
}

/// Run `scripts` on a new VM, then check that `last`, one more script, is true.
pub(super) fn check_after(scripts: &[&str], last: &str) {
    let mut vm = Vm::new();
    run(&mut vm, scripts);
    assert_true(&mut vm, last);
}

pub(super) fn assert_true(vm: &mut Vm, source: &str) {
    assert_eval_string(vm, &format!("String({source})"), "true");
}

/// `source` ends with an error whose text starts with `name`.
pub(super) fn assert_refused(vm: &mut Vm, source: &str, name: &str) -> String {
    let error = match vm.eval(source) {
        Ok(value) => panic!("completed with {value:?}: {source}"),
        Err(error) => error,
    };
    let text = vm.inner.exception_text(&error);
    assert!(text.starts_with(name), "{text}\n  script: {source}");
    text
}

// ── What a declaration leaves ─────────────────────────────

/// S1, S3.
#[test]
fn var_and_function_outlive_their_script() {
    check_after(&["var ready = true"], "typeof ready === 'boolean' && ready");
    check_after(&["function f() { return 1 }"], "f() === 1");
    check_after(
        &["async function a() {} function* g() { yield 4 } async function* h() {}"],
        "a() instanceof Promise && g().next().value === 4 && typeof h === 'function'",
    );
}

/// `var` names come from every statement of the script, not from the
/// functions and lexical scopes in it.
#[test]
fn nested_var_declarations_are_global() {
    check_after(
        &["for (var i = 0; i < 3; i++) {} if (false) { var never = 1 }
           try { throw 1 } catch (e) { var caught = e } for (var k of ['x']) {}"],
        "i === 3 && 'never' in globalThis && never === undefined && caught === 1 && k === 'x'",
    );
    check_after(
        &["var { a: d, ...rest } = { a: 1, b: 2 }, [e = 3] = [];"],
        "d === 1 && rest.b === 2 && e === 3",
    );
    check_after(
        &["{ function inBlock() {} } (function () { var inFunction })(); class C { static { var inStatic } }"],
        "['inBlock', 'inFunction', 'inStatic'].every((n) => !(n in globalThis))",
    );
}

/// S4: CreateGlobalVarBinding and CreateGlobalFunctionBinding make
/// { W, E, ¬C } properties (§9.1.1.4.16 steps 5.a and 5.b, §9.1.1.4.17 step 4.a).
#[test]
fn declared_names_are_writable_enumerable_and_permanent() {
    check_after(
        &[ATTRS, "var v; function g() {}"],
        "attrs('v') === 'WE-' && attrs('g') === 'WE-' && v === undefined",
    );
}

/// S5: a `var` of a name that is there changes nothing.
#[test]
fn var_keeps_an_existing_property() {
    check_after(&["var keep = 1", "var keep;"], "keep === 1");
    check_after(
        &[ATTRS, "globalThis.plain = 1", "var plain"],
        "plain === 1 && attrs('plain') === 'WEC'",
    );
    // S8, second half.
    check_after(&["var parseInt"], "typeof parseInt === 'function'");
}

/// CreateGlobalFunctionBinding replaces what is there.
#[test]
fn function_replaces_an_existing_property() {
    check_after(
        &[ATTRS, "globalThis.p = 1", "function p() { return 2 }"],
        "p() === 2 && attrs('p') === 'WE-'",
    );
    check_after(
        &[ATTRS, "var q = 1", "function q() { return 3 }"],
        "q() === 3 && attrs('q') === 'WE-'",
    );
    check_after(
        &[
            ATTRS,
            "Object.defineProperty(globalThis, 'x', { get() { return 1 }, configurable: true })",
            "function x() { return 4 }",
        ],
        "x() === 4 && attrs('x') === 'WE-'",
    );
}

/// The functions of all scripts read and write the same binding.
#[test]
fn functions_share_the_global_binding() {
    check_after(
        &[
            "var n = 1; function inc() { n++; n += 10; return () => n }",
            "n = 5",
        ],
        "inc()() === 16 && n === 16",
    );
    // A read that has run before sees the new function.
    check_after(
        &[
            "function f() { return 1 } function read() { return f() }",
            "read(); read();",
            "function f() { return 2 }",
        ],
        "read() === 2",
    );
    // A top-level lexical binding is still captured.
    check_after(
        &["let c = 1; function count() { return ++c }"],
        "count() === 2 && count() === 3 && !('c' in globalThis)",
    );
}

// ── Order ─────────────────────────────────────────────────

/// S9: step 16 before step 17.
#[test]
fn functions_are_created_before_vars() {
    let keys = "Object.keys(globalThis).filter((k) => ['a', 'b', 'c'].includes(k)).join()";
    let mut vm = Vm::new();
    assert_eval_string(&mut vm, &format!("var a; function b() {{}} {keys}"), "b,a");
    // Step 8 keeps the place of a name's last declaration.
    let mut vm = Vm::new();
    assert_eval_string(
        &mut vm,
        &format!("function a() {{}} function b() {{}} var c; function a() {{}} {keys}"),
        "b,a,c",
    );
}

/// S9b: a collection while the closures are only on the stack.
#[test]
fn function_objects_survive_a_collection_before_they_are_bound() {
    for k in 1..=6 {
        let mut vm = Vm::new();
        arm_gc_at_alloc(&mut vm, k);
        run(
            &mut vm,
            &["function a() { return 1 } function b() { return 2 } function c() { return 3 }"],
        );
        assert!(armed_gc_fired(&vm, k), "no collection at allocation {k}");
        run(&mut vm, &["for (let i = 0; i < 50; i++) ({ i })"]);
        assert_eval_string(&mut vm, "[a(), b(), c()].join()", "1,2,3");
    }
}

/// S10, S19: of several functions with one name the last is kept.
#[test]
fn the_last_duplicate_function_wins() {
    let twice = "function d() { return 1 } function d() { return 2 }";
    check_after(
        &[&format!("{twice} if (d() !== 2) throw 'same script'")],
        "d() === 2",
    );
    for source in [
        format!("(function () {{ {twice} return d() }})()"),
        format!("(() => {{ return d(); {twice} }})()"),
        format!("class C {{ static {{ {twice} this.n = d() }} }} C.n"),
    ] {
        assert_eval_number(&mut Vm::new(), &source, 2.0);
    }
    assert_refused(&mut Vm::new(), &format!("{{ {twice} }}"), "CompileError");
}

/// S11: the function is created first, then the `var` statement assigns.
#[test]
fn var_initializer_runs_after_the_function_is_bound() {
    check_after(
        &["if (typeof e !== 'function') throw 'before'; var e = 1; function e() {}"],
        "e === 1",
    );
}

/// S24: one value for each name of a pattern, and nothing left over.
#[test]
fn pattern_names_are_stored_once() {
    assert_eval_string(
        &mut Vm::new(),
        "globalThis.seen = 0; var { a: r = (seen = 1) } = {}; var [t = 2] = []; [r, t, seen].join()",
        "1,2,1",
    );
}

// ── Refused declarations ──────────────────────────────────

/// S6, S7: step 8.a.iv, before anything is created.
#[test]
fn a_function_over_a_fixed_property_is_refused() {
    let mut vm = Vm::new();
    run(
        &mut vm,
        &["Object.defineProperty(globalThis, 'nf',
            { value: 1, writable: false, enumerable: false, configurable: false })"],
    );
    let text = assert_refused(
        &mut vm,
        "globalThis.ran = 1; var before = 1; function ok() {} function nf() {}",
        "TypeError",
    );
    assert!(text.contains("nf"), "{text}");
    assert_true(
        &mut vm,
        "nf === 1 && ['ran', 'before', 'ok'].every((n) => !(n in globalThis))",
    );

    let mut vm = Vm::new();
    assert_refused(&mut vm, "function undefined() {}", "TypeError");
    assert_true(&mut vm, "undefined === void 0");
}

/// S21: a lexical name of a block that a `var` in it passes is an early error
/// (§14.2.1, §14.12.1, §14.7.4.1, §14.7.5.1), in either order.
#[test]
fn var_through_a_lexical_binding_is_a_syntax_error() {
    for source in [
        "{ let x; var x; }",
        "{ var x; let x; }",
        "{ var x; const x = 1; }",
        "{ var x; class x {} }",
        "{ function x() {} var x }",
        "{ var x; function x() {} }",
        "{ let x; { var x } }",
        "{ { var x } let x; }",
        "switch (1) { case 1: let x; var x }",
        "for (let x;;) { var x }",
        "for (let x of []) { var x }",
        "for (const x in {}) { var x }",
        "try { let x; var x } catch {}",
        "try {} catch { let x; var x }",
        "try {} catch { var x; let x }",
        "try {} catch ([x]) { var x }",
        "try {} finally { let x; var x }",
        "(function () { { let x; var x } });",
        "{ let x; for (var x of []) {} }",
    ] {
        let mut vm = Vm::new();
        let script = format!("globalThis.ran = 1; {source}");
        assert_refused(&mut vm, &script, "CompileError");
        assert_true(&mut vm, "!('ran' in globalThis) && !('x' in globalThis)");
    }
    for source in [
        "{ let x } var x;",
        "var x; { let x }",
        "{ var x } { let x }",
        "{ let x; (function () { var x }) }",
        "{ let x; class C { static { var x } } }",
        "for (var x;;) { let x; break }",
        "try {} catch (x) { var x }",
    ] {
        run(&mut Vm::new(), &[source]);
    }
}

// ── The scripts that declare nothing on the global object ─

/// S14b: a module's functions are not global.
#[test]
fn only_a_script_root_instantiates_globals() {
    const OP: &str = "GlobalDeclarationInstantiation";
    let source = "export function m() {} var v; { function b() {} }";
    let module = crate::compiler::compile_module(source).expect("compiles");
    assert!(!disassemble_module(&module).contains(OP));
    let mut vm = Vm::new();
    evaluate_module(&mut vm, source).unwrap();
    let found = "['m', 'v', 'b'].some(name => name in globalThis)";
    assert_eval_bool(&mut vm, found, false);

    let script = crate::compiler::compile_script(
        "function m() { function n() {} { function o() {} } }",
        CompileOptions::not_installed(),
    )
    .expect("compiles");
    assert_eq!(disassemble_script(&script).matches(OP).count(), 1);
}

/// S16: `let` outlives its script too, but not as a property
/// (`tests_global_lexical.rs`).
#[test]
fn top_level_let_is_no_property() {
    check_after(
        &["let x = 1"],
        "typeof x === 'number' && !('x' in globalThis)",
    );
}

/// S23: many names over many scripts, in one dictionary.
#[test]
fn seventy_thousand_vars_make_no_shapes() {
    use std::fmt::Write as _;
    let mut vm = Vm::new();
    let shapes = vm.inner.shapes.len();
    let mut read = String::from("let sum = 0;");
    for script in 0..70 {
        let mut declare = String::new();
        for name in 0..1000 {
            write!(declare, "var v{script}_{name} = {name};").unwrap();
            write!(read, "sum += v{script}_{name};").unwrap();
        }
        vm.eval(&declare).unwrap();
    }
    assert_eq!(vm.inner.shapes.len(), shapes);
    read.push_str("sum");
    assert_eval_string(&mut vm, &format!("{read}.toString()"), "34965000");
}

// ── `++` and `--` of a global name ────────────────────────

/// W11, S25: §13.4.2.1 converts with ToNumeric, and the postfix result is the
/// converted old value.
#[test]
fn update_of_a_global_converts_to_a_numeric() {
    check_after(
        &["globalThis.s = '5'; globalThis.old = s++;"],
        "old === 5 && s === 6 && --s === 5 && s-- === 5 && ++s === 5",
    );
    check_after(&["var s = '5'; s++;"], "s === 6");
    check_after(
        &["var b = 1n; globalThis.old = b++;"],
        "old === 1n && b === 2n && --b === 1n",
    );
    check_after(&["var u; u++;"], "Number.isNaN(u)");
    check_after(
        &["var log = ''; var o = { valueOf() { log += 'v'; return 7 } }; globalThis.old = o--;"],
        "log === 'v' && old === 7 && o === 6",
    );
    // In a function, and as a loop's update.
    check_after(
        &["var n = '1'; function f() { return [n++, ++n].join() } for (var i = '0'; i < 3; i++) {}"],
        "f() === '1,3' && i === 3",
    );
}

/// The reads and the write are those of any global name.
#[test]
fn update_of_a_global_reads_and_writes_the_binding() {
    let mut vm = Vm::new();
    run(
        &mut vm,
        &["globalThis.o = { valueOf() { delete globalThis.o; return 1 } }"],
    );
    assert_refused(&mut vm, "o++", "ReferenceError");
    assert_true(&mut vm, "!('o' in globalThis)");
    assert_refused(&mut vm, "nowhere++", "ReferenceError");
    assert_refused(&mut vm, "NaN++", "TypeError");
    assert_refused(&mut vm, "var y = Symbol(); y++", "TypeError");
    check_after(
        &["globalThis.log = [];
           Object.defineProperty(globalThis, 'acc', {
               get() { log.push('get'); return '8' }, set(v) { log.push(v) } });
           log.push(acc++);"],
        "log.join() === 'get,9,8'",
    );
}

/// W12: the other forms are as they were.
#[test]
fn update_of_a_local_stays_a_local_op() {
    check_after(
        &["function f() { let l = '5'; l++; return l }"],
        "f() === 6",
    );
    let script = crate::compiler::compile_script(
        "function f() { let l = 5; l++; --l }",
        CompileOptions::not_installed(),
    )
    .unwrap();
    let text = disassemble_script(&script);
    assert!(text.contains("IncLocal") && text.contains("DecLocal"));
    assert!(!text.contains("IncGlobal") && !text.contains("DecGlobal"));
}

#[cfg(feature = "engine")]
mod scopes {
    use super::super::super::test_helpers::with_page;
    use super::super::super::value::JsValue;
    use super::super::tests_worker::{with_worker_vm, WORKER_URL};
    use super::{assert_refused, assert_true, run, ATTRS};

    /// S2, S12.
    #[test]
    fn declared_names_are_properties_of_the_window() {
        with_page(|vm| {
            run(vm, &["var ready = 5; function f() {}"]);
            assert_true(
                vm,
                "window.ready === 5 && globalThis.ready === 5 && window.f === f",
            );
            assert_true(vm, "this === window && (() => this)() === globalThis");
        });
    }

    /// S17: the Window's `[LegacyUnforgeable]` names cannot become functions.
    #[test]
    fn a_function_named_as_an_unforgeable_attribute_is_refused() {
        with_page(|vm| {
            for name in ["document", "window", "location", "top"] {
                assert_refused(
                    vm,
                    &format!("globalThis.ran = 1; function {name}() {{}}"),
                    "TypeError",
                );
                assert_true(vm, "!('ran' in globalThis)");
            }
            assert_true(
                vm,
                "document.nodeType === 9 && window === globalThis && top === window \
                 && typeof location === 'object'",
            );
        });
    }

    /// S18: a `var` of a Window attribute leaves the accessor, and its
    /// initializer calls the setter.
    #[test]
    fn var_of_a_window_attribute_goes_through_its_setter() {
        with_page(|vm| {
            run(vm, &[ATTRS, "var name = 1"]);
            assert_true(
                vm,
                "name === '1' && window.name === '1' && attrs('name') === 'aEC'",
            );
            run(
                vm,
                &[
                    "globalThis.fired = 0; var onload = function () { fired += 1 }",
                    "window.dispatchEvent(new Event('load'))",
                ],
            );
            assert_true(vm, "fired === 1 && attrs('onload') === 'aEC'");
            run(vm, &["globalThis.place = location", "var location"]);
            assert_true(vm, "location === place && window.location === place");
        });
    }

    /// CreateGlobalFunctionBinding redefines a configurable accessor
    /// (§9.1.1.4.17 step 4), so the setter does not run.
    #[test]
    fn a_function_named_as_a_handler_attribute_replaces_it() {
        with_page(|vm| {
            run(vm, &[ATTRS, "function onload() {}"]);
            assert_true(
                vm,
                "typeof onload === 'function' && attrs('onload') === 'WE-'",
            );
        });
    }

    #[test]
    fn var_location_with_an_initializer_navigates() {
        with_page(|vm| {
            vm.inner
                .navigation
                .set_current_url(Some(url::Url::parse("https://example.com/page").unwrap()));
            run(
                vm,
                &[
                    "globalThis.place = location;
                   globalThis.describe = () => {
                       const d = Object.getOwnPropertyDescriptor(globalThis, 'location');
                       return [d.get, d.set, d.enumerable, d.configurable, Object.keys(d).length];
                   };
                   globalThis.before = describe();",
                    "var location = '/a'",
                ],
            );
            let request = vm.inner.navigation.pending_navigation.take();
            assert_eq!(request.expect("a navigation").url, "https://example.com/a");
            assert_true(
                vm,
                "location === place && describe().every((v, i) => v === before[i])",
            );
            assert!(vm.inner.navigation.pending_navigation.is_none());
        });
    }

    /// `top` has no setter: Set (ECMA-262 §7.3.4) throws, as core runs all code
    /// with the strict instructions.
    #[test]
    fn var_top_with_an_initializer_throws() {
        with_page(|vm| {
            run(vm, &["var top"]);
            assert_true(vm, "top === window");
            run(
                vm,
                &["globalThis.caught = 'nothing';
                   try { var top = 10 } catch (e) { caught = e.name + ': ' + e.message }"],
            );
            assert_true(
                vm,
                "caught.startsWith('TypeError: ') && caught.includes('top')",
            );
            assert_true(vm, "top === window");
        });
    }

    /// Every name a page can use for a `var`: the identifiers among the own
    /// names of the global object and those of its prototype chain. Each one is
    /// declared on a page of its own.
    #[test]
    fn var_of_every_window_name_with_an_initializer() {
        let mut names = String::new();
        with_page(|vm| {
            let value = vm.eval(
                "let names = new Set(), object = globalThis;
                 while (object !== null) {
                     for (const name of Object.getOwnPropertyNames(object)) names.add(name);
                     object = Object.getPrototypeOf(object);
                 }
                 [...names].join()",
            );
            let Ok(JsValue::String(id)) = value else {
                panic!("{value:?}")
            };
            names = vm.inner.strings.get_utf8(id);
        });
        let is_identifier = |name: &&str| {
            name.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
                && !name.starts_with(|c: char| c.is_ascii_digit())
        };
        // Only test builds install the probes (`__a1LegacyProbe` is plain data).
        let probes = ["__a1LegacyAccessorProbe", "__a1LegacyHandlerProbe"];
        let names: Vec<&str> = names
            .split(',')
            .filter(|name| is_identifier(name) && !probes.contains(name))
            .collect();
        assert!(names.len() > 300, "{}", names.len());

        let (mut throws, mut keeps) = (Vec::new(), Vec::new());
        for name in names {
            with_page(|vm| {
                let url = url::Url::parse("https://example.com/page").unwrap();
                vm.inner.navigation.set_current_url(Some(url));
                if vm.eval(&format!("var {name} = 10")).is_err() {
                    throws.push(name);
                } else if !matches!(vm.eval(name), Ok(JsValue::Number(10.0))) {
                    keeps.push(name);
                }
            });
        }
        throws.sort_unstable();
        // `document`, `top` and `window` are accessors without a setter. `crypto`
        // and `customElements` are readonly attributes without [Replaceable] in
        // the IDL, and in this VM read-only data properties until
        // `#11-webidl-global-interface-members-own`. `Infinity`, `NaN` and
        // `undefined` are read-only values (ECMA-262 §19.1). Another name here is
        // a page that stops working: a question for the PM, not an edit of this
        // list.
        assert_eq!(
            throws,
            [
                "Infinity",
                "NaN",
                "crypto",
                "customElements",
                "document",
                "top",
                "undefined",
                "window"
            ]
        );
        // Setters that convert: `location` navigates, `name` and `status` make a
        // string, an event handler attribute takes 10 as null.
        keeps.retain(|name| !name.starts_with("on"));
        keeps.sort_unstable();
        let mut converting = vec!["location", "name"];
        if cfg!(feature = "compat-webapi") {
            converting.push("status");
        }
        assert_eq!(keeps, converting);
    }

    /// Readonly attributes of that list keep their value without an initializer;
    /// with one, the message names the attribute. `top` is an accessor without a
    /// setter here, `crypto` and `customElements` are read-only data properties.
    #[test]
    fn var_of_a_readonly_attribute() {
        with_page(|vm| {
            for name in ["crypto", "customElements", "top"] {
                run(
                    vm,
                    &[
                        &format!("globalThis.before = {name}"),
                        &format!("var {name};"),
                    ],
                );
                let kept = format!("typeof {name} === 'object' && {name} === before");
                assert_true(vm, &kept);
                let text = assert_refused(vm, &format!("var {name} = 10"), "TypeError");
                assert!(text.contains(name), "{text}");
                assert_true(vm, &kept);
            }
        });
    }

    #[test]
    fn var_document_alone_does_nothing() {
        with_page(|vm| {
            run(vm, &["globalThis.doc = document", "var document"]);
            assert_true(vm, "document === doc && document.nodeType === 9");
        });
    }

    /// S22: the text of a handler attribute is one function body, never part
    /// of a script.
    #[test]
    fn a_handler_body_declares_nothing_global() {
        with_page(|vm| {
            for (keyword, name) in [("var", "trappedVar"), ("let", "trappedLet")] {
                run(
                    vm,
                    &[&format!(
                        "el.setAttribute('onclick', '}}); {keyword} {name} = 1; (function(){{')"
                    )],
                );
                assert_true(
                    vm,
                    &format!("el.onclick === null && !('{name}' in globalThis)"),
                );
                run(vm, &[&format!("{keyword} {name} = 2")]);
            }
            for body in [
                "return false",
                "// end comment",
                "if (event) { this.hit = 1 }",
            ] {
                run(vm, &[&format!("el.setAttribute('onclick', '{body}')")]);
                assert_true(vm, "typeof el.onclick === 'function'");
            }
            run(vm, &["el.dispatchEvent(new Event('click'))"]);
            assert_true(vm, "el.hit === 1");
        });
    }

    /// S6b, S8: on a non-extensible global object the function check passes for
    /// an existing name, the `var` check (step 10.a.i.1) fails for a new one,
    /// and the function is not created either.
    #[test]
    fn a_new_var_on_a_sealed_worker_global_is_refused() {
        with_worker_vm("", WORKER_URL, true, |vm| {
            run(
                vm,
                &[
                    ATTRS,
                    "globalThis.f = 1",
                    "Object.preventExtensions(globalThis)",
                ],
            );
            assert_refused(vm, "function f() {} var n", "TypeError");
            assert_true(
                vm,
                "f === 1 && attrs('f') === 'WEC' && !('n' in globalThis)",
            );
            let text = assert_refused(vm, "var z", "TypeError");
            assert!(text.contains('z'), "{text}");
            assert_refused(vm, "function z() {}", "TypeError");
            run(vm, &["function f() { return 2 } var attrs"]);
            assert_true(vm, "f() === 2 && attrs('f') === 'WE-'");
        });
    }

    /// S18, the worker's own handler attribute.
    #[test]
    fn var_onmessage_registers_a_worker_handler() {
        with_worker_vm("", WORKER_URL, true, |vm| {
            run(
                vm,
                &["var got = null; var onmessage = (e) => { got = e.data }"],
            );
            vm.inner.dispatch_worker_message("\"hello\"", "");
            assert_true(vm, "got === 'hello'");
        });
    }
}
