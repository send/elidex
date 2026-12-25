//! Dispatch controls shared by the old and unified phase walks (DOM §2.9).
#![cfg(feature = "engine")]

use super::super::error::report_count::count as count_reports;
use super::tests_dispatch_event::eval_tree_string;
use super::tests_indexeddb_common::{eval_string, with_vm};

#[test]
fn phase_runner_once_is_absent_in_nested_dispatch() {
    assert_eq!(
        eval_tree_string(
            "const log = [];
             el.addEventListener('x', () => {
                 log.push('once');
                 el.dispatchEvent(new Event('x'));
                 log.push('back');
             }, {once:true});
             el.addEventListener('x', () => log.push('other'));
             el.dispatchEvent(new Event('x'));
             log.join(',')"
        ),
        "once,other,back,other"
    );
}

#[test]
fn phase_runner_abort_skips_a_planned_listener() {
    assert_eq!(
        eval_tree_string(
            "const log = [], controller = new AbortController();
             el.addEventListener('x', () => controller.abort());
             el.addEventListener('x', () => log.push('removed'), {signal: controller.signal});
             el.addEventListener('x', () => log.push('live'));
             el.dispatchEvent(new Event('x'));
             log.join(',')"
        ),
        "live"
    );
}

#[test]
fn phase_runner_throw_reports_and_continues_to_parent() {
    let (out, reports) = count_reports(|| {
        eval_tree_string(
            "const log = [];
             el.addEventListener('x', () => { throw new Error('listener'); });
             el.addEventListener('x', () => log.push('next'));
             body.addEventListener('x', () => log.push('parent'));
             el.dispatchEvent(new Event('x', {bubbles:true}));
             log.join(',')",
        )
    });
    assert_eq!(out, "next,parent");
    assert_eq!(reports, 1);
}

#[test]
fn phase_runner_idb_error_visits_database_twice_and_cancel_keeps_transaction_alive() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.log = [];
             const open = indexedDB.open('phase', 1);
             open.onupgradeneeded = () => open.result.createObjectStore('s');
             open.onsuccess = () => {
                 const db = open.result, tx = db.transaction(['s'], 'readwrite');
                 const s = tx.objectStore('s');
                 s.add('first', 1);
                 const r = s.add('duplicate', 1);
                 db.addEventListener('error', e => log.push('db' + e.eventPhase), true);
                 r.onerror = e => log.push('r' + e.eventPhase);
                 tx.onerror = e => { e.preventDefault(); log.push('tx' + e.eventPhase); };
                 db.onerror = e => log.push('db' + e.eventPhase);
                 tx.oncomplete = () => log.push('complete');
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "db1,r2,tx3,db3,complete");
    });
}

#[test]
fn phase_runner_ua_once_reentry_abort_and_throw_continue_in_order() {
    use crate::engine::ElidexJsEngine;
    use crate::tests_engine_common::with_bound_ctx;
    use crate::vm::value::JsValue;
    use elidex_ecs::{Attributes, EcsDom};
    use elidex_script_session::{script_dispatch_event, DispatchEvent, HostDriver, SessionCore};

    let mut engine = ElidexJsEngine::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let target = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, target));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval(
                "globalThis.log = []; const controller = new AbortController();
                 el.addEventListener('x', () => {
                     log.push('once');
                     controller.abort();
                     el.dispatchEvent(new Event('x'));
                     log.push('back');
                     Promise.resolve().then(() => log.push('micro'));
                     throw new Error('listener');
                 }, {once:true});
                 el.addEventListener('x', () => log.push('removed'), {signal:controller.signal});
                 el.addEventListener('x', () => log.push('live'));",
            )
            .unwrap();
        let active = engine.active_document();
        let mut event = DispatchEvent::new_composed("x", target);
        let (_, reports) = count_reports(|| script_dispatch_event(engine, &mut event, ctx, active));
        assert_eq!(reports, 1);
        assert_eq!(
            eval_string(engine.vm(), "log.join(',')"),
            "once,live,back,micro,live"
        );
    });
}

#[test]
fn related_transaction_excludes_itself_and_database_from_request_path() {
    with_vm(|vm| {
        vm.eval(
            r"
            globalThis.log = [];
            const open = indexedDB.open('related', 1);
            open.onupgradeneeded = () => open.result.createObjectStore('s');
            open.onsuccess = () => {
                const db = open.result, tx = db.transaction(['s'], 'readwrite');
                const r = tx.objectStore('s').add('value', 1);
                db.addEventListener('x', () => log.push('db'), true);
                tx.addEventListener('x', () => log.push('tx'));
                r.addEventListener('x', e => log.push(e.composedPath().length));
                for (const relatedTarget of [tx, db, r]) {
                    r.dispatchEvent(new FocusEvent('x', {bubbles:true, relatedTarget}));
                }
            };
        ",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "1,2,tx,db,3,tx");
    });
}
