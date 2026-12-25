//! Top-level `let`, `const` and `class` of a script (ECMA-262 §16.1.7
//! GlobalDeclarationInstantiation, steps 3, 4 and 15): bindings of the
//! declarative record of the global environment (§9.1.1.4), which every script
//! after them sees and which are no properties of the global object.

use super::super::ic::LayoutId;
use super::super::value::{JsValue, PropertyStorage};
use super::super::Vm;
use super::tests_read_cache::{caches, layout_number, vm as helper_vm};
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
    for script in [
        "c = 2",
        "c++",
        "--c",
        "c += 1",
        "c &&= 2",
        "({ c } = { c: 2 })",
    ] {
        assert_refused(&mut vm, script, "TypeError");
    }
    for statement in ["for (c of [2]) {}", "[c] = [2]"] {
        assert_true(
            &mut vm,
            &format!(
                "(() => {{ try {{ {statement} }} catch (e) {{ return e.name }} }})() === 'TypeError'"
            ),
        );
    }
    assert_true(&mut vm, "c === 1 && (c || (c = 3)) === 1");
    assert_refused(&mut vm, "early = 2; const early = 1", "ReferenceError");
    // A `let` of another script takes the same writes, and so does the class of
    // a declaration.
    run(&mut vm, &["let w = 1", "[w] = [2]"]);
    assert_true(&mut vm, "w === 2");
    run(&mut vm, &["({ w } = { w: 3 })"]);
    assert_true(&mut vm, "w === 3");
    run(&mut vm, &["for (w of [4]) {}"]);
    assert_true(&mut vm, "w === 4");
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

// ── The inline caches (VM-defined) ────────────────────────

/// Places that name `x`, each run twice while `x` is a property.
const PLACES: &str = "
    globalThis.x = 0;
    function look() { return x; }
    function write(v) { x = v; }
    function up() { return x++; }
    function down() { return --x; }
    function kind() { return typeof x; }
    function property() { return globalThis.x; }
    globalThis.all = () =>
        [look, () => write(5), up, down, kind, look].map((f) => thrown(f)).join();
    all(); all();";
const NAMES: [&str; 4] = ["look", "write", "up", "down"];
const REFERENCE_ERRORS: &str = "ReferenceError,ReferenceError,ReferenceError,\
     ReferenceError,ReferenceError,ReferenceError";

fn filled_vm() -> Vm {
    let mut vm = helper_vm();
    run(&mut vm, &[PLACES]);
    vm
}

/// The layout in the cache of each place in [`NAMES`].
fn cached_layouts(vm: &Vm) -> Vec<LayoutId> {
    let layout = |name| caches(vm, name)[0].clone().expect(name).receiver_layout;
    NAMES.map(layout).to_vec()
}

fn assert_all(vm: &mut Vm, expected: &str) {
    for _ in 0..2 {
        assert_true(vm, &format!("all() === '{expected}'"));
    }
}

/// Places that have cached the property reach the binding of a later script.
#[test]
fn a_cached_property_gives_way_to_a_later_lexical_name() {
    let mut vm = filled_vm();
    let object = LayoutId::Dictionary(layout_number(&mut vm, "globalThis"));
    assert_eq!(cached_layouts(&vm), [object; 4]);
    assert_true(&mut vm, "x === 5 && property() === 5");

    // One place at a time, each from a cache of the property.
    for (place, after) in [
        ("look() === 10", "10"),
        ("write(11) === undefined", "11"),
        ("up() === 10", "11"),
        ("down() === 9", "9"),
        ("kind() === 'number'", "10"),
    ] {
        let mut vm = filled_vm();
        run(&mut vm, &["let x = 10"]);
        assert_true(
            &mut vm,
            &format!("{place} && x === {after} && globalThis.x === 5"),
        );
    }

    run(&mut vm, &["let x = 10"]);
    let expected = "value 10,value undefined,value 5,value 5,value number,value 5";
    assert_true(&mut vm, &format!("all() === '{expected}'"));
    assert_eq!(cached_layouts(&vm), [LayoutId::Declarative; 4]);
    run(&mut vm, &["write({ tag: 'object' })"]);
    vm.inner.collect_garbage();
    run(
        &mut vm,
        &["for (let i = 0; i < 2000; i++) ({ tag: 'other' })"],
    );
    assert_true(
        &mut vm,
        "look().tag === 'object' && kind() === 'object' && property() === 5",
    );
    // The property goes on by itself.
    run(&mut vm, &["globalThis.x = 'property'; write(1);"]);
    assert_true(&mut vm, "property() === 'property' && look() === 1");
    run(&mut vm, &["delete globalThis.x"]);
    assert_true(
        &mut vm,
        "property() === undefined && up() === 1 && look() === 2",
    );
}

/// The same for a cached read of an inherited property, and for a global
/// object that still has a shape.
#[test]
fn other_cached_properties_give_way_too() {
    let mut vm = helper_vm();
    run(
        &mut vm,
        &[
            "Object.getPrototypeOf(globalThis).far = 1; function look() { return far; }
             look(); look();",
            "let far = 2",
        ],
    );
    assert_true(&mut vm, "look() === 2");

    let mut vm = helper_vm();
    run(&mut vm, &["function look() { return x; }"]);
    let Ok(JsValue::Object(small)) = vm.eval("({ x: 1, look })") else {
        panic!("an object")
    };
    let large = std::mem::replace(&mut vm.inner.global_object, small);
    run(&mut vm, &["look(); look();"]);
    let layout = caches(&vm, "look")[0].clone().unwrap().receiver_layout;
    assert!(matches!(layout, LayoutId::Shape(_)));
    run(&mut vm, &["let x = 2"]);
    let value = vm.eval("look()");
    vm.inner.global_object = large;
    assert_eq!(value.unwrap(), JsValue::Number(2.0));
    let storage = &vm.inner.get_object(small).storage;
    assert!(matches!(storage, PropertyStorage::Dictionary(_)));
}

/// A cached place asks each time whether the binding is initialized.
#[test]
fn cached_places_throw_while_the_name_is_uninitialized() {
    for keyword in ["let", "const"] {
        let mut vm = filled_vm();
        run(
            &mut vm,
            &[
                "globalThis.log = [];",
                &format!("{keyword} x = (log.push(all(), all()), 10);"),
            ],
        );
        // An update caches at its write, which was not reached.
        assert_eq!(cached_layouts(&vm)[..2], [LayoutId::Declarative; 2]);
        assert_true(
            &mut vm,
            &format!("log.every((l) => l === '{REFERENCE_ERRORS}') && log.length === 2"),
        );
        assert_true(
            &mut vm,
            "look() === 10 && look() === 10 && property() === 5",
        );

        // An initializer that throws: for good.
        let mut vm = filled_vm();
        let script = format!("{keyword} x = (() => {{ throw all() }})()");
        assert!(vm.eval(&script).is_err());
        assert_all(&mut vm, REFERENCE_ERRORS);
        refused(&mut vm, "let x = 1");
        assert_all(&mut vm, REFERENCE_ERRORS);
        assert_true(&mut vm, "property() === 5");
    }
}

/// A cached place asks each time whether the binding can be written.
#[test]
fn cached_writes_of_a_constant_throw() {
    let mut vm = filled_vm();
    run(&mut vm, &["const x = 10"]);
    assert_all(
        &mut vm,
        "value 10,TypeError,TypeError,TypeError,value number,value 10",
    );
    assert_eq!(cached_layouts(&vm), [LayoutId::Declarative; 4]);
}

/// ToNumeric of an old value that is no Number can run script.
#[test]
fn a_cached_update_converts() {
    let mut vm = filled_vm();
    run(&mut vm, &["let x = '7', calls = 0;"]);
    assert_true(&mut vm, "up() === 7 && x === 8 && up() === 8");
    run(&mut vm, &["write(4n)"]);
    assert_true(&mut vm, "up() === 4n && down() === 4n");
    run(
        &mut vm,
        &["write({ valueOf() { calls++; x = 'other'; return 1 } })"],
    );
    assert_true(&mut vm, "up() === 1 && x === 2 && calls === 1");
}

/// A script that is refused changes neither the record nor any cache.
#[test]
fn a_refused_script_leaves_the_caches() {
    let mut vm = filled_vm();
    run(
        &mut vm,
        &["let taken = 1; function readTaken() { return taken; } var held;"],
    );
    run(&mut vm, &["all(); readTaken();"]);
    let state = |vm: &mut Vm| {
        let entries: Vec<_> = NAMES
            .iter()
            .chain(&["readTaken"])
            .map(|name| format!("{:?}", caches(vm, name)))
            .collect();
        let next = vm.inner.next_dictionary_layout;
        (layout_number(vm, "globalThis"), next, entries)
    };
    let before = state(&mut vm);
    assert_eq!(cached_layouts(&vm), [LayoutId::Dictionary(before.0); 4]);
    for (script, error) in [
        ("let fresh, x, taken;", "SyntaxError"),
        ("let fresh, x, held;", "SyntaxError"),
        ("let fresh, x; var taken;", "SyntaxError"),
        ("let fresh, x; function taken() {}", "SyntaxError"),
        ("let fresh, x; function undefined() {}", "TypeError"),
    ] {
        assert_refused(&mut vm, script, error);
        for name in ["fresh", "x"] {
            let name = vm.inner.strings.intern(name);
            assert_eq!(vm.inner.global_declarative.position(name), None, "{script}");
        }
        assert_eq!(state(&mut vm), before, "{script}");
    }
    assert_true(&mut vm, "look() === 5 && readTaken() === 1");
}

/// A cached position is 16 bits wide.
#[test]
fn bindings_beyond_the_cached_positions() {
    use std::fmt::Write as _;
    let mut vm = helper_vm();
    for script in 0..67 {
        let mut declare = String::new();
        for name in 0..1000 {
            write!(declare, "let v{script}_{name} = {name};").unwrap();
        }
        run(&mut vm, &[&declare]);
    }
    run(
        &mut vm,
        &[
            "function near() { return ++v65_500; } function far() { return ++v66_500; }
           near(); near(); far(); far();",
        ],
    );
    assert!(caches(&vm, "near")[0].is_some());
    assert!(caches(&vm, "far")[0].is_none());
    assert_true(
        &mut vm,
        "near() === 503 && far() === 503 && v0_0 === 0 && v0_964 === 964 && v66_999 === 999",
    );
}

/// `Vm::get_global` asks in the same order.
#[test]
fn the_host_reads_lexical_names() {
    let mut vm = Vm::new();
    run(&mut vm, &["globalThis.x = 1"]);
    assert_eq!(vm.get_global("x"), Some(JsValue::Number(1.0)));
    run(&mut vm, &["let x = 2"]);
    assert_eq!(vm.get_global("x"), Some(JsValue::Number(2.0)));
    assert!(vm.eval("let y = (() => { throw 1 })()").is_err());
    assert!(vm.get_global("y").is_none());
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
