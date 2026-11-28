//! P0a-1 cells (`docs/plans/2026-11-vm-stack-safety-guard-p0a1.md` §6): the
//! resource-limit error's identity, the choke-point checks' placement, the
//! `Vm::eval` boundary (D-13) and the catchability fixes B-1 / B-2.
//!
//! Each placement cell takes its `n` from `resource_limit::count` on a dry run
//! of the same body, then arms `resource_limit::inject` with it.

use super::super::error::STACK_EXHAUSTED_MSG;
use super::super::resource_limit::{count, inject, CheckKind, EntryKind, InjectAt};
use super::super::value::{JsValue, ObjectId, VmError, VmErrorKind};
use super::super::Vm;
use crate::compiler::{CompileError, CompileErrorKind};

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool from {source:?}, got {other:?}"),
    }
}

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        other => panic!("expected string from {source:?}, got {other:?}"),
    }
}

fn eval_object(vm: &mut Vm, source: &str) -> ObjectId {
    match vm.eval(source).unwrap() {
        JsValue::Object(id) => id,
        other => panic!("expected object from {source:?}, got {other:?}"),
    }
}

/// The number of `kind` checks `body` performs; panics when it performs none
/// (the dry run must reach the check the cell arms).
fn dry_run(kind: CheckKind, body: impl FnOnce()) -> u32 {
    let ((), n) = count(kind, body);
    assert!(n >= 1, "the dry run performed no {kind:?} check");
    n
}

fn assert_resource_limit<T: std::fmt::Debug>(result: Result<T, VmError>, what: &str) {
    match result {
        Err(e) => assert!(
            e.is_resource_limit(),
            "{what}: expected a ResourceLimit error, got {e:?}"
        ),
        Ok(v) => panic!("{what}: expected a ResourceLimit error, got Ok({v:?})"),
    }
}

// ── Identity ────────────────────────────────────────────────────────────────

#[test]
fn rl_identity_predicates() {
    let rl = VmError::resource_limit();
    assert!(rl.is_resource_limit());
    assert!(matches!(rl.kind, VmErrorKind::ResourceLimit));
    assert_eq!(rl.message, STACK_EXHAUSTED_MSG);
    assert_eq!(rl.to_string(), format!("RangeError: {STACK_EXHAUSTED_MSG}"));
    assert!(!VmError::throw(JsValue::Undefined).is_resource_limit());
    assert!(!VmError::range_error(STACK_EXHAUSTED_MSG).is_resource_limit());
    assert!(!VmError::type_error("x").is_resource_limit());

    let syntax = CompileError {
        kind: CompileErrorKind::Syntax,
        message: "x".into(),
    };
    let limit = CompileError {
        kind: CompileErrorKind::ResourceLimit,
        message: "x".into(),
    };
    assert!(!syntax.is_resource_limit());
    assert!(limit.is_resource_limit());
    // Every existing construction is `Syntax`.
    let parse_err = crate::compiler::compile_script("let let = 1;").unwrap_err();
    assert_eq!(parse_err.kind, CompileErrorKind::Syntax);

    // The materialised form: a `RangeError` with the constant message.
    let mut vm = Vm::new();
    let thrown = vm.inner.vm_error_to_thrown(&rl);
    vm.set_global("__e", thrown);
    assert_eq!(eval_string(&mut vm, "__e.name"), "RangeError");
    assert_eq!(eval_string(&mut vm, "__e.message"), STACK_EXHAUSTED_MSG);
    assert!(eval_bool(&mut vm, "__e instanceof Error"));
    // A script's own RangeError thrown as a value is not the kind.
    let own = vm
        .eval("try { throw new RangeError('x') } catch (e) { e }")
        .unwrap();
    assert!(!VmError::throw(own).is_resource_limit());
}

// ── CP-1 ────────────────────────────────────────────────────────────────────

const CP1_SETUP: &str = "globalThis.n = 0; globalThis.r = undefined; \
                         globalThis.g = function g() { n++; };";
const CP1_BODY: &str = "try { [1].forEach(g) } catch (e) { r = e.name }";

#[test]
fn rl_cp1_entry_failure_no_callee_effect() {
    let mut vm = Vm::new();
    vm.eval(CP1_SETUP).unwrap();
    // Dry run: g's call is the body's last Call check.
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval(CP1_BODY).unwrap();
    });
    vm.eval("n = 0; r = undefined;").unwrap();

    let frames = vm.inner.frames.len();
    let stack = vm.inner.stack.len();
    {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval(CP1_BODY).unwrap();
        assert!(armed.fired());
    }
    assert_eq!(eval_string(&mut vm, "r"), "RangeError");
    assert!(eval_bool(&mut vm, "n === 0"), "the callee did not run");
    assert_eq!(vm.inner.frames.len(), frames);
    assert_eq!(vm.inner.stack.len(), stack);
    vm.eval(CP1_BODY).unwrap();
    assert!(eval_bool(&mut vm, "n === 1"), "a second run calls g");

    // From Rust, through each entry function of `with_call_mode`.
    let g = eval_object(&mut vm, "n = 0; g");
    let call_kind = CheckKind::Entry(EntryKind::Call);

    // `call`.
    let n = dry_run(call_kind, || {
        vm.inner.call(g, JsValue::Undefined, &[]).unwrap();
    });
    vm.eval("n = 0;").unwrap();
    {
        let _armed = inject(InjectAt::Entry(EntryKind::Call, n));
        assert_resource_limit(vm.inner.call(g, JsValue::Undefined, &[]), "call");
    }
    assert!(
        eval_bool(&mut vm, "n === 0"),
        "call: the callee did not run"
    );
    assert_eq!(vm.inner.frames.len(), frames);
    assert_eq!(vm.inner.stack.len(), stack);

    // `call_construct_native`: `new Map(iterable)` reads the iterable's
    // `Symbol.iterator`, which counts.
    vm.eval("globalThis.it = { get [Symbol.iterator]() { n++; return [][Symbol.iterator]; } };")
        .unwrap();
    let map = eval_object(&mut vm, "Map");
    let iterable = JsValue::Object(eval_object(&mut vm, "it"));
    let n = dry_run(call_kind, || {
        vm.inner
            .call_construct_native(map, JsValue::Undefined, &[iterable], map)
            .unwrap();
    });
    vm.eval("n = 0;").unwrap();
    {
        let _armed = inject(InjectAt::Entry(EntryKind::Call, 1));
        assert_resource_limit(
            vm.inner
                .call_construct_native(map, JsValue::Undefined, &[iterable], map),
            "call_construct_native",
        );
    }
    assert!(n >= 1);
    assert!(
        eval_bool(&mut vm, "n === 0"),
        "call_construct_native: the callee did not run"
    );
    assert_eq!(vm.inner.frames.len(), frames);
    assert_eq!(vm.inner.stack.len(), stack);

    // `run_function`: the script's own entry under `vm.eval`.
    let n = dry_run(call_kind, || {
        vm.eval("n++;").unwrap();
    });
    vm.eval("n = 0;").unwrap();
    {
        // The script's own entry is the eval's first Call check.
        let _armed = inject(InjectAt::Entry(EntryKind::Call, 1));
        assert_resource_limit(vm.eval("n++;"), "run_function");
    }
    assert!(n >= 1);
    assert!(
        eval_bool(&mut vm, "n === 0"),
        "run_function: the script did not run"
    );
    assert_eq!(vm.inner.frames.len(), frames);
    assert_eq!(vm.inner.stack.len(), stack);

    // `construct_synchronous`.
    let receiver = eval_object(&mut vm, "({})");
    let construct = |vm: &mut Vm| {
        vm.inner.construct_synchronous(
            JsValue::Object(g),
            super::super::construct_admission::ConstructEntry::New,
            JsValue::Object(receiver),
            &[],
            super::super::value::CallMode::Construct { new_target: g },
            Some(receiver),
        )
    };
    let n = dry_run(call_kind, || {
        construct(&mut vm).unwrap();
    });
    vm.eval("n = 0;").unwrap();
    {
        let _armed = inject(InjectAt::Entry(EntryKind::Call, n));
        assert_resource_limit(construct(&mut vm), "construct_synchronous");
    }
    assert!(
        eval_bool(&mut vm, "n === 0"),
        "construct_synchronous: the callee did not run"
    );
    assert_eq!(vm.inner.frames.len(), frames);
    assert_eq!(vm.inner.stack.len(), stack);
}

// ── CP-2 ────────────────────────────────────────────────────────────────────

#[test]
fn rl_cp2_generator_resumable_after_entry_failure() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.gen = function* () { yield 1; }; \
         globalThis.dry = gen(); globalThis.it = gen(); globalThis.r1 = undefined;",
    )
    .unwrap();
    let n = dry_run(CheckKind::Entry(EntryKind::Resume), || {
        vm.eval("dry.next();").unwrap();
    });
    {
        let armed = inject(InjectAt::Entry(EntryKind::Resume, n));
        vm.eval("try { it.next() } catch (e) { r1 = e.name }")
            .unwrap();
        assert!(armed.fired());
    }
    assert_eq!(eval_string(&mut vm, "r1"), "RangeError");
    assert!(eval_bool(
        &mut vm,
        "var s = it.next(); s.value === 1 && s.done === false"
    ));
}

// ── The kind is kept across nested entries ──────────────────────────────────

#[test]
fn rl_nested_failure_keeps_kind() {
    let mut vm = Vm::new();
    let f = eval_object(&mut vm, "(function f() { [1].forEach(x => x) })");
    let call_kind = CheckKind::Entry(EntryKind::Call);
    let n = dry_run(call_kind, || {
        vm.inner.call(f, JsValue::Undefined, &[]).unwrap();
    });
    assert!(n >= 2, "f's own check and the arrow's: {n}");
    for at in [n, 1] {
        let _armed = inject(InjectAt::Entry(EntryKind::Call, at));
        assert_resource_limit(
            vm.inner.call(f, JsValue::Undefined, &[]),
            &format!("f with Entry(Call, {at})"),
        );
    }

    let bound = eval_object(
        &mut vm,
        "Object.assign.bind(null, {}, { get a() { return [1].forEach(x => x) } })",
    );
    let n = dry_run(call_kind, || {
        vm.inner.call(bound, JsValue::Undefined, &[]).unwrap();
    });
    // The arrow's call is the last Call check: user code (the getter) ran
    // before it.
    let _armed = inject(InjectAt::Entry(EntryKind::Call, n));
    assert_resource_limit(
        vm.inner.call(bound, JsValue::Undefined, &[]),
        "Object.assign getter's nested call",
    );
}

// ── CP-3 ────────────────────────────────────────────────────────────────────

#[cfg(feature = "engine")]
mod wasm {
    use super::super::super::test_helpers::bind_vm;
    use super::super::tests_wasm::ANSWER_MODULE_BYTES_JS;
    use super::*;

    fn bound_vm() -> (
        Vm,
        Box<elidex_script_session::SessionCore>,
        Box<elidex_ecs::EcsDom>,
        elidex_ecs::Entity,
    ) {
        let mut vm = Vm::new();
        let mut session = Box::new(elidex_script_session::SessionCore::new());
        let mut dom = Box::new(elidex_ecs::EcsDom::new());
        let doc = dom.create_document_root();
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
        (vm, session, dom, doc)
    }

    #[test]
    fn rl_cp3a_wasm_call_entry_failure_retry() {
        let (mut vm, _session, _dom, _doc) = bound_vm();
        vm.eval(&format!(
            "globalThis.m = new WebAssembly.Module({ANSWER_MODULE_BYTES_JS}); \
             globalThis.i = new WebAssembly.Instance(m); globalThis.r = undefined;"
        ))
        .unwrap();
        let n = dry_run(CheckKind::Entry(EntryKind::WasmCall), || {
            vm.eval("i.exports.main();").unwrap();
        });
        {
            let armed = inject(InjectAt::Entry(EntryKind::WasmCall, n));
            vm.eval(
                "try { i.exports.main() } catch (e) { \
                     r = (e instanceof WebAssembly.RuntimeError) ? 'RuntimeError' : e.name }",
            )
            .unwrap();
            assert!(armed.fired());
        }
        assert_eq!(eval_string(&mut vm, "r"), "RangeError");
        assert!(eval_bool(&mut vm, "i.exports.main() === 42"));
        vm.unbind();
    }

    #[test]
    fn rl_cp3b_instantiate_entry_failure() {
        let (mut vm, _session, _dom, _doc) = bound_vm();
        vm.eval(&format!(
            "globalThis.m = new WebAssembly.Module({ANSWER_MODULE_BYTES_JS}); \
             globalThis.r = undefined; globalThis.ra = undefined;"
        ))
        .unwrap();
        let kind = CheckKind::Entry(EntryKind::WasmInstantiate);

        // Sync: `new WebAssembly.Instance(m)`.
        let n = dry_run(kind, || {
            vm.eval("new WebAssembly.Instance(m);").unwrap();
        });
        {
            let armed = inject(InjectAt::Entry(EntryKind::WasmInstantiate, n));
            vm.eval(
                "try { new WebAssembly.Instance(m) } catch (e) { \
                     r = (e instanceof WebAssembly.RuntimeError) ? 'RuntimeError' : e.name }",
            )
            .unwrap();
            assert!(armed.fired());
        }
        assert_eq!(eval_string(&mut vm, "r"), "RangeError");
        assert!(eval_bool(
            &mut vm,
            "new WebAssembly.Instance(m).exports.main() === 42"
        ));

        // Async: `WebAssembly.instantiate(m)` rejects.
        let n = dry_run(kind, || {
            vm.eval("WebAssembly.instantiate(m);").unwrap();
        });
        {
            let armed = inject(InjectAt::Entry(EntryKind::WasmInstantiate, n));
            vm.eval(
                "WebAssembly.instantiate(m).then(() => { ra = 'fulfilled' }, e => { \
                     ra = (e instanceof WebAssembly.RuntimeError) ? 'RuntimeError' : e.name });",
            )
            .unwrap();
            assert!(armed.fired());
        }
        assert_eq!(eval_string(&mut vm, "ra"), "RangeError");
        vm.eval("WebAssembly.instantiate(m).then(i => { ra = i.exports.main() });")
            .unwrap();
        assert!(eval_bool(&mut vm, "ra === 42"), "an un-injected retry");
        vm.unbind();
    }
}

// ── D-13: `Vm::eval` keeps the compile channel's kind ───────────────────────

#[test]
fn rl_vm_eval_compile_resource_limit_kind() {
    let mut vm = Vm::new();
    let n = dry_run(CheckKind::Compile, || {
        vm.eval("1").unwrap();
    });
    {
        let _armed = inject(InjectAt::Compile(n));
        let err = vm.eval("1").unwrap_err();
        assert!(err.is_resource_limit(), "got {err:?}");
        assert!(err.to_string().starts_with("RangeError"), "got {err}");
    }
    // A parse error stays `CompileError`.
    let err = vm.eval("let let = 1;").unwrap_err();
    assert!(matches!(err.kind, VmErrorKind::CompileError), "got {err:?}");
}

// ── B-1 / B-2: errors raised inside `run()` are catchable ───────────────────

/// §9 item 1: `regress` rejects `/a{2,1}/`.  The error's class is not
/// asserted (P0a-1 §5.2 "B-1's test vehicle").
#[test]
fn rl_regexp_literal_error_is_catchable() {
    let mut vm = Vm::new();
    assert!(
        regress::Regex::new("a{2,1}").is_err(),
        "regress accepts the vehicle"
    );
    vm.eval("globalThis.r = undefined; try { /a{2,1}/ } catch (e) { r = e }")
        .unwrap();
    assert!(eval_bool(&mut vm, "r !== undefined"));
}

/// The vehicle is a class: `op_define_computed_accessor`'s only producer is
/// a class element (`compiler/expr_class.rs`); an object literal's computed
/// accessor does not reach it.  The key object is built outside the class
/// body: a method literal inside a class element's computed key does not
/// compile today ("no function scope found for span").
#[test]
fn rl_computed_accessor_key_error_is_catchable() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = undefined; globalThis.bad = { toString() { throw 1 } }; \
         try { (class { get [bad]() {} }) } catch (e) { r = e }",
    )
    .unwrap();
    assert!(eval_bool(&mut vm, "r === 1"));

    // With the injection on the key's `toString`.
    vm.eval("globalThis.k = { toString() { return 'a' } }; r = undefined;")
        .unwrap();
    let body = "try { (class { get [k]() {} }) } catch (e) { r = e }";
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval(body).unwrap();
    });
    {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval(body).unwrap();
        assert!(armed.fired());
    }
    assert!(eval_bool(
        &mut vm,
        "r !== undefined && r.name === 'RangeError'"
    ));
}
