//! What bounds the rows that `unbind` keeps: a list is charged to the GC for the
//! vector it holds, and the end of a bracket collects when the threshold is
//! reached. A bracket and a collection come from no specification (VM-defined).
//!
//! `T` is the GC threshold and `E` the estimate for one object, both read from
//! the VM.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use std::time::{Duration, Instant};

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::SessionCore;

use super::super::value::{JsValue, ObjectId};
use super::super::{Vm, VmInner};
use super::tests_unbind_kept_rows::Page;
use crate::engine::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;

const NODES: usize = 1000;
/// Bytes the list of all [`NODES`] owns at least.
const ALL_NODES_CHARGE: usize = NODES * 8;

fn object_estimate() -> usize {
    VmInner::object_alloc_estimate()
}

fn collection_rows(vm: &Vm) -> usize {
    vm.inner.live_collection_states.len()
}

fn walker_rows(vm: &Vm) -> usize {
    let host = vm.inner.host_data.as_deref().expect("host data");
    host.tree_walker_states
        .len()
        .max(host.tree_walker_instances.len())
}

#[track_caller]
fn function(vm: &mut Vm, name: &str) -> ObjectId {
    match vm.get_global(name) {
        Some(JsValue::Object(id)) => id,
        other => panic!("setup: {name} is {other:?}"),
    }
}

#[track_caller]
fn call(vm: &mut Vm, id: ObjectId, args: &[JsValue]) {
    if let Err(error) = vm.call(id, JsValue::Undefined, args) {
        panic!("{error:?}");
    }
}

// ---------------------------------------------------------------------------
// T12 — between turns
// ---------------------------------------------------------------------------

/// Run `body` once in each bracket, for ten times the limit in rows, and check
/// after every `unbind` that there are at most `T / (E + charge) + 1` rows.
/// `body` allocates only inside natives.
#[track_caller]
fn rows_stay_bounded(body: &str, per_turn: usize, charge: usize, rows: fn(&Vm) -> usize) {
    let mut page = Page::new();
    page.setup(&format!(
        "for (let i = 0; i < {NODES}; i++) \
             document.body.appendChild(document.createElement('p')); \
         globalThis.s = 'a'.repeat(8000); \
         globalThis.turn = function () {{ {body} }};"
    ));
    let turn = function(&mut page.vm, "turn");
    page.vm.inner.collect_garbage();
    page.vm.unbind();
    let each = object_estimate() + charge;
    let limit = |vm: &Vm| vm.inner.gc_threshold / each + 1;
    let turns = (10 * limit(&page.vm)).div_ceil(per_turn);
    for n in 1..=turns {
        page.bind();
        call(&mut page.vm, turn, &[]);
        page.vm.unbind();
        let (got, max) = (rows(&page.vm), limit(&page.vm));
        assert!(
            got <= max,
            "turn {n} of {turns}: {got} rows, limit {max} (T {})",
            page.vm.inner.gc_threshold
        );
    }
}

#[test]
fn t12_static_lists_between_turns() {
    rows_stay_bounded(
        "document.querySelectorAll('*');",
        1,
        ALL_NODES_CHARGE,
        collection_rows,
    );
}

#[test]
fn t12_live_lists_between_turns() {
    rows_stay_bounded(
        "document.getElementsByTagName('*').length;",
        1,
        ALL_NODES_CHARGE,
        collection_rows,
    );
}

#[test]
fn t12_class_name_lists_between_turns() {
    rows_stay_bounded(
        "document.getElementsByClassName(s);",
        1,
        8000,
        collection_rows,
    );
}

#[test]
fn t12_walkers_between_turns() {
    rows_stay_bounded(
        "for (let i = 0; i < 50; i++) document.createTreeWalker(document);",
        50,
        0,
        walker_rows,
    );
}

#[test]
fn t12_static_lists_from_an_interval() {
    let mut engine = ElidexJsEngine::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, body));
    for _ in 0..NODES {
        let p = dom.create_element_ownerless_fixture("p", Attributes::default());
        assert!(dom.append_child(body, p));
    }
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _| {
        engine
            .vm()
            .eval(
                "globalThis.n = 0; \
                 setInterval(() => { document.querySelectorAll('*'); n++; }, 1000);",
            )
            .expect("setup: an interval");
        engine.vm().inner.collect_garbage();
    });
    let each = object_estimate() + ALL_NODES_CHARGE;
    let start = Instant::now();
    let mut turns: usize = 0;
    while turns <= 2 * engine.vm().inner.gc_threshold / each {
        turns += 1;
        // One interval later than the turn before, so the callback runs once.
        let now = start + Duration::from_secs(u64::try_from(turns).expect("turns"));
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _| {
            engine.vm().inner.drain_timers(now);
        });
        let rows = collection_rows(engine.vm());
        let max = engine.vm().inner.gc_threshold / each + 1;
        assert!(rows <= max, "turn {turns}: {rows} rows, limit {max}");
    }
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, _| {
        let ran = engine.vm().eval("n").expect("n");
        #[allow(clippy::cast_precision_loss)]
        let expected = JsValue::Number(turns as f64);
        assert_eq!(ran, expected, "setup: one run for each turn");
    });
}

// ---------------------------------------------------------------------------
// T15 — inside one bracket
// ---------------------------------------------------------------------------

/// `rounds(n)` makes a list that matches nothing, so that `E` is all it costs,
/// and then a `({})`, at which a collection can start.
fn rounds_page() -> (Page, ObjectId, ObjectId) {
    let mut page = Page::new();
    page.setup(
        "globalThis.turn = function () { document.querySelectorAll('x-none'); }; \
         globalThis.rounds = function (n) { \
           for (let i = 0; i < n; i++) { document.querySelectorAll('x-none'); ({}); } \
         };",
    );
    let turn = function(&mut page.vm, "turn");
    let rounds = function(&mut page.vm, "rounds");
    page.vm.inner.collect_garbage();
    (page, turn, rounds)
}

#[allow(clippy::cast_precision_loss)]
fn count(n: usize) -> JsValue {
    JsValue::Number(n as f64)
}

#[test]
fn t15a_carried_rows_bring_the_collection_nearer() {
    let (mut page, turn, rounds) = rounds_page();
    let (t, e) = (page.vm.inner.gc_threshold, object_estimate());
    page.vm.unbind();
    let carried = t * 9 / (10 * e);
    for _ in 0..carried {
        page.bind();
        call(&mut page.vm, turn, &[]);
        page.vm.unbind();
    }
    assert_eq!(
        collection_rows(&page.vm),
        carried,
        "setup: no collection yet"
    );
    page.bind();
    call(&mut page.vm, rounds, &[count(t / (2 * e) - 1)]);
    let rows = collection_rows(&page.vm);
    assert!(rows <= t / e + 1, "{rows} rows, limit {}", t / e + 1);
}

#[test]
fn t15b_a_long_loop_holds_no_more_rows_than_before() {
    let (mut page, _, rounds) = rounds_page();
    let e = object_estimate();
    let n = page.vm.inner.gc_threshold / (2 * e);
    call(&mut page.vm, rounds, &[count(3 * n)]);
    let max = page.vm.inner.gc_threshold / (2 * e) + 1;
    let rows = collection_rows(&page.vm);
    assert!(rows <= max, "{rows} rows, limit {max}");
}

#[test]
fn t15c_getter_rows_go_at_the_end_of_the_bracket() {
    let mut page = Page::new();
    page.setup(
        "var tables = [], selects = []; \
         for (let i = 0; i < 100; i++) { \
           tables.push(document.createElement('table')); \
           selects.push(document.createElement('select')); \
         } \
         globalThis.read = function (lists) { \
           for (let i = 0; i < 100; i++) { tables[i].rows; selects[i].options; } \
           for (let i = 0; i < lists; i++) document.querySelectorAll('x-none'); \
         };",
    );
    let read = function(&mut page.vm, "read");
    page.vm.inner.collect_garbage();
    let before = collection_rows(&page.vm);
    let lists = page.vm.inner.gc_threshold / object_estimate() + 10;
    page.vm.unbind();
    page.bind();
    call(&mut page.vm, read, &[count(lists)]);
    assert!(
        collection_rows(&page.vm) >= before + 200 + lists,
        "setup: no collection inside the turn"
    );
    assert!(
        page.vm.inner.gc_bytes_since_last >= page.vm.inner.gc_threshold,
        "setup: over the threshold"
    );
    page.vm.unbind();
    assert_eq!(collection_rows(&page.vm), before, "T15c rows");
}
