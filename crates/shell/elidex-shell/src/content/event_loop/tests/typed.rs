//! Typed sibling predicates read the live tree before the next frame, and
//! the ordinary document version check causes that frame to be delivered.

use super::super::{pump_turn_within, ContentState};
use super::PRE_VERSION_RENDER;
use crate::content::test_support::{build_test_content_state, count_display_lists};
use elidex_plugin::{ComputedStyle, CssColor};
use elidex_script_session::HostDriver;
use std::time::Duration;

const HTML: &str = "<div id='p'><span class='item' id='a'></span>text<em class='item' id='b'></em><!--gap--><span class='item' id='c'><i id='inner'></i></span></div>
    <div id='q'><span class='item' id='d'></span></div>
    <div><span class='item' id='e'></span></div>";

const REMOVE: &str = "p.removeChild(a)";

// Query results in document order: first, last, only (all .item types),
// then forward 2, reverse 2 and reverse 1 (span only). The last column
// is the independent :first-child control.
const STEPS: [(&str, [&str; 6], &str); 12] = [
    ("", ["abde", "bcde", "bde", "c", "a", "cde"], "ade"),
    (REMOVE, ["bcde", "bcde", "bcde", "", "", "cde"], "bde"),
    (
        "p.appendChild(a)",
        ["bcde", "bade", "bde", "a", "c", "ade"],
        "bde",
    ),
    (
        "q.insertBefore(a,d)",
        ["bcae", "bcde", "bce", "d", "a", "cde"],
        "bae",
    ),
    (
        "p.insertBefore(a,b)",
        ["abde", "bcde", "bde", "c", "a", "cde"],
        "ade",
    ),
    (
        "p.appendChild(d)",
        ["abe", "bde", "be", "c", "c", "de"],
        "ae",
    ),
    // A trailing em leaves the second span from the end unchanged.
    (
        "p.appendChild(b)",
        ["abe", "dbe", "be", "c", "c", "de"],
        "ae",
    ),
    (
        "q.appendChild(d)",
        ["abde", "cbde", "bde", "c", "a", "cde"],
        "ade",
    ),
    // Prepend a span, then an em. Only the span changes the forward position.
    (
        "p.insertBefore(d,a)",
        ["dbe", "cbe", "be", "a", "a", "ce"],
        "de",
    ),
    (
        "p.insertBefore(b,d)",
        ["bde", "bce", "be", "a", "a", "ce"],
        "be",
    ),
    (
        "q.appendChild(d)",
        ["bade", "bcde", "bde", "c", "a", "cde"],
        "bde",
    ),
    (
        "p.insertBefore(b,c)",
        ["abde", "bcde", "bde", "c", "a", "cde"],
        "ade",
    ),
];

fn script(state: &mut ContentState, source: &str) {
    let result = state.pipeline.eval_script(source);
    assert!(result.error.is_none(), "{source}: {:?}", result.error);
}

fn check_styles(
    state: &ContentState,
    expected: &str,
    first: &str,
    detached: bool,
    c_is_last: bool,
) {
    let dom = &state.pipeline.dom;
    let child = dom.find_by_id(state.pipeline.document, "inner").unwrap();
    let style = dom.world().get::<&ComputedStyle>(child).unwrap();
    assert_eq!(
        style.background_color,
        if c_is_last {
            CssColor::WHITE
        } else {
            CssColor::RED
        }
    );
    for id in ["a", "b", "c", "d", "e"] {
        let entity = dom.find_by_id(state.pipeline.document, id);
        if id == "a" && detached {
            assert!(entity.is_none());
            continue;
        }
        let style = dom.world().get::<&ComputedStyle>(entity.unwrap()).unwrap();
        assert_eq!(
            style.background_color,
            if expected.contains(id) {
                CssColor::new(0, 128, 0, 255)
            } else {
                CssColor::WHITE
            },
            "background for {id} in {expected}"
        );
        assert_eq!(
            style.color,
            if first.contains(id) {
                CssColor::BLUE
            } else {
                CssColor::RED
            },
            "first-child for {id} in {first}"
        );
    }
}

#[test]
fn typed_endpoints_are_synchronous_and_redraw_on_tree_changes() {
    for (index, (selector, detached_hit)) in [
        (".item:first-of-type", true),
        (".item:last-of-type", true),
        (".item:only-of-type", true),
        ("span.item:nth-of-type(2)", false),
        ("span.item:nth-last-of-type(2)", false),
        ("span.item:nth-last-of-type(1)", true),
    ]
    .into_iter()
    .enumerate()
    {
        let css = format!(
            "
            .item {{ background-color: white; color: red }}
            {selector} {{ background-color: green }}
            .item:first-child {{ color: blue }}
            #inner {{ background-color: white }}
            .item:not(:last-of-type) > #inner {{ background-color: red }}
        "
        );
        let (mut state, browser) = build_test_content_state(HTML, &css);
        count_display_lists(&browser);
        script(
            &mut state,
            "for (const id of ['p','q','a','b','c','d','e']) window[id] = document.getElementById(id);",
        );
        let mut frame = std::time::Instant::now();
        let doc = state.pipeline.document;
        for (edit, results, first) in STEPS {
            let expected = results[index];
            let before = state.pipeline.dom.inclusive_descendants_version(doc);
            assert_eq!(state.last_render_dom_version, before);
            // Keep the snapshot across mutation within one script binding.
            // Vm::unbind clears collection state between eval_script calls.
            let source = format!("
                (() => {{
                    const query = '#p > span:first-of-type';
                    const s = '{selector}';
                    const previous = document.querySelectorAll(s);
                    const oldNodes = [];
                    for (let i=0; i<previous.length; ++i) oldNodes.push(previous[i]);
                    const snapshot = document.querySelectorAll(query);
                    const oldFirst = document.querySelector(query);
                    {edit};
                    if (previous.length !== oldNodes.length) throw Error('snapshot length');
                    for (let i=0; i<previous.length; ++i)
                        if (previous[i] !== oldNodes[i]) throw Error('snapshot identity');
                    const list = document.querySelectorAll(s);
                    let ids = '';
                    for (let i=0; i<list.length; ++i) ids += list[i].id;
                    if (ids !== '{expected}' || document.querySelector(s) !== (list.length ? list[0] : null)) throw Error(ids);
                    for (const node of [a,b,c,d,e]) {{
                        const hit = node.parentNode === null ? {detached_hit} : ids.includes(node.id);
                        if (node.matches(s) !== hit || node.closest(s) !== (hit ? node : null)) throw Error(node.id);
                    }}
                    if (snapshot.length !== 1 || snapshot[0] !== oldFirst) throw Error('snapshot');
                    if (!a.parentNode && (oldFirst !== a || document.querySelectorAll(query)[0] !== c))
                        throw Error('fresh');
                }})();
            ");
            script(&mut state, &source);
            let after = state.pipeline.dom.inclusive_descendants_version(doc);
            if !edit.is_empty() {
                assert_ne!(before, after);
                assert!(!state.pipeline.has_dirty_canvas());
                assert!(!state.pipeline.has_running_animations());
                assert!(state.pipeline.runtime.next_timer_deadline().is_none());
                assert!(!state.pipeline.runtime.has_pending_scroll());
                PRE_VERSION_RENDER.with(|sample| sample.set(None));
                assert!(pump_turn_within(&mut state, &mut frame, Duration::ZERO).is_continue());
                assert_eq!(PRE_VERSION_RENDER.with(std::cell::Cell::get), Some(false));
                assert_eq!(count_display_lists(&browser), 1);
                assert_eq!(state.last_render_dom_version, after);
            }
            check_styles(
                &state,
                expected,
                first,
                edit == REMOVE,
                results[1].contains('c'),
            );
            assert!(pump_turn_within(&mut state, &mut frame, Duration::ZERO).is_continue());
            assert_eq!(count_display_lists(&browser), 0);
        }
    }
}
