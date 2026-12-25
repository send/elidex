//! A collection, a `TreeWalker` and a 2D context that script holds keep working in
//! the next turn. Each turn here is a real bracket: a second `eval_script`, a timer
//! run by the pump, or a click. What a turn or a bracket is comes from no
//! specification (VM-defined); the outcome of each member does.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use elidex_ecs::{Attributes, Entity, ImageData};
use elidex_plugin::LayoutBox;
use elidex_script_session::HostDriver;

use super::super::pump_turn_within;
use crate::content::event_handlers::handle_click;
use crate::content::test_support::{build_test_content_state, by_id, probe_body_attr};
use crate::content::ContentState;
use crate::ipc::{ModifierState, MouseClickEvent};

/// Name, JS expression, expected value. An expected value that starts with `!`
/// names the thrown error and matches by prefix.
type Rows<'a> = &'a [(&'a str, &'a str, &'a str)];

/// A JS expression that evaluates every row, also after one throws.
fn rows_js(rows: Rows<'_>) -> String {
    let mut js = String::from(
        "(() => { const out = []; const row = (f) => { try { out.push(String(f())); } \
         catch (e) { out.push('!' + e.name + ': ' + e.message); } };",
    );
    for (_, expr, _) in rows {
        let _ = write!(js, " row(() => ({expr}));");
    }
    js.push_str(" return out.join('\\u0001'); })()");
    js
}

#[track_caller]
fn compare(what: &str, rows: Rows<'_>, actual: &str) {
    let actual: Vec<&str> = actual.split('\u{1}').collect();
    assert_eq!(actual.len(), rows.len(), "{what}: row count in {actual:?}");
    let mut table = String::new();
    let mut failed = false;
    for ((name, _, expected), got) in rows.iter().zip(&actual) {
        let ok = if expected.starts_with('!') {
            got.starts_with(expected)
        } else {
            got == expected
        };
        failed |= !ok;
        let mark = if ok { "ok  " } else { "FAIL" };
        let _ = write!(
            table,
            "\n  {mark} {name}: expected `{expected}`, got `{got}`"
        );
    }
    assert!(!failed, "{what}:{table}");
}

/// Run `source` as one turn.
#[track_caller]
fn turn(state: &mut ContentState, what: &str, source: &str) {
    let result = state.pipeline.eval_script(source);
    assert!(result.error.is_none(), "{what}: {:?}", result.error);
}

/// Evaluate the rows in one turn of their own and compare.
#[track_caller]
fn check(state: &mut ContentState, what: &str, rows: Rows<'_>) {
    let js = rows_js(rows);
    turn(
        state,
        what,
        &format!("document.body.setAttribute('data-rows', {js});"),
    );
    let actual = probe_body_attr(&state.pipeline, "data-rows").expect("rows written");
    compare(what, rows, &actual);
}

fn entity(state: &ContentState, id: &str) -> Entity {
    by_id(&state.pipeline, id)
}

fn add_element(state: &mut ContentState, parent: Entity, tag: &str, attrs: &[(&str, &str)]) {
    let document = state.pipeline.document;
    let dom = &mut state.pipeline.dom;
    let owner = dom.node_document_for_new_nodes(document);
    let element = dom.create_element_with_owner(tag, Attributes::default(), owner);
    for (name, value) in attrs {
        dom.set_attribute(element, *name, *value);
    }
    assert!(
        dom.append_child(parent, element),
        "setup: host insert of {tag}"
    );
}

// ---------------------------------------------------------------------------
// T1 — a 2D context held into a later task
// ---------------------------------------------------------------------------

const CANVAS_PAGE: &str = "<canvas id=c width=20 height=20></canvas>";

const CANVAS_SETUP: &str = "globalThis.c = document.getElementById('c'); \
    globalThis.ctx = c.getContext('2d'); ctx.fillStyle = '#ff0000'; \
    if (c.getContext('2d') !== ctx) throw Error('setup: same object in turn 1');";

const DRAW_ROWS: Rows<'static> = &[
    (
        "getContext returns the held object",
        "c.getContext('2d') === ctx",
        "true",
    ),
    ("fillStyle kept", "ctx.fillStyle", "#ff0000"),
    ("fillRect", "(ctx.fillRect(0, 0, 20, 20), 'ok')", "ok"),
    (
        "getImageData",
        "ctx.getImageData(0, 0, 1, 1).data.join()",
        "255,0,0,255",
    ),
];

/// The rows the later task stored, followed by the pixel of the frame's source.
#[track_caller]
fn check_drawn(state: &mut ContentState, what: &str) {
    let canvas = entity(state, "c");
    let pixel = state
        .pipeline
        .dom
        .world()
        .get::<&ImageData>(canvas)
        .map_or_else(
            |_| "no ImageData".to_string(),
            |image| format!("{:?}", &image.pixels.data()[..4]),
        );
    turn(
        state,
        what,
        "document.body.setAttribute('data-rows', String(globalThis.rows));",
    );
    let stored = probe_body_attr(&state.pipeline, "data-rows").expect("rows written");
    assert_ne!(stored, "undefined", "setup: the later task did not run");
    let actual = format!("{stored}\u{1}{pixel}");
    let mut rows = DRAW_ROWS.to_vec();
    rows.push((
        "pixel in the canvas ImageData component",
        "",
        "[255, 0, 0, 255]",
    ));
    compare(what, &rows, &actual);
}

#[test]
fn t1_held_context_draws_in_a_timer_task() {
    let (mut state, _browser) = build_test_content_state(CANVAS_PAGE, "canvas{display:block}");
    let rows = rows_js(DRAW_ROWS);
    turn(
        &mut state,
        "setup",
        &format!("{CANVAS_SETUP} setTimeout(() => {{ globalThis.rows = {rows}; }}, 0);"),
    );
    for _ in 0..50 {
        let mut frame = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .expect("setup: a clock over a second old");
        assert!(pump_turn_within(&mut state, &mut frame, Duration::ZERO).is_continue());
        if state.pipeline.runtime.next_timer_deadline().is_none() {
            break;
        }
    }
    check_drawn(&mut state, "T1 timer");
}

#[test]
fn t1_held_context_draws_in_a_click_listener() {
    let (mut state, _browser) = build_test_content_state(CANVAS_PAGE, "canvas{display:block}");
    let rows = rows_js(DRAW_ROWS);
    turn(
        &mut state,
        "setup",
        &format!(
            "{CANVAS_SETUP} c.addEventListener('click', () => {{ globalThis.rows = {rows}; }});"
        ),
    );
    let canvas = entity(&state, "c");
    let point = state
        .pipeline
        .dom
        .world()
        .get::<&LayoutBox>(canvas)
        .expect("setup: canvas layout box")
        .border_box()
        .center();
    handle_click(
        &mut state,
        &MouseClickEvent {
            point,
            client_point: point.to_f64(),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        },
    );
    check_drawn(&mut state, "T1 click");
}

// ---------------------------------------------------------------------------
// T2 — a static list
// ---------------------------------------------------------------------------

const SPANS: &str = "<div id=h><span id=s1></span><span id=s2></span><span id=s3></span></div>";

const LIST_SETUP: &str = "globalThis.list = document.querySelectorAll('#h span'); \
    globalThis.nodes = Array.from(list); \
    if (list.length !== 3 || nodes.length !== 3) throw Error('setup: 3 nodes');";

const LIST_ROWS: Rows<'static> = &[
    ("length", "list.length", "3"),
    (
        "same nodes by index",
        "[0, 1, 2].every((i) => list[i] === nodes[i])",
        "true",
    ),
    ("item(2)", "list.item(2) === nodes[2]", "true"),
    ("ids", "Array.from(list, (e) => e.id).join()", "s1,s2,s3"),
];

#[test]
fn t2_static_list_is_the_same_in_the_next_turn() {
    let (mut state, _browser) = build_test_content_state(SPANS, "");
    turn(&mut state, "setup", LIST_SETUP);
    check(&mut state, "T2 next turn", LIST_ROWS);
}

#[test]
fn t2_static_list_keeps_a_member_removed_from_the_tree() {
    let (mut state, _browser) = build_test_content_state(SPANS, "");
    turn(&mut state, "setup", LIST_SETUP);
    let parent = entity(&state, "h");
    let removed = entity(&state, "s2");
    assert!(
        state.pipeline.dom.remove_child(parent, removed),
        "setup: host remove"
    );
    let mut rows = LIST_ROWS.to_vec();
    rows.push((
        "removed member has no parent",
        "list[1].parentNode === null",
        "true",
    ));
    check(&mut state, "T2 after a removal", &rows);
}

// ---------------------------------------------------------------------------
// T3 — live collections see the changes made between turns
// ---------------------------------------------------------------------------

/// Hold `expr` in turn 1, change the tree from the host, read in turn 2.
#[track_caller]
fn live_case(
    html: &str,
    expr: &str,
    before: &str,
    change: impl FnOnce(&mut ContentState),
    after: &str,
) {
    let (mut state, _browser) = build_test_content_state(html, "");
    turn(
        &mut state,
        "setup",
        &format!(
            "globalThis.held = {expr}; \
             const ids = Array.from(held, (e) => e.id).join(); \
             if (ids !== '{before}') throw Error('setup: ids ' + ids);"
        ),
    );
    change(&mut state);
    let length = after.split(',').count().to_string();
    check(
        &mut state,
        expr,
        &[
            ("length", "held.length", &length),
            ("ids", "Array.from(held, (e) => e.id).join()", after),
        ],
    );
}

#[test]
fn t3_get_elements_by_class_name() {
    live_case(
        "<div id=h><span class=a id=s1></span><span class=a id=s2></span></div>",
        "document.getElementsByClassName('a')",
        "s1,s2",
        |state| {
            let parent = entity(state, "h");
            add_element(state, parent, "span", &[("id", "s3"), ("class", "a")]);
            let first = entity(state, "s1");
            state.pipeline.dom.set_attribute(first, "class", "");
        },
        "s2,s3",
    );
}

#[test]
fn t3_child_nodes() {
    live_case(
        SPANS,
        "document.getElementById('h').childNodes",
        "s1,s2,s3",
        |state| {
            let parent = entity(state, "h");
            add_element(state, parent, "span", &[("id", "s4")]);
        },
        "s1,s2,s3,s4",
    );
}

#[test]
fn t3_form_elements() {
    live_case(
        "<form id=f><input id=i1><input id=i2></form>",
        "document.getElementById('f').elements",
        "i1,i2",
        |state| {
            let parent = entity(state, "f");
            add_element(state, parent, "input", &[("id", "i3")]);
        },
        "i1,i2,i3",
    );
}

#[test]
fn t3_select_options() {
    live_case(
        "<select id=sel><option id=o1></option><option id=o2></option></select>",
        "document.getElementById('sel').options",
        "o1,o2",
        |state| {
            let parent = entity(state, "sel");
            add_element(state, parent, "option", &[("id", "o3")]);
        },
        "o1,o2,o3",
    );
}

#[test]
fn t3_table_rows() {
    live_case(
        "<table id=t><tbody id=tb><tr id=r1><td></td></tr><tr id=r2><td></td></tr></tbody></table>",
        "document.getElementById('t').rows",
        "r1,r2",
        |state| {
            let parent = entity(state, "tb");
            add_element(state, parent, "tr", &[("id", "r3")]);
        },
        "r1,r2,r3",
    );
}

#[test]
fn t3_document_forms() {
    live_case(
        "<div id=h><form id=f1></form><form id=f2></form></div>",
        "document.forms",
        "f1,f2",
        |state| {
            let parent = entity(state, "h");
            add_element(state, parent, "form", &[("id", "f3")]);
        },
        "f1,f2,f3",
    );
}

// ---------------------------------------------------------------------------
// T4 — names, iteration and own keys of a held collection
// ---------------------------------------------------------------------------

/// `HTMLCollection` and `HTMLFormControlsCollection` have
/// `[LegacyUnenumerableNamedProperties]`: `Object.keys` lists the indices, and
/// `Object.getOwnPropertyNames` the indices, then the names (Web IDL §3.9.6).
#[track_caller]
fn names_case(html: &str, expr: &str, first: &str, second: &str) {
    let (mut state, _browser) = build_test_content_state(html, "");
    turn(
        &mut state,
        "setup",
        &format!(
            "globalThis.held = {expr}; \
             if (held.length !== 2) throw Error('setup: length ' + held.length);"
        ),
    );
    let ids = format!("{first},{second}");
    let names = format!("0,1,{first},{second}");
    check(
        &mut state,
        expr,
        &[
            (
                "namedItem",
                &format!("held.namedItem('{second}').id"),
                second,
            ),
            (
                "for-of",
                "(() => { const a = []; for (const e of held) a.push(e.id); return a.join(); })()",
                &ids,
            ),
            ("Object.keys", "Object.keys(held).join()", "0,1"),
            (
                "Object.getOwnPropertyNames",
                "Object.getOwnPropertyNames(held).join()",
                &names,
            ),
        ],
    );
}

#[test]
fn t4_held_html_collection() {
    names_case(
        "<div id=h><span id=s1></span><span id=s2></span></div>",
        "document.getElementById('h').getElementsByTagName('span')",
        "s1",
        "s2",
    );
}

#[test]
fn t4_held_form_controls_collection() {
    names_case(
        "<form id=f><input id=i1><input id=i2></form>",
        "document.getElementById('f').elements",
        "i1",
        "i2",
    );
}

// ---------------------------------------------------------------------------
// T5 — writes through a held HTMLOptionsCollection
// ---------------------------------------------------------------------------

#[track_caller]
fn options_write_case(write: &str, after: &str) {
    let (mut state, _browser) = build_test_content_state(
        "<select id=sel><option id=o1></option><option id=o2></option></select>",
        "",
    );
    turn(
        &mut state,
        "setup",
        "globalThis.opts = document.getElementById('sel').options; \
         globalThis.o = document.createElement('option'); o.id = 'n'; \
         if (opts.length !== 2) throw Error('setup: 2 options');",
    );
    check(
        &mut state,
        write,
        &[
            ("write", write, "ok"),
            (
                "options of the select",
                "Array.from(document.querySelectorAll('#sel option'), (e) => e.id).join()",
                after,
            ),
        ],
    );
}

#[test]
fn t5_indexed_set() {
    options_write_case("(opts[0] = o, 'ok')", "n,o2");
}

#[test]
fn t5_define_property() {
    options_write_case(
        "(Object.defineProperty(opts, 1, { value: o }), 'ok')",
        "o1,n",
    );
}

#[test]
fn t5_set_length() {
    options_write_case("(opts.length = 1, 'ok')", "o1");
}

#[test]
fn t5_add() {
    options_write_case("(opts.add(o), 'ok')", "o1,o2,n");
}

// ---------------------------------------------------------------------------
// T6 — a TreeWalker with a filter function
// ---------------------------------------------------------------------------

fn walker_state() -> ContentState {
    let (mut state, _browser) = build_test_content_state(
        "<div id=r><p id=p1></p><p id=p2></p><p id=p3></p><p id=p4></p></div>",
        "",
    );
    turn(
        &mut state,
        "setup",
        "globalThis.reenter = false; globalThis.inner = 'none'; \
         globalThis.f = (node) => { \
           if (reenter) { try { w.nextNode(); inner = 'no throw'; } catch (e) { inner = e.name; } } \
           return NodeFilter.FILTER_ACCEPT; }; \
         globalThis.w = document.createTreeWalker(document.getElementById('r'), \
           NodeFilter.SHOW_ELEMENT, f); \
         const first = w.nextNode(); \
         if (!first || first.id !== 'p1') throw Error('setup: walker moved to p1');",
    );
    state
}

#[test]
fn t6_walker_goes_on_from_its_current_node() {
    let mut state = walker_state();
    check(
        &mut state,
        "T6 current",
        &[
            ("currentNode", "w.currentNode.id", "p1"),
            ("nextNode", "w.nextNode().id", "p2"),
        ],
    );
}

#[test]
fn t6_walker_filter_is_the_same_object() {
    let mut state = walker_state();
    check(
        &mut state,
        "T6 filter",
        &[("filter", "w.filter === f", "true")],
    );
}

#[test]
fn t6_walker_refuses_a_step_inside_its_filter_and_steps_again() {
    let mut state = walker_state();
    check(
        &mut state,
        "T6 active flag",
        &[
            ("outer step", "(reenter = true, w.nextNode().id)", "p2"),
            ("inner step threw", "inner", "InvalidStateError"),
            ("next step", "(reenter = false, w.nextNode().id)", "p3"),
        ],
    );
}

// ---------------------------------------------------------------------------
// T12 — held objects while the turns after them collect
// ---------------------------------------------------------------------------

#[test]
fn t12_held_objects_work_after_many_turns_of_lists() {
    // 100 turns over 5,000 nodes charge about 4 MB, more than the GC threshold
    // of a page this size, so the ends of those turns collect (VM-defined).
    let mut page = String::from("<canvas id=c width=4 height=4></canvas><div id=h>");
    page.push_str("<span id=s1></span><span id=s2></span></div>");
    page.push_str(&"<p></p>".repeat(5000));
    let (mut state, _browser) = build_test_content_state(&page, "");
    turn(
        &mut state,
        "setup",
        "globalThis.h = document.getElementById('h'); \
         globalThis.list = h.querySelectorAll('span'); \
         globalThis.w = document.createTreeWalker(h, NodeFilter.SHOW_ELEMENT); \
         globalThis.ctx = document.getElementById('c').getContext('2d'); \
         ctx.fillStyle = '#ff0000'; \
         if (list.length !== 2 || w.nextNode().id !== 's1') throw Error('setup'); \
         globalThis.n = 0; \
         const id = setInterval(() => { \
           document.querySelectorAll('*'); \
           if (++globalThis.n === 100) clearInterval(id); \
         }, 0);",
    );
    let deadline = Instant::now() + Duration::from_secs(60);
    while state.pipeline.runtime.next_timer_deadline().is_some() {
        assert!(Instant::now() < deadline, "setup: the interval did not end");
        let mut frame = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .expect("setup: a clock over a second old");
        assert!(pump_turn_within(&mut state, &mut frame, Duration::ZERO).is_continue());
        std::thread::sleep(Duration::from_millis(1));
    }
    check(
        &mut state,
        "T12 held objects",
        &[
            ("setup: the turns ran", "globalThis.n", "100"),
            ("list", "list.length + list[1].id", "2s2"),
            ("walker current", "w.currentNode.id", "s1"),
            ("walker step", "w.nextNode().id", "s2"),
            (
                "2D context",
                "(ctx.fillRect(0, 0, 4, 4), ctx.getImageData(0, 0, 1, 1).data.join())",
                "255,0,0,255",
            ),
        ],
    );
}
