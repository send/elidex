//! `import()` with no module loader (ECMA-262 EvaluateImportCall): a promise
//! of %Promise%, rejected.

use super::super::value::{JsValue, VmErrorKind};
use super::super::Vm;
use super::{arm_gc_at_alloc, armed_gc_fired, eval_global_string, POOL};

const UNSUPPORTED: &str = "dynamic import is not supported";

#[test]
fn import_returns_a_rejected_promise() {
    let out = eval_global_string(
        "var p = import('a'); \
         globalThis.out = [p instanceof Promise, \
             Object.getPrototypeOf(p) === Promise.prototype].join('|'); \
         p.then( \
             function () { globalThis.out += '|fulfilled'; }, \
             function () {}); \
         p.catch(function (e) { \
             globalThis.out += '|' + (e instanceof TypeError) + '|' + e.message; \
         });",
        "out",
    );
    assert_eq!(out, format!("true|true|true|{UNSUPPORTED}"));
}

/// An abrupt ToString of the specifier rejects with the thrown value itself.
#[test]
fn a_throwing_to_string_rejects_with_the_thrown_value() {
    let out = eval_global_string(
        "globalThis.out = 'not caught'; \
         var thrown = { tag: 1 }; \
         var p = import({ toString: function () { throw thrown; } }); \
         p.catch(function (e) { globalThis.out = String(e === thrown); });",
        "out",
    );
    assert_eq!(out, "true");
}

#[test]
fn a_symbol_specifier_rejects_and_does_not_throw() {
    let out = eval_global_string(
        "globalThis.out = 'not caught'; \
         var p = import(Symbol('s')); \
         p.catch(function (e) { \
             globalThis.out = (e instanceof TypeError) + '|' + (p instanceof Promise); \
         });",
        "out",
    );
    assert_eq!(out, "true|true");
}

/// Source before options, each once; ToString after both.
#[test]
fn operands_are_evaluated_before_to_string() {
    let out = eval_global_string(
        "var log = []; \
         function note(n) { log.push(n); } \
         import( \
             (note(1), { toString: function () { note(3); return 'a'; } }), \
             (note(2), {}) \
         ).catch(function () {}); \
         globalThis.out = log.join('');",
        "out",
    );
    assert_eq!(out, "123");
}

/// `import()` is no operand of `new` (§13.3): a SyntaxError before anything runs.
/// Step 11: the options are read after ToString, all attributes before the
/// first check, and own enumerable string keys only.
#[test]
fn options_are_read_after_to_string() {
    let out = eval_global_string(
        "var log = []; \
         function note(n) { log.push(n); return 'v'; } \
         var attributes = Object.create({ get inherited() { return note('inherited'); } }); \
         Object.defineProperty(attributes, 'hidden', { get: function () { note('hidden'); } }); \
         Object.defineProperty(attributes, 'a', \
             { enumerable: true, get: function () { note('a'); return 1; } }); \
         Object.defineProperty(attributes, Symbol('s'), \
             { enumerable: true, get: function () { note('symbol'); } }); \
         Object.defineProperty(attributes, 'b', \
             { enumerable: true, get: function () { return note('b'); } }); \
         import({ toString: function () { return note('source'); } }, \
             { get with() { note('with'); return attributes; } } \
         ).catch(function (e) { globalThis.out = log.join() + '|' + e.message; });",
        "out",
    );
    assert_eq!(
        out,
        "source,with,a,b|An import attribute must have a string value"
    );
}

/// Steps 11.3 and 11.4.3: the thrown value itself; step 9 comes first.
#[test]
fn a_throwing_option_rejects_with_the_thrown_value() {
    for (call, expected) in [
        ("import('a', { get with() { throw 'with'; } })", "with"),
        (
            "import('a', { with: { get type() { throw 'type'; } } })",
            "type",
        ),
        (
            "import({ toString: function () { throw 'source'; } }, \
                 { get with() { throw 'with'; } })",
            "source",
        ),
    ] {
        let source = format!("{call}.catch(function (e) {{ globalThis.out = e; }});");
        assert_eq!(eval_global_string(&source, "out"), expected, "{call}");
    }
}

#[test]
fn options_of_a_wrong_type_reject_with_a_type_error() {
    let not_object = "The options of import() must be an object";
    let with_not_object = "The 'with' option of import() must be an object";
    for (options, expected) in [
        ("null", not_object),
        ("'x'", not_object),
        ("{ with: null }", with_not_object),
        ("{ with: 'x' }", with_not_object),
        ("undefined", UNSUPPORTED),
        ("{}", UNSUPPORTED),
        ("{ with: undefined }", UNSUPPORTED),
        ("{ with: {} }", UNSUPPORTED),
        ("{ with: { type: 'json' } }", UNSUPPORTED),
    ] {
        let source = format!(
            "import('a', {options}).catch(function (e) {{ \
                 globalThis.out = (e instanceof TypeError) + '|' + e.message; \
             }});"
        );
        assert_eq!(
            eval_global_string(&source, "out"),
            format!("true|{expected}"),
            "{options}"
        );
    }
}

#[test]
fn new_import_is_refused_before_the_script_runs() {
    let mut vm = Vm::new();
    let error = vm
        .eval("globalThis.ran = 1; new import((globalThis.ran = 2, 'a'));")
        .unwrap_err();
    assert!(matches!(error.kind, VmErrorKind::CompileError), "{error}");
    assert!(vm.get_global("ran").is_none());
    vm.eval("new (function () { this.made = import('a'); })().made.catch(function () {});")
        .unwrap();
}

/// Neither argument is a spread (§13.3 ImportCall): a SyntaxError before
/// anything runs.
#[test]
fn a_spread_argument_is_refused_before_the_script_runs() {
    for call in ["import(...f())", "import('a', ...f())"] {
        let mut vm = Vm::new();
        let error = vm
            .eval(&format!(
                "globalThis.ran = 1; function f() {{ globalThis.called = 1; return ['a']; }} {call};"
            ))
            .unwrap_err();
        assert!(
            matches!(error.kind, VmErrorKind::CompileError),
            "{call}: {error}"
        );
        for name in ["ran", "called", "f"] {
            assert!(vm.get_global(name).is_none(), "{call}: {name}");
        }
        let plain = call.replace("...", "");
        vm.eval(&format!(
            "function f() {{ globalThis.called = 1; return 'a'; }} {plain}.catch(function () {{}});"
        ))
        .unwrap();
        assert!(vm.get_global("called").is_some(), "{plain}");
    }
}

/// An error in an operand throws out of the call: no promise, no ToString.
#[test]
fn an_operand_that_throws_throws_from_the_call() {
    let out = eval_global_string(
        "var log = []; \
         var specifier = { toString: function () { log.push('toString'); return 'a'; } }; \
         function boom(n) { log.push(n); throw n; } \
         function options() { log.push('options'); } \
         var p = 'none'; \
         try { p = import(boom('source'), options()); } catch (e) { log.push('threw ' + e); } \
         try { p = import(specifier, boom('second')); } catch (e) { log.push('threw ' + e); } \
         try { p = import(boom('alone')); } catch (e) { log.push('threw ' + e); } \
         log.push(p); \
         globalThis.out = log.join(',');",
        "out",
    );
    assert_eq!(
        out,
        "source,threw source,second,threw second,alone,threw alone,none"
    );
}

/// The intrinsic %Promise% is used, whatever the global `Promise` is.
#[test]
fn a_replaced_global_promise_is_not_used() {
    for replacement in [
        "class extends Real {}",
        "function () { throw new Error('replaced'); }",
    ] {
        let out = eval_global_string(
            &format!(
                "var Real = Promise; \
                 globalThis.Promise = {replacement}; \
                 var p = import('a'); \
                 globalThis.out = String(Object.getPrototypeOf(p) === Real.prototype); \
                 p.catch(function () {{}});"
            ),
            "out",
        );
        assert_eq!(out, "true", "{replacement}");
    }
}

#[test]
fn import_rejects_in_each_kind_of_body() {
    for body in [
        "(function () { return import('a'); })()",
        "(() => import('a'))()",
        "(function* () { yield import('a'); })().next().value",
        "(async function () { return await import('a'); })()",
    ] {
        let out = eval_global_string(
            &format!(
                "globalThis.out = 'not caught'; \
                 {body}.catch(function (e) {{ globalThis.out = e.message; }});"
            ),
            "out",
        );
        assert_eq!(out, UNSUPPORTED, "{body}");
    }
}

/// A rejection with no handler reaches `unhandledrejection` once, as any other.
#[cfg(feature = "engine")]
#[test]
fn an_unhandled_import_rejection_is_reported() {
    use super::super::test_helpers::bind_vm;

    let mut vm = Vm::new();
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let doc = dom.create_document_root();
    // SAFETY: `session` and `dom` stay live and untouched until `unbind`.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.seen = ''; \
         window.addEventListener('unhandledrejection', function (e) { \
             e.preventDefault(); \
             globalThis.seen += (e.promise === globalThis.p) + '|' + e.reason.message + ';'; \
         }); \
         globalThis.p = import('a');",
    )
    .unwrap();
    let Some(JsValue::String(seen)) = vm.get_global("seen") else {
        panic!("`seen` must be a string");
    };
    assert_eq!(vm.get_string(seen), format!("true|{UNSUPPORTED};"));
    vm.unbind();
}

/// Call `import(mk(), options)` with a collection at the `k`-th object allocation of the
/// call.  The operands are reachable through the operand stack only.  Returns
/// what the `describe` function says of the rejection's reason.
fn rejected_under_gc(to_string: &str, options: &str, k: usize) -> String {
    let mut vm = Vm::new();
    vm.eval(&format!(
        "{POOL} \
         pool.push({{ toString: function () {{ {to_string} }} }}); \
         globalThis.load = function () {{ return import(mk(), {options}); }};"
    ))
    .unwrap();
    let Some(JsValue::Object(load)) = vm.get_global("load") else {
        panic!("`load` must be a function");
    };
    arm_gc_at_alloc(&mut vm, k);
    let made = vm.call(load, JsValue::Undefined, &[]).unwrap();
    assert!(armed_gc_fired(&vm, k), "no collection at allocation {k}");
    vm.set_global("made", made);
    vm.eval(
        "globalThis.out = 'not caught'; \
         made.catch(function (e) { globalThis.out = e.tag || e.message; });",
    )
    .unwrap();
    let Some(JsValue::String(out)) = vm.get_global("out") else {
        panic!("`out` must be a string");
    };
    vm.get_string(out)
}

/// The allocations are the promise, then those of `toString`.
#[test]
fn a_thrown_value_survives_a_collection_at_each_allocation() {
    for k in 1..=3 {
        let out = rejected_under_gc("var e = { tag: 'thrown' }; ({}); throw e;", "undefined", k);
        assert_eq!(out, "thrown", "k = {k}");
    }
}

/// The allocations are the promise, then the TypeError.
#[test]
fn the_type_error_survives_a_collection_at_each_allocation() {
    for k in 1..=2 {
        let out = rejected_under_gc("return 'a';", "undefined", k);
        assert_eq!(out, UNSUPPORTED, "k = {k}");
    }
}

/// The object that the `with` getter returns has no other holder while its
/// own getters run.
#[test]
fn the_attributes_survive_a_collection_at_each_allocation() {
    let options = "{ get with() { return { \
         get a() { ({}); return 'a'; }, \
         get b() { throw { tag: 'thrown' }; } }; } }";
    for k in 1..=8 {
        let out = rejected_under_gc("return 'a';", options, k);
        assert_eq!(out, "thrown", "k = {k}");
    }
}
