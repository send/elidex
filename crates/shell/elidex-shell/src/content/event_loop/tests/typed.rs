//! Typed sibling predicates read the live tree before the next frame, and
//! the ordinary document version check causes that frame to be delivered.

use super::super::{pump_turn, ContentState};
use super::PRE_VERSION_RENDER;
use crate::content::test_support::{build_test_content_state, count_display_lists};
use elidex_plugin::{ComputedStyle, CssColor};
use elidex_script_session::HostDriver;

const HTML: &str = "<div id='p'><span class='item' id='a'></span>text<em class='item' id='b'></em><!--gap--><span class='item' id='c'><i id='inner'></i></span></div>
    <div id='q'><span class='item' id='d'></span></div>
    <div><span class='item' id='e'></span></div>";

const REMOVE: &str = "p.removeChild(a)";

// Query results are in document order. The last column is the untyped control.
const STEPS: [(&str, [&str; 3], &str); 6] = [
    ("", ["abde", "bcde", "bde"], "ade"),
    (REMOVE, ["bcde", "bcde", "bcde"], "bde"),
    ("p.appendChild(a)", ["bcde", "bade", "bde"], "bde"),
    ("q.insertBefore(a,d)", ["bcae", "bcde", "bce"], "bae"),
    ("p.insertBefore(a,b)", ["abde", "bcde", "bde"], "ade"),
    ("p.appendChild(d)", ["abe", "bde", "be"], "ae"),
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
    for (index, name) in ["first-of-type", "last-of-type", "only-of-type"]
        .into_iter()
        .enumerate()
    {
        let css = format!(
            "
            .item {{ background-color: white; color: red }}
            .item:{name} {{ background-color: green }}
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
                    const snapshot = document.querySelectorAll(query);
                    const oldFirst = document.querySelector(query);
                    {edit};
                    const s = '.item:{name}';
                    const list = document.querySelectorAll(s);
                    let ids = '';
                    for (let i=0; i<list.length; ++i) ids += list[i].id;
                    if (ids !== '{expected}' || document.querySelector(s) !== list[0]) throw Error(ids);
                    for (const node of [a,b,c,d,e]) {{
                        const hit = node.parentNode === null || ids.includes(node.id);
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
                assert!(pump_turn(&mut state, &mut frame).is_continue());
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
            assert!(pump_turn(&mut state, &mut frame).is_continue());
            assert_eq!(count_display_lists(&browser), 0);
        }
    }
}
