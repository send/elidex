//! The engine boundary (§4.5): D-14, BC-1…BC-3 (see the parent module for the
//! shared helpers).

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_script_session::event_dispatch::{script_dispatch_event, DispatchEvent};
use elidex_script_session::{
    EvalResult, EventListeners, HostDriver, ListenerId, ScriptContext, ScriptEngine, ScriptFailure,
    SessionCore,
};

use super::*;
use crate::engine::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;

/// An engine, a session and a document with one `<button>` target in it.
pub(super) fn fixture() -> (ElidexJsEngine, SessionCore, EcsDom, Entity, Entity) {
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
fn listener_present(engine: &mut ElidexJsEngine, target: Entity, id: ListenerId) -> (bool, bool) {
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
        let r =
            self.inner
                .call_listener(listener_id, event, current_target, passive, is_handler, ctx);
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
    dispatch_recorded_type(engine, "x", target, ctx)
}

/// [`dispatch_recorded`] for an event of type `event_type`.
pub(super) fn dispatch_recorded_type(
    engine: &mut ElidexJsEngine,
    event_type: &str,
    target: Entity,
    ctx: &mut ScriptContext<'_>,
) -> Vec<Result<(), ScriptFailure>> {
    let active = engine.active_document();
    let mut rec = Recording {
        inner: engine,
        calls: Vec::new(),
    };
    let mut event = DispatchEvent::new_composed(event_type, target);
    script_dispatch_event(&mut rec, &mut event, ctx, active);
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
/// `Err(ScriptFailure)`, with the class first in `error` (after
/// `exception_text`'s `Uncaught ` marker for a thrown value).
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

        // A script that throws: `error` is built through
        // `VmInner::exception_text`, so it carries the thrown value's class.
        let r = ScriptEngine::eval(engine, "throw new TypeError('x')", ctx);
        assert_eq!(r.outcome, Err(ScriptFailure));
        let msg = r.error.expect("message");
        assert_eq!(msg, "Uncaught TypeError: x");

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

/// A classic script that fails is reported once, by the engine, whatever the
/// failure is (HTML §8.1.4.4 *run a classic script*: a script with an error to
/// rethrow, and an abrupt evaluation).  Its caller may ignore the result.
#[test]
fn eval_reports_a_failed_script_once() {
    let (mut engine, mut session, mut dom, doc, _target) = fixture();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        for (source, expected) in [
            ("throw new TypeError('x')", 1),
            ("missing.name", 1),
            ("let = ;", 1),
            ("try { missing.name } catch (e) {}", 0),
            // The drains that follow the script add no second report.
            ("Promise.resolve().then(() => {}); throw 1", 1),
        ] {
            let (_, reports) = count_reports(|| ScriptEngine::eval(engine, source, ctx));
            assert_eq!(reports, expected, "{source}");
        }
        let (r, reports) = count_reports(|| {
            let armed = inject(InjectAt::Compile(1));
            let r = ScriptEngine::eval(engine, "1", ctx);
            assert!(armed.fired());
            r
        });
        assert_eq!(r.outcome, Err(ScriptFailure));
        assert_eq!(reports, 1, "a resource limit");
    });
}

/// Listeners A (`once`), B (`once`), C; A's entry hits the limit.  First
/// dispatch: A not run and its call returned `Err(ScriptFailure)` (its
/// `RangeError` reported: one `report_exception`), B and C run.  Second:
/// C only (A and B consumed, DOM §2.9 *inner invoke* step 2.5), no report.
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

        let (first, reports) = count_reports(|| {
            let armed = inject(InjectAt::Entry(EntryKind::Call, 1));
            let calls = dispatch_recorded(engine, target, ctx);
            assert!(armed.fired());
            calls
        });
        assert_eq!(first, vec![Err(ScriptFailure), Ok(()), Ok(())]);
        assert_eq!(reports, 1, "A's error is reported once");
        assert_eq!(global_number(engine, "a"), 0.0, "A not run");
        assert_eq!(global_number(engine, "b"), 1.0);
        assert_eq!(global_number(engine, "c"), 1.0);
        assert_eq!(listener_present(engine, target, ids[0]), (false, false));

        let (second, reports) = count_reports(|| dispatch_recorded(engine, target, ctx));
        assert_eq!(second, vec![Ok(())], "C only");
        assert_eq!(reports, 0, "nothing failed, nothing reported");
        assert_eq!(global_number(engine, "a"), 0.0);
        assert_eq!(global_number(engine, "b"), 1.0);
        assert_eq!(global_number(engine, "c"), 2.0);
    });
}

// ── D-14: the session loop's `call_listener` ────────────────────────────

/// A `once` listener that throws is consumed by the throw: removed before
/// the call (DOM §2.9 *inner invoke* step 2.5), its callable dropped after
/// it, and the error reported (step 2.13.1: one `report_exception`).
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

        let (calls, reports) = count_reports(|| dispatch_recorded(engine, target, ctx));
        assert_eq!(
            calls,
            vec![Err(ScriptFailure), Ok(())],
            "A's throw crosses as Err"
        );
        assert_eq!(reports, 1, "A's throw is reported once");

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
    with_doc_vm(|vm| {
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
        assert_eq!(eval_str(vm, "r"), "RangeError");
        assert!(
            eval_bool(vm, "w.currentNode === root"),
            "currentNode unchanged"
        );
        assert!(
            eval_bool(vm, "w.nextNode() === first"),
            "the active flag was unset: the next step runs the filter"
        );
    });
}

/// A filter that throws: the step rethrows the value, never returns
/// `null` (the null arms removed by §4.5), for both traversal protos.
#[test]
fn rl_tree_walker_filter_throw_propagates_not_null() {
    with_doc_vm(|vm| {
        vm.eval(TREE).unwrap();
        vm.eval(
            "globalThis.f = { acceptNode() { throw 1 } }; \
         try { document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT, f).nextNode(); \
               r = 'returned' } catch (e) { r = e }",
        )
        .unwrap();
        assert!(eval_bool(vm, "r === 1"), "TreeWalker: the thrown value");
        vm.eval(
            "r = undefined; \
         try { document.createNodeIterator(root, NodeFilter.SHOW_ELEMENT, f).nextNode(); \
               r = 'returned' } catch (e) { r = e }",
        )
        .unwrap();
        assert!(eval_bool(vm, "r === 1"), "NodeIterator: the thrown value");
    });
}

// ── D-15: the `unhandledrejection` loop ─────────────────────────────────

/// Listeners A (`once`), B (`once`), C on the window for
/// `unhandledrejection`; A's entry hits the limit at the checkpoint's
/// dispatch.  First rejection: A not run (its `RangeError` reported: one
/// `report_exception`), B and C run.  Second: C only (A and B consumed,
/// DOM §2.9 *inner invoke* step 2.5), no report.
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
                 window.addEventListener('unhandledrejection', \
                   function A() { a++ }, { once: true }); \
                 window.addEventListener('unhandledrejection', \
                   function B() { b++ }, { once: true }); \
                 window.addEventListener('unhandledrejection', function C() { c++ });",
            )
            .unwrap();
        let window = engine
            .vm()
            .inner
            .host_data
            .as_deref()
            .unwrap()
            .window_entity()
            .unwrap();
        let ids = listener_ids(engine, window);
        assert_eq!(ids.len(), 3);

        let ((), reports) = count_reports(|| {
            let armed = inject(InjectAt::Entry(EntryKind::Call, before + 1));
            engine.vm().eval("Promise.reject(1)").unwrap();
            assert!(armed.fired());
        });
        assert_eq!(reports, 1, "A's error is reported once");
        assert_eq!(global_number(engine, "a"), 0.0, "A not run");
        assert_eq!(global_number(engine, "b"), 1.0, "B ran after A failed");
        assert_eq!(global_number(engine, "c"), 1.0, "C ran after A failed");
        assert_eq!(
            listener_present(engine, window, ids[0]),
            (false, false),
            "A is consumed"
        );

        let ((), reports) = count_reports(|| {
            engine.vm().eval("Promise.reject(2)").unwrap();
        });
        assert_eq!(reports, 0, "nothing failed, nothing reported");
        assert_eq!(global_number(engine, "a"), 0.0, "A not run");
        assert_eq!(global_number(engine, "b"), 1.0, "B consumed");
        assert_eq!(global_number(engine, "c"), 2.0, "C only");
    });
}

/// A `once` `unhandledrejection` listener that throws: removed before the
/// call, its callable dropped after it, the next listener still runs, and
/// the error is reported (not swallowed: one `report_exception`).
#[test]
fn rl_unhandledrejection_once_listener_threw_is_removed() {
    let (mut engine, mut session, mut dom, doc, _target) = fixture();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _ctx| {
        engine
            .vm()
            .eval(
                "globalThis.a = 0; globalThis.c = 0; \
                 window.addEventListener('unhandledrejection', \
                   function A() { a++; throw 1 }, { once: true }); \
                 window.addEventListener('unhandledrejection', function C() { c++ });",
            )
            .unwrap();
        let window = engine
            .vm()
            .inner
            .host_data
            .as_deref()
            .unwrap()
            .window_entity()
            .unwrap();
        let ids = listener_ids(engine, window);
        assert_eq!(ids.len(), 2);

        let ((), reports) = count_reports(|| {
            engine.vm().eval("Promise.reject(1)").unwrap();
        });
        assert_eq!(reports, 1, "A's throw is reported once");
        assert_eq!(global_number(engine, "a"), 1.0, "A ran once");
        assert_eq!(global_number(engine, "c"), 1.0, "C ran after A threw");
        assert_eq!(
            listener_present(engine, window, ids[0]),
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
                 window.addEventListener('unhandledrejection', \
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
            eval_str(engine.vm(), "String(r)"),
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

/// `ElidexJsEngine::eval`'s `EvalResult.error` is read through
/// `exception_text` after `VmInner::eval`'s post-script drains: the thrown
/// value must survive a collection placed inside them (PM 1301; red without
/// the root in `VmInner::eval`).
#[test]
fn rl_eval_error_text_survives_post_script_drain_gc() {
    let (mut engine, mut session, mut dom, doc, _target) = fixture();
    super::super::tests_eval_result_root_gc::install_arm_gc(engine.vm());
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let src = format!(
            "{} throw new TypeError('x');",
            super::super::tests_eval_result_root_gc::QUEUE_GC_MICROTASK
        );
        let r = ScriptEngine::eval(engine, &src, ctx);
        assert_eq!(r.outcome, Err(ScriptFailure));
        assert_eq!(r.error.as_deref(), Some("Uncaught TypeError: x"));
    });
}
