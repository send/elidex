//! D-16: a failed internal reaction step settles its owner (§5.5) (see the
//! parent module for the shared helpers).

use super::*;

// ── D-16: a failed internal reaction step settles its owner (§5.5) ──────────
//
// Each cell's dry run is the same body on an identical second setup; the
// step the cell arms is the body's last check of its kind (or, where the
// body has a later sibling step, the one before it), so `n` is the dry
// run's count (or one less).  The owners' states are read from Rust, so
// the cells add no handler calls after the armed step.
//
// The report of an owner already final (§5.5 "An owner already final") is
// pinned by the test-only `report_exception` counter
// (`error::report_count`): `rl_combinator_step_failure_after_result_settled_reports`
// and `rl_stream_step_failure_after_close_reports` assert exactly one report
// (M-SINK-FINAL, §7), and the cells whose owner is not final assert none.
// The stderr text itself is not captured (`#11-embedder-diagnostic-channel`).

/// The status of the promise in global `name`, and its result.
fn promise_outcome(
    vm: &mut Vm,
    name: &str,
) -> (super::super::super::value::PromiseStatus, JsValue) {
    use super::super::super::value::ObjectKind;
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
    use super::super::super::value::PromiseStatus;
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
    assert_eq!(eval_str(&mut vm, "String(fin)"), "1", "dry run ran");
    {
        let armed = inject(InjectAt::Entry(EntryKind::Resume, n));
        vm.eval("globalThis.w2 = A2();").unwrap();
        assert!(armed.fired());
    }
    assert_rejected_range_error(&mut vm, "w2");
    assert_eq!(
        eval_str(&mut vm, "String(fin)"),
        "1",
        "the body's finally did not run (P0 umbrella §6 item 5)"
    );
}

/// CP-1 at the reaction job's call of the `AsyncDriverStep` (D-16, owner
/// `AsyncFunction`): the same outcome as the CP-2 cell above, with no report
/// (the owner is not final).
#[test]
fn rl_async_step_call_entry_failure_rejects_wrapper() {
    let mut vm = Vm::new();
    vm.eval(ASYNC_SETUP).unwrap();
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval("globalThis.w1 = A1();").unwrap();
    });
    let ((), reports) = count_reports(|| {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval("globalThis.w2 = A2();").unwrap();
        assert!(armed.fired());
    });
    assert_eq!(reports, 0, "the owner was not final: nothing reported");
    assert_rejected_range_error(&mut vm, "w2");
    assert_eq!(
        eval_str(&mut vm, "String(fin)"),
        "1",
        "the body's finally did not run (the generator stays suspended)"
    );
}

/// D-16, owner `Promise(result)`: fail an element step at CP-1.
/// The penultimate call is race's first element or all's second element
/// (all calls its final resolver after that second step).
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
        let ((), reports) = count_reports(|| {
            let armed = inject(InjectAt::Entry(EntryKind::Call, n - 1));
            vm.eval(&format!("globalThis.res = Promise.{combinator}([p1, p2]);"))
                .unwrap();
            assert!(armed.fired(), "{combinator}: armed");
        });
        assert_eq!(reports, 0, "{combinator}: the owner was not final");
        assert_rejected_range_error(&mut vm, "res");
    }
}

/// `p2`'s element step fails after the race's result settled with `p1`'s
/// value: the gate answers `AlreadyFinal` and the error goes to the report
/// (exactly one `report_exception`); the result keeps `p1`'s value.
#[test]
fn rl_combinator_step_failure_after_result_settled_reports() {
    use super::super::super::value::PromiseStatus;
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.p1 = Promise.resolve(1); globalThis.p2 = Promise.resolve(2); \
         globalThis.q1 = Promise.resolve(1); globalThis.q2 = Promise.resolve(2);",
    )
    .unwrap();
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval("globalThis.d = Promise.race([q1, q2]);").unwrap();
    });
    let ((), reports) = count_reports(|| {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval("globalThis.res = Promise.race([p1, p2]);").unwrap();
        assert!(armed.fired());
    });
    assert_eq!(reports, 1, "the already-final owner's error is reported");
    let (status, value) = promise_outcome(&mut vm, "res");
    assert!(matches!(status, PromiseStatus::Fulfilled), "got {status:?}");
    assert!(
        matches!(value, JsValue::Number(v) if v == 1.0),
        "got {value:?}"
    );
}

/// The start step fails after `start` closed the stream: `fail_step`'s gate
/// (`error_stream` on a non-readable stream) answers `AlreadyFinal`; the
/// error is reported (exactly one `report_exception`); the stream stays closed.
#[cfg(feature = "engine")]
#[test]
fn rl_stream_step_failure_after_close_reports() {
    let mut vm = Vm::new();
    let src = "({ start(c) { c.close(); return Promise.resolve(); } })";
    let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
        vm.eval(&format!("globalThis.s1 = new ReadableStream({src});"))
            .unwrap();
    });
    let ((), reports) = count_reports(|| {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval(&format!("globalThis.s2 = new ReadableStream({src});"))
            .unwrap();
        assert!(armed.fired());
    });
    assert_eq!(reports, 1, "the already-final owner's error is reported");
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
    let ((), reports) = count_reports(|| {
        let armed = inject(InjectAt::Entry(EntryKind::Call, n));
        vm.eval("globalThis.rp = rb.read();").unwrap();
        assert!(armed.fired(), "pull: armed");
    });
    assert_eq!(reports, 0, "pull: the owner was not final");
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

#[test]
fn for_await_close_keeps_the_throw_over_any_error_of_return() {
    for body in [
        "it[Symbol.asyncIterator]=function(){return this}; for await(const x of it) throw 5",
        "it[Symbol.iterator]=function(){return this}; it.next=()=>({value:Promise.reject(5)}); for await(const x of it) break",
    ] {
        let mut vm=Vm::new();
        let limit=vm.inner.create_native_function("limit",|_,_,_|Err(VmError::resource_limit()));
        vm.set_global("limit",JsValue::Object(limit));
        vm.eval(&format!(r"
            async function f(close) {{
                const it={{next(){{return {{value:1}}}},return:close}};
                {body}
            }}
            globalThis.limited=f(limit);
            globalThis.control=f(()=>{{throw new RangeError('script')}});
        ")).unwrap();
        for name in ["limited", "control"] {
            let (status, value) = promise_outcome(&mut vm, name);
            assert!(matches!(status, super::super::super::value::PromiseStatus::Rejected));
            assert_eq!(value.as_number(), Some(5.0), "{name}");
        }
    }
}
