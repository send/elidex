//! Top-level `let`, `const` and `class` of a script (ECMA-262 §16.1.7
//! GlobalDeclarationInstantiation, steps 3, 4 and 15): bindings of the
//! declarative record of the global environment (§9.1.1.4), which every script
//! after them sees and which are no properties of the global object.

use super::super::Vm;
use super::tests_script_evaluation::{assert_refused, assert_true, check_after, run};

/// A script that must be refused with a SyntaxError.
fn refused(vm: &mut Vm, source: &str) -> String {
    assert_refused(vm, source, "SyntaxError")
}

// ── What a declaration leaves ─────────────────────────────

/// L1, L12, L17.
#[test]
fn lexical_names_outlive_their_script_and_are_no_properties() {
    check_after(
        &["let x = 1"],
        "typeof x === 'number' && x === 1 && globalThis.x === undefined && !('x' in globalThis)",
    );
    check_after(
        &["class K { m() { return K } }"],
        "typeof K === 'function' && new K().m() === K && !('K' in globalThis)",
    );
    check_after(
        &["let [a, b] = [1, 2], { c, ...rest } = { c: 3, d: 4 }; const [e = 5] = [];"],
        "a + b === 3 && c === 3 && rest.d === 4 && e === 5",
    );
    check_after(&["let nothing;"], "nothing === undefined");
}

/// L14, L16: a function finds the binding by its name when it runs.
#[test]
fn functions_see_the_binding_that_is_there_when_they_run() {
    check_after(
        &["let n = 1; function get() { return n }", "n = 5;"],
        "get() === 5",
    );
    check_after(
        &[
            "function later() { return [typeof x, x].join() }",
            "let x = 9",
        ],
        "later() === 'number,9'",
    );
    check_after(
        &["let n = 1; const up = () => n++, down = () => --n; up(); up(); down();"],
        "n === 2 && up() === 2 && n === 3 && --n === 2 && (n += 5) === 7 && (n &&= 0) === 0",
    );
}

/// L5: §9.1.1.4.1 asks the declarative record first; the property stays.
#[test]
fn a_lexical_name_shadows_a_property() {
    check_after(
        &["globalThis.p = 1", "let p = 2; p += 1"],
        "p === 3 && globalThis.p === 1 && typeof p === 'number'",
    );
    check_after(
        &["Object.getPrototypeOf(globalThis).q = 1", "const q = 'own'"],
        "q === 'own' && globalThis.q === 1",
    );
}

/// L11: a name that nothing declares.
#[test]
fn typeof_an_undeclared_name() {
    check_after(&["let x"], "typeof notDeclaredAnywhere === 'undefined'");
}

// ── What is refused ───────────────────────────────────────

/// L2: step 3.a.
#[test]
fn a_lexical_name_is_declared_once() {
    for again in ["let r = 2", "const r = 2", "class r {}", "let [r] = [2]"] {
        let mut vm = Vm::new();
        run(&mut vm, &["let r = 1"]);
        let text = refused(&mut vm, again);
        assert!(text.contains('r'), "{text}");
        assert_true(&mut vm, "r === 1");
    }
}

/// L3: step 3.d, a declared property is not configurable.
#[test]
fn a_lexical_name_cannot_repeat_a_var_or_a_function() {
    let mut vm = Vm::new();
    run(&mut vm, &["var v = 1; function f() { return 2 }"]);
    for script in ["let v", "const f = 0", "class v {}"] {
        refused(&mut vm, script);
    }
    assert_true(&mut vm, "v === 1 && f() === 2");
}

/// L4: step 4.a.
#[test]
fn a_var_or_a_function_cannot_repeat_a_lexical_name() {
    let mut vm = Vm::new();
    run(&mut vm, &["let v = 1; const c = 2; class K {}"]);
    for script in [
        "var v",
        "function v() {}",
        "{ var c = 3 }",
        "for (var K of []) {}",
    ] {
        refused(&mut vm, script);
    }
    assert_true(
        &mut vm,
        "v === 1 && c === 2 && !['v', 'c', 'K'].some((n) => n in globalThis)",
    );
}

/// L6, L7: step 3.d for the built-in names, before anything is created or run.
#[test]
fn a_refused_script_leaves_nothing() {
    let mut vm = Vm::new();
    for script in [
        "globalThis.ran = 1; let undefined = 1",
        "globalThis.ran = 1; const NaN = 0",
        "globalThis.ran = 1; class Infinity {}",
        "var early; let first, undefined, last; function f() {}",
        // The check of step 8 comes after those of steps 3 and 4 and before
        // step 15.
        "let first; function undefined() {}",
    ] {
        let name = if script.contains("function undefined") {
            "TypeError"
        } else {
            "SyntaxError"
        };
        assert_refused(&mut vm, script, name);
    }
    assert_true(
        &mut vm,
        "!['ran', 'early', 'f'].some((n) => n in globalThis) \
         && typeof first === 'undefined' && typeof last === 'undefined' && undefined === void 0",
    );
    run(&mut vm, &["let first = 1, last = 2"]);
}

// ── Before the declaration has run ────────────────────────

/// L8.
#[test]
fn a_name_is_uninitialized_until_its_declaration_runs() {
    for declaration in ["let x = 1", "const x = 1", "class x {}"] {
        check_after(
            &[&format!(
                "globalThis.log = [];
                 function read() {{ return x }}
                 function write() {{ x = 2 }}
                 function up() {{ x++ }}
                 function kind() {{ return typeof x }}
                 for (const f of [read, write, up, kind]) {{
                     try {{ f(); log.push('ran') }} catch (e) {{ log.push(e.name) }}
                 }}
                 {declaration};
                 read(); kind();"
            )],
            "log.join() === 'ReferenceError,ReferenceError,ReferenceError,ReferenceError'",
        );
    }
    let mut vm = Vm::new();
    let text = assert_refused(&mut vm, "self1; let self1 = 1", "ReferenceError");
    assert!(text.contains("self1"), "{text}");
    assert_refused(&mut vm, "let own = own + 1", "ReferenceError");
}

/// L9: an initializer that throws leaves the name uninitialized for good.
#[test]
fn an_initializer_that_throws_leaves_the_name_uninitialized() {
    let mut vm = Vm::new();
    assert!(vm.eval("let pt = (() => { throw 1 })()").is_err());
    for script in ["pt", "typeof pt", "pt = 3", "pt++"] {
        assert_refused(&mut vm, script, "ReferenceError");
    }
    refused(&mut vm, "let pt = 2");
    refused(&mut vm, "var pt = 2");
    assert_refused(&mut vm, "pt", "ReferenceError");
}

/// L10: §9.1.1.1.5 step 5, at the write and not when the script is compiled.
/// The uninitialized check of step 3 comes first.
#[test]
fn a_constant_cannot_be_written() {
    let mut vm = Vm::new();
    run(
        &mut vm,
        &["const c = 1; globalThis.one = 0; try { c = 2 } catch (e) { one = e.name }"],
    );
    assert_true(&mut vm, "one === 'TypeError'");
    for script in ["c = 2", "c++", "--c", "c += 1", "c &&= 2", "[c] = [2]"] {
        assert_refused(&mut vm, script, "TypeError");
    }
    assert_refused(&mut vm, "for (c of [2]) {}", "TypeError");
    assert_true(&mut vm, "c === 1 && (c || (c = 3)) === 1");
    assert_refused(&mut vm, "early = 2; const early = 1", "ReferenceError");
    // The class of a declaration can be written.
    run(&mut vm, &["class K {}", "K = 4"]);
    assert_true(&mut vm, "K === 4");
}

// ── Nested scopes ─────────────────────────────────────────

/// L18, L19, L20.
#[test]
fn a_name_of_a_nested_scope_is_not_global() {
    for keyword in ["let", "const"] {
        let mut vm = Vm::new();
        run(
            &mut vm,
            &[&format!(
                "switch (1) {{ case 1: {keyword} x = 1; break }} {keyword} x = 2;"
            )],
        );
        assert_true(&mut vm, "x === 2");
        run(
            &mut vm,
            &[&format!(
                "switch (1) {{ case 1: {keyword} y = 1; globalThis.inside = y; break }}
                 globalThis.after = typeof y;"
            )],
        );
        assert_true(
            &mut vm,
            "inside === 1 && after === 'undefined' && typeof y === 'undefined'",
        );
        for blocks in [
            "try {} finally { let z = 1 }",
            "try { let z = 1 } finally {}",
            "try { throw 0 } catch { let z = 1 }",
            "for (let z = 0; z < 1; z++) {}",
            "for (let z of [1]) {}",
        ] {
            check_after(
                &[&format!("{blocks} {keyword} z = 2; globalThis.seen = z;")],
                "seen === 2 && z === 2",
            );
        }
    }
}

// ── Collection ────────────────────────────────────────────

/// L13: only the record holds the objects.
#[test]
fn the_values_are_kept_by_the_collector() {
    let mut vm = Vm::new();
    run(
        &mut vm,
        &["let held = { tag: 42 }; const kept = { tag: 43 };
           class K { static tag = 44; m() { return 45 } }"],
    );
    for round in 0..3 {
        vm.inner.collect_garbage();
        run(
            &mut vm,
            &["for (let i = 0; i < 2000; i++) ({ tag: 'other', f() {} })"],
        );
        assert_true(
            &mut vm,
            "held.tag === 42 && kept.tag === 43 && K.tag === 44 && new K().m() === 45",
        );
        run(&mut vm, &[&format!("held = {{ tag: 42, round: {round} }}")]);
    }
}

#[cfg(feature = "engine")]
mod scopes {
    use super::super::super::test_helpers::with_page;
    use super::super::tests_worker::{with_worker_vm, WORKER_URL};
    use super::{assert_true, refused, run};

    /// L21: the Window's `[LegacyUnforgeable]` attributes are not configurable,
    /// the others are.
    #[test]
    fn a_lexical_name_and_the_attributes_of_the_window() {
        with_page(|vm| {
            for declaration in [
                "let window = 1",
                "let document = 1",
                "const location = 1",
                "class top {}",
            ] {
                refused(vm, &format!("globalThis.ran = 1; var made; {declaration}"));
            }
            assert_true(
                vm,
                "!('ran' in globalThis) && !('made' in globalThis) \
                 && document.nodeType === 9 && top === window",
            );
            run(vm, &["let name = 1"]);
            assert_true(vm, "name === 1 && window.name === ''");
        });
    }

    #[test]
    fn a_worker_scope_has_lexical_names() {
        with_worker_vm("", WORKER_URL, true, |vm| {
            run(vm, &["let x = 1; const c = 2"]);
            assert_true(vm, "x + c === 3 && self.x === undefined");
            refused(vm, "var x");
        });
    }
}
