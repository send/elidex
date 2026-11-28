//! P0a-1 cells (`docs/plans/2026-11-vm-stack-safety-guard-p0a1.md` §6): the
//! resource-limit error's identity, the choke-point checks' placement, the
//! `Vm::eval` boundary (D-13), the catchability fixes B-1 / B-2 and the
//! internal-reaction sink (D-16).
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

    // `call_construct_native`: `new Promise(executor)` runs the executor,
    // which counts.
    let promise = eval_object(&mut vm, "Promise");
    let executor = JsValue::Object(eval_object(&mut vm, "(function () { n++; })"));
    let n = dry_run(call_kind, || {
        vm.inner
            .call_construct_native(promise, JsValue::Undefined, &[executor], promise)
            .unwrap();
    });
    vm.eval("n = 0;").unwrap();
    {
        let _armed = inject(InjectAt::Entry(EntryKind::Call, 1));
        assert_resource_limit(
            vm.inner
                .call_construct_native(promise, JsValue::Undefined, &[executor], promise),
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

/// A VM bound to a fresh session and document (boxed, so the bound
/// pointers stay put while the tuple moves).
#[cfg(feature = "engine")]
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
        super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    (vm, session, dom, doc)
}

#[cfg(feature = "engine")]
mod wasm {
    use super::super::tests_wasm::ANSWER_MODULE_BYTES_JS;
    use super::*;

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

    #[cfg(feature = "engine")]
    boundary::script_engine_eval_compile_half();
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

// ── D-16: a failed internal reaction step settles its owner (§5.5) ──────────
//
// Each cell's dry run is the same body on an identical second setup; the
// step the cell arms is the body's last check of its kind (or, where the
// body has a later sibling step, the one before it), so `n` is the dry
// run's count (or one less).  The owners' states are read from Rust, so
// the cells add no handler calls after the armed step.
//
// The stderr report of an owner already final (§5.5 "An owner already
// final") is not observable from a cell (§9 item 4; stages 2 and 3a): the
// report half of `rl_combinator_step_failure_after_result_settled_reports`
// and `rl_stream_step_failure_after_close_reports` is **not pinned**
// (M-SINK-FINAL, §7).  Those cells pin that the owner's state stays correct.

/// The status of the promise in global `name`, and its result.
fn promise_outcome(vm: &mut Vm, name: &str) -> (super::super::value::PromiseStatus, JsValue) {
    use super::super::value::ObjectKind;
    let Some(JsValue::Object(id)) = vm.get_global(name) else {
        panic!("global {name} is not an object");
    };
    let ObjectKind::Promise(state) = &vm.inner.get_object(id).kind else {
        panic!("global {name} is not a Promise");
    };
    (state.status, state.result)
}

/// The promise in global `name` is rejected with a `RangeError`.
fn assert_rejected_range_error(vm: &mut Vm, name: &str) {
    use super::super::value::PromiseStatus;
    let (status, reason) = promise_outcome(vm, name);
    assert!(
        matches!(status, PromiseStatus::Rejected),
        "{name}: expected Rejected, got {status:?}"
    );
    vm.set_global("__reason", reason);
    assert!(
        eval_bool(vm, "__reason instanceof RangeError"),
        "{name}: the reason is a RangeError"
    );
}

/// An async function with an `await` inside `try … finally`; the cell's
/// two instances are `A1` (dry run) and `A2` (armed).
const ASYNC_SETUP: &str = "globalThis.fin = 0; \
     globalThis.A1 = async function () { try { await null; } finally { fin++ } }; \
     globalThis.A2 = async function () { try { await null; } finally { fin++ } }";

/// CP-2 at the step's resume: `drive_async_coroutine`'s `Err` arm.  The step
/// is the body's last resume (the first is the initial drive).
#[test]
fn rl_async_step_entry_failure_rejects_wrapper() {
    let mut vm = Vm::new();
    vm.eval(ASYNC_SETUP).unwrap();
    let n = dry_run(CheckKind::Entry(EntryKind::Resume), || {
        vm.eval("globalThis.w1 = A1();").unwrap();
    });
    assert!(n >= 2, "the dry run reached the step's resume");
    assert_eq!(eval_string(&mut vm, "String(fin)"), "1", "dry run ran");
    {
        let armed = inject(InjectAt::Entry(EntryKind::Resume, n));
        vm.eval("globalThis.w2 = A2();").unwrap();
        assert!(armed.fired());
    }
    assert_rejected_range_error(&mut vm, "w2");
    assert_eq!(
        eval_string(&mut vm, "String(fin)"),
        "1",
        "the body's finally did not run (P0 umbrella §6 item 5)"
    );
}

/// CP-1 at the reaction job's call of the `AsyncDriverStep` (D-16, owner
/// `AsyncFunction`): the same outcome as the CP-2 cell above.  "Nothing on
/// stderr from the reaction job" is not observable here (not pinned).
#[test]
fn rl_async_step_call_entry_failure_rejects_wrapper() {
    let mut vm = Vm::new();
    vm.eval(ASYNC_SETUP).unwrap();
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval("globalThis.w1 = A1();").unwrap();
    });
    {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval("globalThis.w2 = A2();").unwrap();
        assert!(armed.fired());
    }
    assert_rejected_range_error(&mut vm, "w2");
    assert_eq!(
        eval_string(&mut vm, "String(fin)"),
        "1",
        "the body's finally did not run (the generator stays suspended)"
    );
}

/// D-16, owner `Promise(result)`: `p1`'s element step fails at its CP-1;
/// `p2`'s step is the body's last call, so `p1`'s is the one before it.
#[test]
fn rl_combinator_step_entry_failure_rejects_result() {
    for combinator in ["all", "race"] {
        let mut vm = Vm::new();
        vm.eval(
            "globalThis.p1 = Promise.resolve(1); globalThis.p2 = Promise.resolve(2); \
             globalThis.q1 = Promise.resolve(1); globalThis.q2 = Promise.resolve(2);",
        )
        .unwrap();
        let dry = format!("globalThis.d = Promise.{combinator}([q1, q2]);");
        let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
            vm.eval(&dry).unwrap();
        });
        assert!(
            n >= 2,
            "{combinator}: the dry run reached both element steps"
        );
        {
            let armed = inject(InjectAt::Entry(EntryKind::Call, n - 1));
            vm.eval(&format!("globalThis.res = Promise.{combinator}([p1, p2]);"))
                .unwrap();
            assert!(armed.fired(), "{combinator}: armed");
        }
        assert_rejected_range_error(&mut vm, "res");
    }
}

/// `p2`'s element step fails after the race's result settled with `p1`'s
/// value: the gate answers `AlreadyFinal` and the error goes to the report
/// (not pinned, see above); the result keeps `p1`'s value.
#[test]
fn rl_combinator_step_failure_after_result_settled_reports() {
    use super::super::value::PromiseStatus;
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.p1 = Promise.resolve(1); globalThis.p2 = Promise.resolve(2); \
         globalThis.q1 = Promise.resolve(1); globalThis.q2 = Promise.resolve(2);",
    )
    .unwrap();
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval("globalThis.d = Promise.race([q1, q2]);").unwrap();
    });
    {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval("globalThis.res = Promise.race([p1, p2]);").unwrap();
        assert!(armed.fired());
    }
    let (status, value) = promise_outcome(&mut vm, "res");
    assert!(matches!(status, PromiseStatus::Fulfilled), "got {status:?}");
    assert!(
        matches!(value, JsValue::Number(v) if v == 1.0),
        "got {value:?}"
    );
}

/// The start step fails after `start` closed the stream: `fail_step`'s gate
/// (`error_stream` on a non-readable stream) answers `AlreadyFinal`; the
/// report is not pinned (see above); the stream stays closed.
#[cfg(feature = "engine")]
#[test]
fn rl_stream_step_failure_after_close_reports() {
    let mut vm = Vm::new();
    let src = "({ start(c) { c.close(); return Promise.resolve(); } })";
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval(&format!("globalThis.s1 = new ReadableStream({src});"))
            .unwrap();
    });
    {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval(&format!("globalThis.s2 = new ReadableStream({src});"))
            .unwrap();
        assert!(armed.fired());
    }
    vm.eval("globalThis.done = undefined; s2.getReader().read().then(v => { done = v.done });")
        .unwrap();
    assert!(
        eval_bool(&mut vm, "done === true"),
        "the stream stays closed"
    );
}

/// D-16, owners `Stream` (pull, start) and `Promise` (the promise `cancel()`
/// returns).
#[cfg(feature = "engine")]
#[test]
fn rl_stream_pull_step_entry_failure_errors_stream() {
    // Pull: with highWaterMark 0 the start step does not pull; `read()`
    // calls `pull` (one check) and the pull step's call is the body's last.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.mk = () => new ReadableStream( \
           { pull(c) { return Promise.resolve(); } }, { highWaterMark: 0 }); \
         globalThis.ra = mk().getReader(); globalThis.rb = mk().getReader();",
    )
    .unwrap();
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval("globalThis.da = ra.read();").unwrap();
    });
    {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval("globalThis.rp = rb.read();").unwrap();
        assert!(armed.fired(), "pull: armed");
    }
    assert_rejected_range_error(&mut vm, "rp");
    vm.eval("globalThis.rc = rb.closed;").unwrap();
    assert_rejected_range_error(&mut vm, "rc");

    // Start: the start step's call is the body's last.
    let mut vm = Vm::new();
    let src = "({ start() { return Promise.resolve(); } })";
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval(&format!("globalThis.s1 = new ReadableStream({src});"))
            .unwrap();
    });
    {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval(&format!("globalThis.s2 = new ReadableStream({src});"))
            .unwrap();
        assert!(armed.fired(), "start: armed");
    }
    vm.eval("globalThis.rp = s2.getReader().read();").unwrap();
    assert_rejected_range_error(&mut vm, "rp");

    // Cancel: the source's `cancel` is one check, the cancel step's call the
    // body's last.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.mk = () => new ReadableStream({ cancel() { return Promise.resolve(); } }); \
         globalThis.s1 = mk(); globalThis.s2 = mk();",
    )
    .unwrap();
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval("globalThis.c1 = s1.cancel();").unwrap();
    });
    {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval("globalThis.cp = s2.cancel();").unwrap();
        assert!(armed.fired(), "cancel: armed");
    }
    assert_rejected_range_error(&mut vm, "cp");
}

// ── The engine boundary (§4.5): D-14, BC-1…BC-3 ─────────────────────────────

#[cfg(feature = "engine")]
mod boundary {
    use elidex_ecs::{Attributes, EcsDom, Entity};
    use elidex_script_session::event_dispatch::{script_dispatch_event, DispatchEvent};
    use elidex_script_session::{
        EvalResult, EventListeners, ListenerId, ScriptContext, ScriptEngine, ScriptFailure,
        SessionCore,
    };

    use super::*;
    use crate::engine::ElidexJsEngine;
    use crate::tests_engine_common::with_bound_ctx;

    /// An engine, a session and a document with one `<button>` target in it.
    fn fixture() -> (ElidexJsEngine, SessionCore, EcsDom, Entity, Entity) {
        let engine = ElidexJsEngine::new();
        let session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let target = dom.create_element_ownerless_fixture("button", Attributes::default());
        assert!(dom.append_child(doc, target));
        (engine, session, dom, doc, target)
    }

    fn global_number(engine: &mut ElidexJsEngine, name: &str) -> f64 {
        match engine.vm().get_global(name) {
            Some(JsValue::Number(n)) => n,
            other => panic!("expected a number in {name}, got {other:?}"),
        }
    }

    /// The target's listener ids, in registration order.
    fn listener_ids(engine: &mut ElidexJsEngine, target: Entity) -> Vec<ListenerId> {
        let dom = engine.bound_dom_mut().expect("bound");
        let listeners = dom
            .world()
            .get::<&EventListeners>(target)
            .expect("the target has listeners");
        listeners.ids().collect()
    }

    /// Whether `id` is still registered on `target` (session side) or still
    /// holds its callable (engine side).
    fn listener_present(
        engine: &mut ElidexJsEngine,
        target: Entity,
        id: ListenerId,
    ) -> (bool, bool) {
        let registered = {
            let dom = engine.bound_dom_mut().expect("bound");
            dom.world()
                .get::<&EventListeners>(target)
                .is_ok_and(|l| l.find_entry(id).is_some())
        };
        let callable = engine
            .vm()
            .host_data()
            .expect("HostData installed")
            .get_listener(id)
            .is_some();
        (registered, callable)
    }

    /// A `ScriptEngine` that forwards to the VM engine and records what each
    /// `call_listener` returned, so a cell driving the session loop
    /// (`script_dispatch_event`, which consumes the result) can read it.
    struct Recording<'e> {
        inner: &'e mut ElidexJsEngine,
        calls: Vec<Result<(), ScriptFailure>>,
    }

    impl ScriptEngine for Recording<'_> {
        fn eval(&mut self, source: &str, ctx: &mut ScriptContext<'_>) -> EvalResult {
            self.inner.eval(source, ctx)
        }

        fn call_listener(
            &mut self,
            listener_id: ListenerId,
            event: &mut DispatchEvent,
            current_target: Entity,
            passive: bool,
            is_handler: bool,
            ctx: &mut ScriptContext<'_>,
        ) -> Result<(), ScriptFailure> {
            let r = self.inner.call_listener(
                listener_id,
                event,
                current_target,
                passive,
                is_handler,
                ctx,
            );
            self.calls.push(r);
            r
        }

        fn remove_listener(&mut self, listener_id: ListenerId) {
            self.inner.remove_listener(listener_id);
        }

        fn run_microtasks(&mut self, ctx: &mut ScriptContext<'_>) {
            self.inner.run_microtasks(ctx);
        }

        fn drain_reactions(&mut self, ctx: &mut ScriptContext<'_>) {
            self.inner.drain_reactions(ctx);
        }

        fn drain_timers(&mut self, ctx: &mut ScriptContext<'_>) -> Vec<EvalResult> {
            self.inner.drain_timers(ctx)
        }

        fn bound_dom_mut(&mut self) -> Option<&mut EcsDom> {
            self.inner.bound_dom_mut()
        }
    }

    /// Dispatch `x` at `target` through the session loop; the results of the
    /// listener calls in order.
    fn dispatch_recorded(
        engine: &mut ElidexJsEngine,
        target: Entity,
        ctx: &mut ScriptContext<'_>,
    ) -> Vec<Result<(), ScriptFailure>> {
        let mut rec = Recording {
            inner: engine,
            calls: Vec::new(),
        };
        let mut event = DispatchEvent::new_composed("x", target);
        script_dispatch_event(&mut rec, &mut event, ctx);
        rec.calls
    }

    /// The `ScriptEngine` half of `rl_vm_eval_compile_resource_limit_kind`:
    /// `ElidexJsEngine::eval` keeps the compile channel's kind.
    pub(super) fn script_engine_eval_compile_half() {
        let (mut engine, mut session, mut dom, doc, _target) = fixture();
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
            let n = dry_run(CheckKind::Compile, || {
                let r = ScriptEngine::eval(engine, "1", ctx);
                assert_eq!(r.outcome, Ok(()), "dry run: {:?}", r.error);
            });
            let r = {
                let armed = inject(InjectAt::Compile(n));
                let r = ScriptEngine::eval(engine, "1", ctx);
                assert!(armed.fired());
                r
            };
            assert_eq!(r.outcome, Err(ScriptFailure));
            let msg = r.error.expect("the failed eval carries a message");
            assert!(
                msg.starts_with(&format!("RangeError: {STACK_EXHAUSTED_MSG}")),
                "got {msg}"
            );
        });
    }

    // ── BC-1 / BC-2: `EvalResult::outcome` ─────────────────────────────────

    /// Each failed step crosses `ScriptEngine::eval` / `drain_timers` as
    /// `Err(ScriptFailure)`, with the class first in `error`.
    #[test]
    fn rl_eval_result_outcome_kind() {
        let (mut engine, mut session, mut dom, doc, _target) = fixture();
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
            // A compile-time resource limit.
            let r = {
                let armed = inject(InjectAt::Compile(1));
                let r = ScriptEngine::eval(engine, "1", ctx);
                assert!(armed.fired());
                r
            };
            assert_eq!(r.outcome, Err(ScriptFailure));
            let msg = r.error.expect("message");
            assert!(msg.starts_with("RangeError"), "got {msg}");

            // A script that throws.  The message's class is not asserted:
            // `VmError`'s `Display` prints a thrown value as
            // `Uncaught: uncaught throw`, without the value's class (an open
            // question to the memo's §6 row, raised with stage 2).
            let r = ScriptEngine::eval(engine, "throw new TypeError('x')", ctx);
            assert_eq!(r.outcome, Err(ScriptFailure));
            assert!(r.error.is_some());

            // A completed script.
            let r = ScriptEngine::eval(
                engine,
                "globalThis.t = 0; setTimeout(function () { t++ }, 0);",
                ctx,
            );
            assert_eq!(r.outcome, Ok(()), "{:?}", r.error);
            assert_eq!(r.error, None);

            // A timer callback whose entry hits the limit.
            let results = {
                let armed = inject(InjectAt::Entry(EntryKind::Call, 1));
                let results = ScriptEngine::drain_timers(engine, ctx);
                assert!(armed.fired());
                results
            };
            assert_eq!(results.len(), 1, "one EvalResult per fired callback");
            assert_eq!(results[0].outcome, Err(ScriptFailure));
            let msg = results[0].error.clone().expect("message");
            assert!(msg.starts_with("RangeError"), "got {msg}");
            assert_eq!(global_number(engine, "t"), 0.0, "the callback did not run");
        });
    }

    /// Listeners A (`once`), B (`once`), C; A's entry hits the limit.  First
    /// dispatch: A not run and its call returned `Err(ScriptFailure)` (its
    /// `RangeError` reported: not pinned, §9 item 4), B and C run.  Second:
    /// C only (A and B consumed, DOM §2.9 *inner invoke* step 2.5).
    #[test]
    fn rl_ua_dispatch_once_listener_entry_failure_consumed() {
        let (mut engine, mut session, mut dom, doc, target) = fixture();
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
            let wrapper = engine.vm().inner.create_element_wrapper(target);
            engine.vm().set_global("el", JsValue::Object(wrapper));
            engine
                .vm()
                .eval(
                    "globalThis.a = 0; globalThis.b = 0; globalThis.c = 0; \
                     el.addEventListener('x', function A() { a++ }, { once: true }); \
                     el.addEventListener('x', function B() { b++ }, { once: true }); \
                     el.addEventListener('x', function C() { c++ });",
                )
                .unwrap();
            let ids = listener_ids(engine, target);
            assert_eq!(ids.len(), 3);

            let first = {
                let armed = inject(InjectAt::Entry(EntryKind::Call, 1));
                let calls = dispatch_recorded(engine, target, ctx);
                assert!(armed.fired());
                calls
            };
            assert_eq!(first, vec![Err(ScriptFailure), Ok(()), Ok(())]);
            assert_eq!(global_number(engine, "a"), 0.0, "A not run");
            assert_eq!(global_number(engine, "b"), 1.0);
            assert_eq!(global_number(engine, "c"), 1.0);
            assert_eq!(listener_present(engine, target, ids[0]), (false, false));

            let second = dispatch_recorded(engine, target, ctx);
            assert_eq!(second, vec![Ok(())], "C only");
            assert_eq!(global_number(engine, "a"), 0.0);
            assert_eq!(global_number(engine, "b"), 1.0);
            assert_eq!(global_number(engine, "c"), 2.0);
        });
    }

    // ── D-14: the session loop's `call_listener` ────────────────────────────

    /// A `once` listener that throws is consumed by the throw: removed before
    /// the call (DOM §2.9 *inner invoke* step 2.5), its callable dropped after
    /// it, and the error reported (step 2.13.1; the stderr report is not
    /// pinned, §9 item 4).
    #[test]
    fn rl_ua_dispatch_once_listener_threw_is_removed() {
        let (mut engine, mut session, mut dom, doc, target) = fixture();
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
            let wrapper = engine.vm().inner.create_element_wrapper(target);
            engine.vm().set_global("el", JsValue::Object(wrapper));
            engine
                .vm()
                .eval(
                    "globalThis.a = 0; globalThis.c = 0; \
                     el.addEventListener('x', function A() { a++; throw 1 }, { once: true }); \
                     el.addEventListener('x', function C() { c++ });",
                )
                .unwrap();
            let ids = listener_ids(engine, target);
            assert_eq!(ids.len(), 2);
            let a_id = ids[0];

            let calls = dispatch_recorded(engine, target, ctx);
            assert_eq!(
                calls,
                vec![Err(ScriptFailure), Ok(())],
                "A's throw crosses as Err"
            );

            assert_eq!(global_number(engine, "a"), 1.0, "A ran once");
            assert_eq!(global_number(engine, "c"), 1.0, "C ran after A threw");
            assert_eq!(
                listener_present(engine, target, a_id),
                (false, false),
                "A is gone and its callable dropped"
            );

            assert_eq!(dispatch_recorded(engine, target, ctx), vec![Ok(())]);
            assert_eq!(global_number(engine, "a"), 1.0, "A is not run again");
            assert_eq!(global_number(engine, "c"), 2.0);
        });
    }

    /// A bound native `once` listener whose second callee hits the limit: the
    /// first callee's effect stands, the listener is consumed, and it is not
    /// re-run (D-P0-2).  Entries: the listener, `h`, `h`.
    #[test]
    fn rl_bound_native_once_listener_consumed_not_rerun() {
        let (mut engine, mut session, mut dom, doc, target) = fixture();
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
            let wrapper = engine.vm().inner.create_element_wrapper(target);
            engine.vm().set_global("el", JsValue::Object(wrapper));
            engine
                .vm()
                .eval(
                    "globalThis.c = 0; function h() { c++ } \
                     el.addEventListener('x', [].forEach.bind([1, 2], h), { once: true });",
                )
                .unwrap();
            let ids = listener_ids(engine, target);
            assert_eq!(ids.len(), 1);

            let calls = {
                let armed = inject(InjectAt::Entry(EntryKind::Call, 3));
                let calls = dispatch_recorded(engine, target, ctx);
                assert!(armed.fired());
                calls
            };
            assert_eq!(calls, vec![Err(ScriptFailure)], "the error is surfaced");
            assert_eq!(
                global_number(engine, "c"),
                1.0,
                "the first h ran, the second did not"
            );
            assert_eq!(
                listener_present(engine, target, ids[0]),
                (false, false),
                "the listener is consumed (step 2.5 stands)"
            );

            assert_eq!(
                dispatch_recorded(engine, target, ctx),
                vec![],
                "no listener left"
            );
            assert_eq!(global_number(engine, "c"), 1.0, "not re-run");
        });
    }

    // ── BC-3: the traversal filter ──────────────────────────────────────────

    const TREE: &str = "globalThis.root = document.createElement('div'); \
                        globalThis.first = document.createElement('section'); \
                        root.appendChild(first); \
                        root.appendChild(document.createElement('aside')); \
                        globalThis.r = undefined;";

    /// The filter's call hits the limit: the step throws `RangeError`, writes
    /// nothing (`currentNode` unchanged) and unsets the active flag, so the
    /// next step runs the filter again (DOM §6 *filter* step 6).
    #[test]
    fn rl_tree_walker_filter_entry_failure_kind() {
        let (mut vm, _session, _dom, _doc) = bound_vm();
        vm.eval(TREE).unwrap();
        vm.eval(
            "globalThis.f = { acceptNode() { return 1 } }; \
             globalThis.w = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT, f); \
             globalThis.cur = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT, f);",
        )
        .unwrap();
        let body = "try { cur.nextNode() } catch (e) { r = e.name }";
        // Dry run on a second walker over the same tree: the filter's call is
        // the body's last Call check.
        let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
            vm.eval(body).unwrap();
        });
        vm.eval("cur = w; r = undefined;").unwrap();
        {
            let armed = inject(InjectAt::Entry(EntryKind::Call, n));
            vm.eval(body).unwrap();
            assert!(armed.fired());
        }
        assert_eq!(eval_string(&mut vm, "r"), "RangeError");
        assert!(
            eval_bool(&mut vm, "w.currentNode === root"),
            "currentNode unchanged"
        );
        assert!(
            eval_bool(&mut vm, "w.nextNode() === first"),
            "the active flag was unset: the next step runs the filter"
        );
        vm.unbind();
    }

    /// A filter that throws: the step rethrows the value, never returns
    /// `null` (the null arms removed by §4.5), for both traversal protos.
    #[test]
    fn rl_tree_walker_filter_throw_propagates_not_null() {
        let (mut vm, _session, _dom, _doc) = bound_vm();
        vm.eval(TREE).unwrap();
        vm.eval(
            "globalThis.f = { acceptNode() { throw 1 } }; \
             try { document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT, f).nextNode(); \
                   r = 'returned' } catch (e) { r = e }",
        )
        .unwrap();
        assert!(
            eval_bool(&mut vm, "r === 1"),
            "TreeWalker: the thrown value"
        );
        vm.eval(
            "r = undefined; \
             try { document.createNodeIterator(root, NodeFilter.SHOW_ELEMENT, f).nextNode(); \
                   r = 'returned' } catch (e) { r = e }",
        )
        .unwrap();
        assert!(
            eval_bool(&mut vm, "r === 1"),
            "NodeIterator: the thrown value"
        );
        vm.unbind();
    }

    // ── D-15: the `unhandledrejection` loop ─────────────────────────────────

    /// Listeners A (`once`), B (`once`), C on the document for
    /// `unhandledrejection`; A's entry hits the limit at the checkpoint's
    /// dispatch.  First rejection: A not run (its `RangeError` reported: not
    /// pinned, §9 item 4), B and C run.  Second: C only (A and B consumed,
    /// DOM §2.9 *inner invoke* step 2.5).
    #[test]
    fn rl_unhandledrejection_once_listener_entry_failure_consumed() {
        let (mut engine, mut session, mut dom, doc, _target) = fixture();
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _ctx| {
            // Dry run with no listener: the body's own Call checks up to the
            // checkpoint's dispatch (which, with no listener, calls nothing).
            // A's call is the next one.
            let ((), before) = count(CheckKind::Entry(EntryKind::Call), || {
                engine.vm().eval("Promise.reject(0)").unwrap();
            });
            engine
                .vm()
                .eval(
                    "globalThis.a = 0; globalThis.b = 0; globalThis.c = 0; \
                     document.addEventListener('unhandledrejection', \
                       function A() { a++ }, { once: true }); \
                     document.addEventListener('unhandledrejection', \
                       function B() { b++ }, { once: true }); \
                     document.addEventListener('unhandledrejection', function C() { c++ });",
                )
                .unwrap();
            let ids = listener_ids(engine, doc);
            assert_eq!(ids.len(), 3);

            {
                let armed = inject(InjectAt::Entry(EntryKind::Call, before + 1));
                engine.vm().eval("Promise.reject(1)").unwrap();
                assert!(armed.fired());
            }
            assert_eq!(global_number(engine, "a"), 0.0, "A not run");
            assert_eq!(global_number(engine, "b"), 1.0, "B ran after A failed");
            assert_eq!(global_number(engine, "c"), 1.0, "C ran after A failed");
            assert_eq!(
                listener_present(engine, doc, ids[0]),
                (false, false),
                "A is consumed"
            );

            engine.vm().eval("Promise.reject(2)").unwrap();
            assert_eq!(global_number(engine, "a"), 0.0, "A not run");
            assert_eq!(global_number(engine, "b"), 1.0, "B consumed");
            assert_eq!(global_number(engine, "c"), 2.0, "C only");
        });
    }

    /// A `once` `unhandledrejection` listener that throws: removed before the
    /// call, its callable dropped after it, the next listener still runs, and
    /// the error is reported (not swallowed; the stderr report is not pinned,
    /// §9 item 4).
    #[test]
    fn rl_unhandledrejection_once_listener_threw_is_removed() {
        let (mut engine, mut session, mut dom, doc, _target) = fixture();
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _ctx| {
            engine
                .vm()
                .eval(
                    "globalThis.a = 0; globalThis.c = 0; \
                     document.addEventListener('unhandledrejection', \
                       function A() { a++; throw 1 }, { once: true }); \
                     document.addEventListener('unhandledrejection', function C() { c++ });",
                )
                .unwrap();
            let ids = listener_ids(engine, doc);
            assert_eq!(ids.len(), 2);

            engine.vm().eval("Promise.reject(1)").unwrap();
            assert_eq!(global_number(engine, "a"), 1.0, "A ran once");
            assert_eq!(global_number(engine, "c"), 1.0, "C ran after A threw");
            assert_eq!(
                listener_present(engine, doc, ids[0]),
                (false, false),
                "A is gone and its callable dropped"
            );

            engine.vm().eval("Promise.reject(2)").unwrap();
            assert_eq!(global_number(engine, "a"), 1.0, "A is not run again");
            assert_eq!(global_number(engine, "c"), 2.0);
        });
    }

    // ── §4.2 "The async start" ──────────────────────────────────────────────

    /// A `once` async listener whose initial drive hits the limit (CP-2):
    /// `call_listener` returns `Ok(())` (the call returned the wrapper), A is
    /// consumed, its body did not run, and the wrapper rejects with the
    /// `RangeError`, which reaches `unhandledrejection` (D-15's loop).
    ///
    /// §9 item 6: the session loop runs a microtask checkpoint after each
    /// listener (`script_dispatch_event_core`), so the `unhandledrejection`
    /// dispatch runs inside `script_dispatch_event`, before the cell's own
    /// checkpoint; the cell reads `r` right after the dispatch and also reads
    /// the wrapper's state directly (`e.promise`: rejected, reason a
    /// `RangeError`).
    #[test]
    fn rl_async_start_entry_failure_rejects_wrapper_once_consumed() {
        use super::super::super::value::{ObjectKind, PromiseStatus};

        let (mut engine, mut session, mut dom, doc, target) = fixture();
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
            let wrapper = engine.vm().inner.create_element_wrapper(target);
            engine.vm().set_global("el", JsValue::Object(wrapper));
            engine
                .vm()
                .eval(
                    "globalThis.c = 0; globalThis.r = undefined; globalThis.p = undefined; \
                     async function A() { c++ } \
                     el.addEventListener('x', A, { once: true }); \
                     document.addEventListener('unhandledrejection', \
                       e => { r = e.reason.name; p = e.promise });",
                )
                .unwrap();
            let ids = listener_ids(engine, target);
            assert_eq!(ids.len(), 1);

            let first = {
                let armed = inject(InjectAt::Entry(EntryKind::Resume, 1));
                let calls = dispatch_recorded(engine, target, ctx);
                assert!(armed.fired());
                calls
            };
            assert_eq!(first, vec![Ok(())], "the call returned the wrapper");
            assert_eq!(
                eval_string(engine.vm(), "String(r)"),
                "RangeError",
                "the rejection reached unhandledrejection inside the dispatch"
            );
            ScriptEngine::run_microtasks(engine, ctx);
            assert_eq!(global_number(engine, "c"), 0.0, "A's body did not run");
            assert_eq!(listener_present(engine, target, ids[0]), (false, false));

            let JsValue::Object(p) = engine.vm().get_global("p").expect("p") else {
                panic!("e.promise is the wrapper object");
            };
            let ObjectKind::Promise(state) = &engine.vm().inner.get_object(p).kind else {
                panic!("the wrapper is a Promise");
            };
            assert!(matches!(state.status, PromiseStatus::Rejected));
            let reason = state.result;
            engine.vm().set_global("pr", reason);
            assert!(
                eval_bool(engine.vm(), "pr instanceof RangeError"),
                "the wrapper's reason is a RangeError"
            );

            assert_eq!(dispatch_recorded(engine, target, ctx), vec![], "A is gone");
            assert_eq!(global_number(engine, "c"), 0.0, "A not run");
        });
    }
}
