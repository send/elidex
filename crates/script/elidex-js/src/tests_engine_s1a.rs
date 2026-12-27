//! S1a (boa→VM cutover): `ElidexJsEngine` shell-facing engine — the
//! BATCH-BIND bracket primitive + the `scripts_allowed` eval gate +
//! per-callback `drain_timers` results.
//!
//! These drive the `ScriptEngine` trait through the engine's own batch
//! bracket (`bind`/`unbind` / `with_bound`), mirroring how the shell will
//! drive the VM at S5.  See `memory/boa-vm-cutover-s1-plan.md` §2/§6/§7.

#![cfg(feature = "engine")]

use elidex_ecs::{EcsDom, Entity};
use elidex_script_session::{HostDriver, ScriptContext, ScriptEngine, SessionCore};

use crate::engine::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;
use crate::vm::value::JsValue;

/// Construct an unbound engine + session + dom with a fresh `document_root`,
/// matching `tests_dispatch_integration::fresh_unbound`.
fn fresh_unbound() -> (ElidexJsEngine, SessionCore, EcsDom, Entity) {
    let engine = ElidexJsEngine::new();
    let session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    (engine, session, dom, doc)
}

/// Read a `globalThis.<name> === true` sentinel a script was meant to set.
fn global_true(engine: &mut ElidexJsEngine, name: &str) -> bool {
    matches!(engine.vm().get_global(name), Some(JsValue::Boolean(true)))
}

/// Open the engine's batch bracket for a test.
///
/// [`ElidexJsEngine::bind`] is `unsafe` (it stores raw pointers into `ctx`
/// until `unbind`); every test here upholds the contract — it keeps `ctx` alive
/// for the bracket and never touches `ctx.session`/`ctx.dom` directly while
/// bound, driving the VM only through the bound engine.
#[allow(unsafe_code)]
fn bind_engine(engine: &mut ElidexJsEngine, ctx: &mut ScriptContext<'_>) {
    // SAFETY: see fn doc — the bracket stays open until the paired `unbind`,
    // and no test body aliases `ctx.session`/`ctx.dom` while bound.
    unsafe { engine.bind(ctx) }
}

#[test]
fn eval_runs_when_unsandboxed() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    let r = ScriptEngine::eval(&mut engine, "globalThis.ran = true;", &mut ctx);
    assert!(r.outcome.is_ok());
    assert!(global_true(&mut engine, "ran"));
}

#[test]
fn eval_gate_silent_success_when_scripts_disabled() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    // A sandboxed document WITHOUT `allow-scripts` → scripting is disabled
    // (HTML §8.1.3.4); `run a classic script` (§8.1.4.4) is a silent no-op.
    engine
        .vm()
        .host_data()
        .expect("host data installed")
        .set_sandbox_flags(elidex_plugin::SandboxingFlagSet::all_represented());
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    let r = ScriptEngine::eval(&mut engine, "globalThis.ran = true;", &mut ctx);
    assert!(
        r.outcome.is_ok(),
        "scripting-disabled eval is a silent success, not an error"
    );
    assert!(
        !global_true(&mut engine, "ran"),
        "the script must NOT run when scripting is disabled"
    );
}

#[test]
fn eval_runs_when_sandbox_grants_allow_scripts() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    engine
        .vm()
        .host_data()
        .expect("host data installed")
        .set_sandbox_flags(elidex_plugin::parse_sandboxing_directive("allow-scripts"));
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    let r = ScriptEngine::eval(&mut engine, "globalThis.ran = true;", &mut ctx);
    assert!(r.outcome.is_ok());
    assert!(
        global_true(&mut engine, "ran"),
        "allow-scripts re-enables scripting"
    );
}

#[test]
fn bracket_allows_dom_touching_eval() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    // The batch bracket binds the VM; a DOM-reading script then resolves
    // `document` against the bound `EcsDom`.
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "globalThis.hasDoc = (typeof document === 'object' && document !== null);",
        &mut ctx,
    );
    engine.unbind();
    assert!(r.outcome.is_ok());
    assert!(global_true(&mut engine, "hasDoc"));
}

#[test]
fn drain_timers_returns_one_result_per_callback() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    // One callback succeeds, one throws — drain_timers must surface BOTH as
    // distinct `EvalResult`s (the per-callback split, plan §7c).
    let _ = ScriptEngine::eval(
        &mut engine,
        "globalThis.ticks = 0;
         setTimeout(function () { globalThis.ticks += 1; }, 0);
         setTimeout(function () { throw new Error('boom'); }, 0);",
        &mut ctx,
    );
    let results = ScriptEngine::drain_timers(&mut engine, &mut ctx);
    engine.unbind();

    assert_eq!(results.len(), 2, "one EvalResult per fired callback");
    assert!(
        results.iter().any(|r| r.outcome.is_ok()),
        "the non-throwing callback reports success"
    );
    assert!(
        results
            .iter()
            .any(|r| r.outcome.is_err() && r.error.is_some()),
        "the throwing callback reports an error"
    );
    assert!(
        matches!(engine.vm().get_global("ticks"), Some(JsValue::Number(n)) if n == 1.0),
        "the ok callback's side-effect ran exactly once"
    );
}

#[test]
#[allow(unsafe_code)]
fn drain_timers_settles_tasks_enqueued_by_timer_callbacks() {
    // Codex PR327 R4 (boa parity): boa runs each ready timer through `eval()`,
    // which drains same-window tasks + CE reactions per callback; the VM fires
    // via the call path, so `drain_timers` must settle those queues itself. A
    // timer callback that calls `window.postMessage` enqueues a task; the
    // `message` listener must observe it within the timer turn — read via
    // `get_global` (NOT `eval`, which would self-drain and mask the gap).
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let _ = ScriptEngine::eval(
        &mut engine,
        "globalThis.msg = 0;
         window.addEventListener('message', function (e) { globalThis.msg = e.data; });
         setTimeout(function () { window.postMessage(7, '*'); }, 0);",
        &mut ctx,
    );
    // The timer has not fired yet → nothing posted.
    assert!(
        matches!(engine.vm().get_global("msg"), Some(JsValue::Number(n)) if n == 0.0),
        "no message before the timer fires"
    );

    let _ = ScriptEngine::drain_timers(&mut engine, &mut ctx);
    engine.unbind();

    assert!(
        matches!(engine.vm().get_global("msg"), Some(JsValue::Number(n)) if n == 7.0),
        "drain_timers must settle same-window tasks the timer callback enqueued (boa parity)"
    );
}

#[test]
#[allow(unsafe_code)]
fn drain_timers_delivers_prior_timer_tasks_before_next_callback() {
    // Codex PR327 R7 (Ihvwj): boa runs each ready timer through `eval`, which
    // drains that callback's queued tasks BEFORE the next callback; the VM must
    // match (per-timer, not once-after-the-whole-batch). Timer 1 `postMessage`s;
    // timer 2 must observe the delivered message. Read via globals (no `eval`
    // self-drain). With a once-at-end drain, timer 2 would see `gotMsg == false`.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let _ = ScriptEngine::eval(
        &mut engine,
        "globalThis.gotMsg = false; globalThis.timer2SawMsg = false;
         window.addEventListener('message', function () { globalThis.gotMsg = true; });
         setTimeout(function () { window.postMessage(1, '*'); }, 0);
         setTimeout(function () { globalThis.timer2SawMsg = globalThis.gotMsg; }, 0);",
        &mut ctx,
    );
    let _ = ScriptEngine::drain_timers(&mut engine, &mut ctx);
    engine.unbind();
    assert!(
        matches!(
            engine.vm().get_global("timer2SawMsg"),
            Some(JsValue::Boolean(true))
        ),
        "the 2nd timer must observe the 1st timer's postMessage (per-timer drain, boa parity)"
    );
}

#[test]
#[allow(unsafe_code)]
fn drain_timers_settles_abort_listener_work_before_next_timer() {
    // Codex PR327 R8 (IiWhS): an `AbortSignal.timeout` abort dispatch runs JS
    // (its `abort` listeners), so its queued work must settle before a same-tick
    // user timer — the abort fire gets the same per-fire checkpoint a user
    // callback gets, not just the once-at-end drain. The signal is created first
    // (earlier deadline → fires first); its abort listener `postMessage`s; the
    // later `setTimeout` must observe the delivered message.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let _ = ScriptEngine::eval(
        &mut engine,
        "globalThis.gotMsg = false; globalThis.timerSawMsg = false;
         window.addEventListener('message', function () { globalThis.gotMsg = true; });
         var sig = AbortSignal.timeout(0);
         sig.addEventListener('abort', function () { window.postMessage(1, '*'); });
         setTimeout(function () { globalThis.timerSawMsg = globalThis.gotMsg; }, 0);",
        &mut ctx,
    );
    let _ = ScriptEngine::drain_timers(&mut engine, &mut ctx);
    engine.unbind();
    assert!(
        matches!(
            engine.vm().get_global("timerSawMsg"),
            Some(JsValue::Boolean(true))
        ),
        "the user timer must observe the abort listener's postMessage (per-fire checkpoint on the abort path)"
    );
}

#[test]
#[allow(unsafe_code)]
fn with_bound_runs_then_unbinds() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    // SAFETY: the closure drives the VM only through the bound engine `e`; it
    // never touches `c.session`/`c.dom` directly, so the bracket's raw pointers
    // stay valid (the `with_bound` contract).
    let ok = unsafe {
        engine.with_bound(&mut ctx, |e, c| {
            ScriptEngine::eval(e, "globalThis.inside = true;", c)
                .outcome
                .is_ok()
        })
    };
    assert!(ok, "with_bound returns the closure's value");
    // unbind ran (even though we didn't call it) → a fresh bracket does not
    // trip the non-nesting assert.
    bind_engine(&mut engine, &mut ctx);
    engine.unbind();
    assert!(global_true(&mut engine, "inside"));
}

#[test]
fn drain_timers_excludes_abort_signal_timeout_fires() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    // One user setTimeout callback + one AbortSignal.timeout (an *internal*
    // abort fire, NOT a user callback). drain_timers must surface only the
    // former — the abort fire is excluded from the per-callback results
    // (plan §7c / natives_timer drain doc).
    let _ = ScriptEngine::eval(
        &mut engine,
        "globalThis.sig = AbortSignal.timeout(0);
         setTimeout(function () {}, 0);",
        &mut ctx,
    );
    let results = ScriptEngine::drain_timers(&mut engine, &mut ctx);
    engine.unbind();
    assert_eq!(
        results.len(),
        1,
        "AbortSignal.timeout internal fire is excluded; only the user setTimeout yields an EvalResult"
    );
    assert!(results[0].outcome.is_ok());
}

#[test]
fn drain_reactions_composes_and_is_noop_on_empty_queue() {
    // `drain_reactions` wires to `VmInner::flush_ce_reactions`, whose firing
    // path (connected/disconnected/attributeChanged callbacks) is covered by
    // `tests_custom_elements` via `eval`'s internal flush. S1a is VM-side only,
    // so the shell-mutation → reaction-enqueue path that makes the *trait*
    // `drain_reactions` distinct from `eval`'s flush is exercised at S5
    // integration; here we verify composition + the empty-queue no-op.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let _ = ScriptEngine::eval(
        &mut engine,
        "customElements.define('s1a-el', class extends HTMLElement {});",
        &mut ctx,
    );
    // Empty reaction queue (no pending shell mutation) → clean no-op.
    ScriptEngine::drain_reactions(&mut engine, &mut ctx);
    // Engine stays usable after the drain.
    let after = ScriptEngine::eval(&mut engine, "globalThis.ok = true;", &mut ctx);
    engine.unbind();
    assert!(after.outcome.is_ok());
    assert!(global_true(&mut engine, "ok"));
}

#[test]
#[should_panic(expected = "belongs to another World")]
fn with_bound_refuses_a_second_world() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut second = EcsDom::new();
    let second_doc = second.create_document_root();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |_, _| {});
    with_bound_ctx(
        &mut engine,
        &mut session,
        &mut second,
        second_doc,
        |_, _| {},
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "batch brackets must not nest")]
fn nested_bind_trips_non_reentrancy_assert() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    // Second bind without an intervening unbind → non-re-entrancy violation.
    bind_engine(&mut engine, &mut ctx);
}

/// Bind through `engine.vm()` directly (bypassing `HostDriver::bind`).
///
/// # Safety
///
/// Same contract as `crate::vm::test_helpers::bind_vm`: the caller keeps
/// `session` / `dom` alive and unaliased until the VM is unbound.
#[allow(unsafe_code)]
unsafe fn direct_vm_bind(
    engine: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    doc: Entity,
) {
    // SAFETY: forwarded from this fn's `# Safety` contract.
    unsafe { crate::vm::test_helpers::bind_vm(engine.vm(), session, dom, doc) }
}

#[test]
#[allow(unsafe_code)]
fn direct_vm_bind_counts_as_bound() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    assert!(!engine.vm().is_bound());
    assert!(ScriptEngine::bound_dom_mut(&mut engine).is_none());
    // SAFETY: `session` / `dom` are locals that outlive the bind and nothing
    // else touches them before `engine.unbind()` below; `bound_dom_mut` only
    // reborrows through the bound pointer and drops the borrow at once.
    unsafe { direct_vm_bind(&mut engine, &mut session, &mut dom, doc) };
    assert!(engine.vm().is_bound());
    assert!(ScriptEngine::bound_dom_mut(&mut engine).is_some());
    engine.unbind();
    assert!(!engine.vm().is_bound());
    assert!(ScriptEngine::bound_dom_mut(&mut engine).is_none());
}

/// Regression: a fixture that binds via `engine.vm().bind(..)` and drops
/// `dom`/`session` before `engine` while still bound must not have
/// `ElidexJsEngine::Drop` run `teardown_document` through the dangling
/// pointers. This test asserts nothing a plain `cargo test` can see: on the old
/// code the use-after-free is UB, not a guaranteed fault, and only miri reports
/// it (CI does not run miri). The CI-visible guard of the single bind state is
/// `direct_vm_bind_counts_as_bound`.
#[test]
#[allow(unsafe_code)]
fn drop_with_direct_vm_bind_and_freed_dom_is_sound() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    // SAFETY: deliberately VIOLATES the contract — `dom` / `session` are
    // dropped below while the VM is still bound, leaving non-null dangling
    // pointers. Nothing dereferences them afterwards: `ElidexJsEngine::Drop`
    // only reads their null-ness (`is_bound`) and skips the teardown (the
    // regression under test).
    unsafe { direct_vm_bind(&mut engine, &mut session, &mut dom, doc) };
    drop(dom);
    drop(session);
    drop(engine);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "batch brackets must not nest")]
#[allow(unsafe_code)]
fn direct_vm_bind_then_host_bind_trips_nesting_assert() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    // SAFETY: `session` / `dom` outlive the bind, but the test deliberately
    // leaves the VM bound and then reborrows both for `ScriptContext::new`
    // (which invalidates the bound pointers under Stacked Borrows). No deref
    // follows: the nesting assert in `bind_engine` fires before `Vm::bind`,
    // and the unwind `Drop` only reads the pointers' null-ness.
    unsafe { direct_vm_bind(&mut engine, &mut session, &mut dom, doc) };
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    // Panics while still bound; its unwind Drop is sound (skips teardown).
    bind_engine(&mut engine, &mut ctx);
}

/// Regression: the UNBOUND arm of `ElidexJsEngine::Drop` runs the document
/// teardown backstop. `HostData::ce_registry` is document-lifetime — it survives
/// the bracket's `unbind` and only `Vm::teardown_document` clears it — and a
/// clone of its `Arc` outlives the engine, so the clear is observable after
/// `drop`. Inverting the Drop gate, or deleting the teardown call, leaves the
/// definition in place and fails this test (the bound arm is covered by
/// `drop_with_direct_vm_bind_and_freed_dom_is_sound`).
#[test]
fn drop_unbound_engine_runs_document_teardown() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let r = ScriptEngine::eval(
            engine,
            "customElements.define('x-drop', class extends HTMLElement {});",
            ctx,
        );
        assert!(r.outcome.is_ok(), "define must succeed: {:?}", r.error);
    });
    // `with_bound`'s guard unbound the VM: this is the unbound-Drop arm.
    assert!(!engine.vm().is_bound());
    let registry = std::sync::Arc::clone(
        &engine
            .vm()
            .host_data()
            .expect("host data installed")
            .ce_registry,
    );
    assert!(
        registry
            .lock()
            .expect("CE registry mutex poisoned")
            .is_defined("x-drop"),
        "the definition survives the per-bracket unbind (document-lifetime)"
    );
    drop(engine);
    assert!(
        !registry
            .lock()
            .expect("CE registry mutex poisoned")
            .is_defined("x-drop"),
        "dropping an unbound engine must run `Vm::teardown_document`, clearing the registry"
    );
}

/// The document teardown is a bracket like any other: a panic in it leaves the
/// VM unbound (`#11-teardown-document-bind-without-unbind-guard`). A poisoned
/// custom element registry lock is what makes the release panic here.
#[test]
#[allow(unsafe_code)]
fn a_panic_in_the_document_teardown_leaves_the_vm_unbound() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let registry = std::sync::Arc::clone(
        &engine
            .vm()
            .host_data()
            .expect("host data installed")
            .ce_registry,
    );
    let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _held = registry.lock().expect("not poisoned yet");
        panic!("poison the registry lock");
    }));
    assert!(poisoned.is_err() && registry.is_poisoned());

    let torn_down = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
        // SAFETY: `ctx` borrows `session` / `dom` exclusively for this call.
        unsafe { HostDriver::teardown_document(&mut engine, &mut ctx) };
    }));
    assert!(
        torn_down.is_err(),
        "the poisoned lock makes the release panic"
    );
    let bound = engine.vm().is_bound();

    // Before the assert: the engine's own `Drop` takes the same lock.
    registry.clear_poison();
    assert!(!bound, "the bracket closes while the panic unwinds");
}

#[test]
fn deferred_rejection_wakes_the_page_without_input() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let result = ScriptEngine::eval(
        &mut engine,
        "globalThis.seen = [];
         window.addEventListener('unhandledrejection', e => {
             e.preventDefault();
             seen.push(e.reason);
             if (e.reason === 1) {
                 Promise.reject(2);
                 Promise.resolve().then(() => { Promise.reject(3); });
             }
             globalThis.done = seen.join(',') === '1,2,3';
         });
         Promise.reject(1);",
        &mut ctx,
    );
    assert!(result.outcome.is_ok());
    assert!(!global_true(&mut engine, "done"));
    engine.unbind();
    assert!(engine.has_queued_tasks());
    assert!(engine
        .next_timer_deadline()
        .is_some_and(|deadline| deadline <= std::time::Instant::now()));
    bind_engine(&mut engine, &mut ctx);
    assert!(engine.drain_timers(&mut ctx).is_empty());
    assert!(global_true(&mut engine, "done"));
    engine.unbind();
    assert!(engine.next_timer_deadline().is_none());
    assert!(!engine.has_queued_tasks());
}

#[test]
fn posted_message_survives_unbound_reads_and_wakes_before_timers() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        assert!(engine
            .eval(
                "globalThis.log=''; onmessage=e=>{
            log+=e.data.key;
            if(e.data.key==='a') Promise.resolve().then(()=>postMessage({key:'b'},'*'));
        }; postMessage({key:'a'},'*'); setTimeout(()=>log+='t',0)",
                ctx
            )
            .outcome
            .is_ok());
    });
    engine.vm().inner.collect_garbage();
    assert_eq!(engine.eval_string("log"), "a");
    assert!(engine.has_queued_tasks());
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        assert_eq!(engine.drain_timers(ctx).len(), 1);
    });
    assert_eq!(engine.eval_string("log"), "abt");
    assert!(!engine.has_queued_tasks());
}

#[test]
fn replacing_document_discards_deferred_posts() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        assert!(engine
            .eval(
                "onmessage=e=>{if(e.data<2)postMessage(e.data+1,'*')}; postMessage(0,'*')",
                ctx
            )
            .outcome
            .is_ok());
    });
    assert!(engine.has_queued_tasks());
    engine.vm().teardown_document();
    assert!(!engine.has_queued_tasks());
}

#[test]
fn selection_change_listener_observes_its_range_edit_before_unbind() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let result = engine.eval(
            "globalThis.hits = 0;
             const p = document.createElement('p');
             document.appendChild(p);
             const text = document.createTextNode('abc');
             p.appendChild(text);
             const s = document.getSelection();
             s.collapse(text, 0);
             const r = s.getRangeAt(0);
             document.addEventListener('selectionchange', () => {
                 if (++hits === 1) {
                     r.setEnd(text, 2);
                 } else {
                     const current = document.getSelection();
                     globalThis.sawEdit = current.rangeCount === 1 &&
                         current.getRangeAt(0) === r && r.endOffset === 2;
                 }
             });",
            ctx,
        );
        assert!(result.outcome.is_ok());
        assert_eq!(engine.vm().get_global("hits"), Some(JsValue::Number(2.0)));
        assert!(global_true(engine, "sawEdit"));
    });
    assert!(!engine.has_queued_tasks());
}

#[test]
fn selection_change_yields_and_wakes_the_next_document_turn() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let result = ScriptEngine::eval(
        &mut engine,
        "globalThis.hits = 0;
         document.appendChild(document.createElement('p'));
         document.addEventListener('selectionchange', () => {
             hits++;
             if (hits < 33) document.getSelection().setBaseAndExtent(document, hits % 2, document, hits % 2);
         });
         document.getSelection().collapse(document, 0);",
        &mut ctx,
    );
    assert!(result.outcome.is_ok());
    assert_eq!(engine.vm().get_global("hits"), Some(JsValue::Number(16.0)));
    engine.unbind();
    for expected in [32, 33] {
        assert!(engine.has_queued_tasks());
        assert!(!engine.has_only_window_messages());
        assert!(engine
            .next_timer_deadline()
            .is_some_and(|d| d <= std::time::Instant::now()));
        bind_engine(&mut engine, &mut ctx);
        assert!(engine.drain_timers(&mut ctx).is_empty());
        assert_eq!(
            engine.vm().get_global("hits"),
            Some(JsValue::Number(f64::from(expected)))
        );
        engine.unbind();
    }
    assert!(!engine.has_queued_tasks());
    assert!(engine.next_timer_deadline().is_none());
}
