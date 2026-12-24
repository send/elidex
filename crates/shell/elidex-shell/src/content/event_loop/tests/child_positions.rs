//! Synchronous membership and ordinary style turns over the same edits.

use super::super::{pump_turn_within, ContentState};
use super::PRE_VERSION_RENDER;
use crate::content::test_support::{build_test_content_state, count_display_lists};
use elidex_plugin::{ComputedStyle, CssColor};
use elidex_script_session::HostDriver;
use std::time::Duration;

const SPANS: &str = "<div id=p class=group><span id=a class=hit></span>text<!--gap--><span id=b></span><span id=c class='hit target'></span><span id=d class=hit></span></div>
<div id=q class=group><span id=e class=hit></span><span id=f class=hit></span></div>
<div class=group><span id=g class=hit></span></div>";

// Second hit from either end, then the same tests qualified by the parent.
const EDITS: [(&str, [&str; 4], &str); 11] = [
    ("", ["cf", "ce", "cf", "ce"], "aeg"),
    (
        "b.setAttribute('class','hit')",
        ["bf", "ce", "bf", "ce"],
        "aeg",
    ),
    (
        "d.removeAttribute('class')",
        ["bf", "be", "bf", "be"],
        "aeg",
    ),
    ("p.removeAttribute('class')", ["bf", "be", "f", "e"], "aeg"),
    (
        "p.setAttribute('class','group')",
        ["bf", "be", "bf", "be"],
        "aeg",
    ),
    ("q.insertBefore(c,f)", ["bc", "ac", "bc", "ac"], "aeg"),
    ("p.removeChild(a)", ["c", "c", "c", "c"], "beg"),
    ("p.insertBefore(a,b)", ["bc", "ac", "bc", "ac"], "aeg"),
    ("p.insertBefore(c,d)", ["bf", "be", "bf", "be"], "aeg"),
    (
        "b.removeAttribute('class')",
        ["cf", "ae", "cf", "ae"],
        "aeg",
    ),
    (
        "d.setAttribute('class','hit')",
        ["cf", "ce", "cf", "ce"],
        "aeg",
    ),
];

fn eval(state: &mut ContentState, source: &str) {
    let result = state.pipeline.eval_script(source);
    assert!(result.error.is_none(), "{source}: {:?}", result.error);
}

fn check_styles(state: &ContentState, ids: &str, hits: &str, first: &str, detached: bool) {
    let dom = &state.pipeline.dom;
    for id in ids.chars() {
        let entity = dom.find_by_id(state.pipeline.document, id.to_string());
        if detached && id == 'a' {
            assert!(entity.is_none());
            continue;
        }
        let style = dom.world().get::<&ComputedStyle>(entity.unwrap()).unwrap();
        assert_eq!(
            style.background_color,
            if hits.contains(id) {
                CssColor::new(0, 128, 0, 255)
            } else {
                CssColor::WHITE
            },
            "background {id} in {hits}"
        );
        assert_eq!(
            style.color,
            if first.contains(id) {
                CssColor::BLUE
            } else {
                CssColor::RED
            },
            "control {id} in {first}"
        );
    }
}

fn exercise<'a>(
    html: &str,
    tag: &str,
    ids: &str,
    selector: &str,
    steps: impl IntoIterator<Item = (&'a str, &'a str, &'a str)>,
) {
    let css = format!(
        "{tag} {{background-color:white;color:red}}
        {tag}{selector} {{background-color:green}} {tag}:first-child {{color:blue}}"
    );
    let (mut state, browser) = build_test_content_state(html, &css);
    count_display_lists(&browser);
    let doc = state.pipeline.document;
    let parents = ["p", "q"].map(|id| state.pipeline.dom.find_by_id(doc, id));
    eval(
        &mut state,
        &format!("for (const id of 'pq{ids}'.split('')) window[id]=document.getElementById(id);"),
    );
    let mut frame = std::time::Instant::now();
    let versions = |state: &ContentState| {
        parents.map(|parent| parent.map(|e| state.pipeline.dom.inclusive_descendants_version(e)))
    };
    for (edit, hits, first) in steps {
        let before = state.pipeline.dom.inclusive_descendants_version(doc);
        let previous = versions(&state);
        assert_eq!(state.last_render_dom_version, before);
        let source = format!(
            r"
            (() => {{
                const s='{tag}{selector}';
                const saved=document.querySelectorAll(s);
                const old=[];
                for (let i=0;i<saved.length;++i) old.push(saved[i]);
                const order=()=>{{
                    const items=document.querySelectorAll('{tag}');
                    let value='';
                    for (let i=0;i<items.length;++i) value+=items[i].id;
                    return value;
                }};
                const prior=order();
                {edit};
                if ({attribute} && order()!==prior) throw Error('links');
                if (saved.length!==old.length) throw Error('length');
                for (let i=0;i<saved.length;++i) if (saved[i]!==old[i]) throw Error('snapshot');
                const list=document.querySelectorAll(s);
                let actual='';
                for (let i=0;i<list.length;++i) actual+=list[i].id;
                if (actual!=='{hits}' || document.querySelector(s)!==(list.length?list[0]:null)) throw Error(actual);
                for (const id of '{ids}'.split('')) {{
                    const node=window[id];
                    const hit=actual.includes(id);
                    if (node.matches(s)!==hit || node.closest(s)!==(hit?node:null)) throw Error(id);
                    if (!node.parentNode && !node.matches(':nth-child(1)')) throw Error('detached');
                }}
            }})();
        ",
            attribute = edit.contains("Attribute")
        );
        eval(&mut state, &source);
        let after = state.pipeline.dom.inclusive_descendants_version(doc);
        if !edit.is_empty() {
            assert_ne!(before, after);
            if edit.contains("insertBefore(c,") {
                let now = versions(&state);
                for i in 0..2 {
                    assert_ne!(previous[i], now[i]);
                }
            }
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
        check_styles(&state, ids, hits, first, edit == "p.removeChild(a)");
        assert!(pump_turn_within(&mut state, &mut frame, Duration::ZERO).is_continue());
        assert_eq!(count_display_lists(&browser), 0);
    }
}

#[test]
fn membership_and_moves() {
    for (i, selector) in [
        ":nth-child(2 of .hit)",
        ":nth-last-child(2 of .hit)",
        ":nth-child(2 of .group > .hit)",
        ":nth-last-child(2 of .group > .hit)",
    ]
    .into_iter()
    .enumerate()
    {
        exercise(
            SPANS,
            "span",
            "abcdefg",
            selector,
            EDITS.map(|(edit, result, first)| (edit, result[i], first)),
        );
    }
}

#[test]
fn sibling_filters_after_cross_parent_moves() {
    for (selector, before, moved) in [
        (":nth-child(odd of :nth-child(even) + span)", "c", "df"),
        (":nth-last-child(1 of :nth-child(2) ~ span)", "d", "df"),
        (":nth-child(odd of #p ~ div > span + span)", "f", "c"),
    ] {
        exercise(
            SPANS,
            "span",
            "abcdefg",
            selector,
            [
                ("", before, "aeg"),
                ("q.insertBefore(c,f)", moved, "aeg"),
                ("p.insertBefore(c,d)", before, "aeg"),
            ],
        );
    }
}

#[test]
fn attribute_presence_and_class_units() {
    exercise(
        SPANS,
        "span",
        "abcdefg",
        ":nth-child(2 of .hit, [data-hit])",
        [
            ("", "cf", "aeg"),
            ("b.setAttribute('data-hit','')", "bf", "aeg"),
            ("b.removeAttribute('data-hit')", "cf", "aeg"),
            (
                r"b.setAttribute('class','\uD800 hit'); if (b.matches('.\uFFFD') || b.getAttribute('class')!=='\uD800 hit') throw Error('units')",
                "bf",
                "aeg",
            ),
        ],
    );
}

#[test]
fn option_membership() {
    let html="<select multiple><option id=a selected>A</option><option id=b>B</option><option id=c selected>C</option></select>";
    for (selector, initial, added) in [
        (":checked", "ac", "abc"),
        (":nth-child(2 of :checked)", "c", "b"),
        (":nth-last-child(2 of :checked)", "a", "b"),
    ] {
        exercise(
            html,
            "option",
            "abc",
            selector,
            [
                ("", initial, "a"),
                ("b.setAttribute('selected','')", added, "a"),
                ("b.removeAttribute('selected')", initial, "a"),
            ],
        );
    }
}

#[test]
fn selector_is_and_selector_where_membership_and_moves() {
    for (i, (name, filter)) in [
        ("nth-child", ".hit"),
        ("nth-last-child", ".hit"),
        ("nth-child", ".group > .hit"),
        ("nth-last-child", ".group > .hit"),
    ]
    .into_iter()
    .enumerate()
    {
        for selector in [
            format!(":{name}(2 of :is({filter},:unknown))"),
            format!(":is(:{name}(2 of {filter}),:unknown)"),
            format!(":{name}(2 of :where({filter},:unknown))"),
            format!(":where(:{name}(2 of {filter}),:unknown)"),
        ] {
            exercise(
                SPANS,
                "span",
                "abcdefg",
                &selector,
                EDITS.map(|(edit, result, first)| (edit, result[i], first)),
            );
        }
    }
}

#[test]
fn selector_is_live_edits_and_static_results() {
    live_edits("is");
}

#[test]
fn selector_where_live_edits_and_static_results() {
    live_edits("where");
}

fn live_edits(name: &str) {
    let selector = format!("span:{name}(.group > .hit,#chosen,:unknown)");
    let (mut state, browser) = build_test_content_state(
        "<div id=p class=group><span id=a class=hit></span><span id=b></span><span id=c></span></div>",
        &format!("span {{background-color:white}} {selector} {{background-color:green}} span.hit {{background-color:red}}"),
    );
    count_display_lists(&browser);
    let doc = state.pipeline.document;
    let [a, b, c] = ["a", "b", "c"].map(|id| state.pipeline.dom.find_by_id(doc, id).unwrap());
    eval(
        &mut state,
        "for (const id of ['a','b','c','p']) window[id]=document.getElementById(id);",
    );
    let mut frame = std::time::Instant::now();
    for (edit, hits, red) in [
        ("", "a", false),
        ("b.setAttribute('id','chosen')", "ab", false),
        ("p.insertBefore(b,a)", "ba", false),
        ("p.removeAttribute('class')", "b", true),
        ("p.setAttribute('class','group')", "ba", false),
        ("p.insertBefore(b,c)", "ab", false),
        ("b.setAttribute('id','b')", "a", false),
        ("a.removeAttribute('class')", "", false),
        ("a.setAttribute('class','hit')", "a", false),
    ] {
        let before = state.pipeline.dom.inclusive_descendants_version(doc);
        eval(
            &mut state,
            &format!(
                r"
            (() => {{
                const s='{selector}';
                const saved=document.querySelectorAll(s);
                const old=[];
                for (let i=0;i<saved.length;i++) old.push(saved[i]);
                const order=()=>{{
                    const nodes=document.querySelectorAll('span');
                    const result=[];
                    for (let i=0;i<nodes.length;i++) result.push(nodes[i]);
                    return result;
                }};
                const prior=order();
                {edit};
                const after=order();
                if ({attr} && prior.some((x,i)=>after[i]!==x)) throw Error('order');
                if (saved.length!==old.length || old.some((x,i)=>saved[i]!==x)) throw Error('static');
                const expected='{hits}'.split('').map(id=>window[id]);
                const list=document.querySelectorAll(s);
                if (list.length!==expected.length || expected.some((x,i)=>list[i]!==x)) throw Error('list');
                if (document.querySelector(s)!==(expected[0] || null)) throw Error('first');
                for (const x of [a,b,c]) {{
                    const hit=expected.includes(x);
                    if (x.matches(s)!==hit || x.closest(s)!==(hit?x:null)) throw Error('match');
                }}
            }})();
        ",
                attr = edit.contains("Attribute")
            ),
        );
        let after = state.pipeline.dom.inclusive_descendants_version(doc);
        if !edit.is_empty() {
            assert_ne!(before, after);
            PRE_VERSION_RENDER.with(|v| v.set(None));
            assert!(pump_turn_within(&mut state, &mut frame, Duration::ZERO).is_continue());
            assert_eq!(PRE_VERSION_RENDER.with(std::cell::Cell::get), Some(false));
            assert_eq!(count_display_lists(&browser), 1);
        }
        assert_eq!(state.last_render_dom_version, after);
        for (id, node) in [('a', a), ('b', b), ('c', c)] {
            let expected = if id == 'a' && (red || (name == "where" && hits.contains(id))) {
                CssColor::RED
            } else if hits.contains(id) {
                CssColor::new(0, 128, 0, 255)
            } else {
                CssColor::WHITE
            };
            assert_eq!(
                state
                    .pipeline
                    .dom
                    .world()
                    .get::<&ComputedStyle>(node)
                    .unwrap()
                    .background_color,
                expected,
                "{edit} {id}"
            );
        }
        assert!(pump_turn_within(&mut state, &mut frame, Duration::ZERO).is_continue());
        assert_eq!(count_display_lists(&browser), 0);
    }
}
