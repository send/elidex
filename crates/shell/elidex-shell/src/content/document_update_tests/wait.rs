//! When a document is updated: the reasons that stay, the wait, and hidden documents.

use std::time::Instant;

use super::super::event_loop::idle_wait_timeout;
use super::super::message_dispatch::handle_message;
use super::super::test_support::{eval, glyphs, sent, take_updates, Browser};
use super::super::{ContentState, DEFAULT_POLL_INTERVAL, FRAME_INTERVAL};
use super::{child, number, page, settle, turn, FONT};
use crate::ipc::BrowserToContent;
use crate::screen::check::SCREEN_PASSES;

fn visibility(state: &mut ContentState, visible: bool) {
    let message = BrowserToContent::VisibilityChanged { visible };
    assert!(handle_message(message, state));
}

/// The wait of a loop whose last frame was now.
fn wait(state: &mut ContentState) -> std::time::Duration {
    let now = Instant::now();
    idle_wait_timeout(state, now, now)
}

/// T5: the page calls `observe()` in the `load` listener of an `<iframe>` and changes
/// nothing; the target is out of view.
#[test]
fn a_target_that_a_load_listener_observes_gets_one_update() {
    let (mut state, _browser) =
        page("<div style='height:3000px'></div><div id=t style='height:10px'></div>");
    eval(
        &mut state.pipeline,
        "globalThis.n = 0;
         const f = document.createElement('iframe'); f.srcdoc = '<p></p>';
         f.addEventListener('load', () => new IntersectionObserver(() => { n++ },
             { threshold: 0.5 }).observe(document.getElementById('t')));
         document.body.appendChild(f);",
    );
    // The insertion, then the load.
    turn(&mut state);
    assert_eq!(number(&mut state.pipeline, "n"), 0.0);
    take_updates(&mut state);
    turn(&mut state);
    assert_eq!(take_updates(&mut state).0, 1);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
    for _ in 0..5 {
        turn(&mut state);
    }
    assert_eq!(take_updates(&mut state).0, 0);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
}

/// T6: an observer of a frame changes the size of its target every time.
#[test]
fn an_observer_that_always_changes_its_target_updates_once_a_frame_interval() {
    let (mut state, browser) =
        page("<iframe id=f srcdoc='<div id=c style=\"width:10px;height:10px\"></div>'></iframe>");
    eval(
        child(&mut state, "f"),
        "const c = document.getElementById('c'); let w = 10;
         new ResizeObserver(() => c.setAttribute('style', 'height:10px;width:' + ++w + 'px'))
             .observe(c);",
    );
    settle(&mut state, &browser);
    for _ in 0..3 {
        turn(&mut state);
        assert_eq!(take_updates(&mut state), (0, 1));
    }
    let now = Instant::now();
    let wait = idle_wait_timeout(&mut state, now, now);
    assert!(
        wait > std::time::Duration::ZERO && wait <= FRAME_INTERVAL,
        "{wait:?}"
    );
    // Nothing else wakes: the loop comes back when the interval ends, and updates then.
    let mut last = now;
    assert!(super::super::event_loop::pump_turn(&mut state, &mut last).is_continue());
    assert!(Instant::now() >= now + wait);
    assert_eq!(take_updates(&mut state), (0, 1));
}

/// The style and input of a frame whose observer sets the value of the input.
fn input_frame() -> String {
    format!("<iframe id=f srcdoc=\"{FONT}<input id=i><div id=c></div>\"></iframe>")
}

/// T13: an intersection observer of the frame sets the value of an `<input>` there.
#[test]
fn what_an_observer_of_a_frame_changes_is_in_the_next_update_of_the_frame() {
    let (mut state, _browser) = page(&input_frame());
    eval(
        child(&mut state, "f"),
        "new IntersectionObserver(() => { document.getElementById('i').value = 'text' })
             .observe(document.getElementById('c'))",
    );
    turn(&mut state);
    assert_eq!(glyphs(&child(&mut state, "f").display_list), 0);
    take_updates(&mut state);
    turn(&mut state);
    assert_eq!(take_updates(&mut state), (0, 1));
    assert_eq!(glyphs(&child(&mut state, "f").display_list), 4);
}

/// T15: a hidden page observes a target.
#[test]
fn a_target_of_a_hidden_document_is_no_reason() {
    let (mut state, browser) = page("<div id=t style='height:10px'></div>");
    visibility(&mut state, false);
    settle(&mut state, &browser);
    eval(
        &mut state.pipeline,
        "new IntersectionObserver(() => {}).observe(document.getElementById('t'));
         new ResizeObserver(() => {}).observe(document.getElementById('t'));",
    );
    for _ in 0..5 {
        turn(&mut state);
    }
    assert_eq!(take_updates(&mut state), (0, 0));
}

/// A target that is out of view, under a spacer that a change of style removes.
const BELOW: &str = "<body><div id=s style='height:3000px'></div>
    <div id=t style='height:10px'></div></body>";
const WATCH: &str = "globalThis.n = 0;
    new IntersectionObserver(es => es.forEach(() => { n++ }), { threshold: [0, 0.5] })
        .observe(document.getElementById('t'));";
const RAISE: &str = "document.getElementById('s').setAttribute('style', 'height:0')";

/// T16: the page is hidden when a change of style brings the reported target into view.
#[test]
fn no_observer_is_called_in_a_hidden_document() {
    let (mut state, browser) = page(BELOW);
    eval(&mut state.pipeline, WATCH);
    settle(&mut state, &browser);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
    visibility(&mut state, false);
    eval(&mut state.pipeline, RAISE);
    turn(&mut state);
    turn(&mut state);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
}

/// T17: T16 in a frame; then the page becomes visible and nothing else changes.
#[test]
fn a_frame_that_becomes_visible_calls_its_observer() {
    let inner = BELOW
        .replace("<body>", "")
        .replace("</body>", "")
        .replace('\'', "\"");
    let (mut state, browser) = page(&format!("<iframe id=f srcdoc='{inner}'></iframe>"));
    eval(child(&mut state, "f"), WATCH);
    settle(&mut state, &browser);
    assert_eq!(number(child(&mut state, "f"), "n"), 1.0);
    visibility(&mut state, false);
    eval(child(&mut state, "f"), RAISE);
    turn(&mut state);
    turn(&mut state);
    assert_eq!(number(child(&mut state, "f"), "n"), 1.0);
    visibility(&mut state, true);
    turn(&mut state);
    assert_eq!(number(child(&mut state, "f"), "n"), 2.0);
}

/// T20: a CSS animation runs in the frame and nothing else happens.
#[test]
fn an_animation_in_a_frame_updates_the_frame_at_each_frame_interval() {
    let (mut state, _browser) = page(
        "<iframe id=f srcdoc='<style>@keyframes k { to { opacity: 0 } }
             div { animation: k 20s linear infinite }</style><div>x</div>'></iframe>",
    );
    for _ in 0..3 {
        turn(&mut state);
        assert_eq!(take_updates(&mut state), (0, 1));
    }
}

/// U16: a frame below a shadow root that is attached to its host but not among the host's
/// children. The page is connected to it and the wait counts it, so it has to be updated.
#[test]
fn a_frame_below_a_physically_detached_shadow_root_is_updated_and_then_idle() {
    let (mut state, _browser) = page("<section id=host></section>");
    eval(
        &mut state.pipeline,
        "globalThis.r = document.getElementById('host').attachShadow({ mode: 'open' })",
    );
    let dom = &mut state.pipeline.dom;
    let host = dom.find_by_id(state.pipeline.document, "host").unwrap();
    let root = dom.get_shadow_root(host).unwrap();
    assert!(dom.remove_child(host, root));
    eval(
        &mut state.pipeline,
        "const f = document.createElement('iframe'); f.srcdoc = '<p>x</p>'; r.appendChild(f)",
    );
    state.page_changed();
    for _ in 0..4 {
        turn(&mut state);
    }
    assert!(state.iframes.iter().next().is_some(), "precondition");
    assert!(take_updates(&mut state).1 > 0);
    turn(&mut state);

    assert_eq!(take_updates(&mut state), (0, 0));
    assert_eq!(wait(&mut state), DEFAULT_POLL_INTERVAL);
}

/// U17: script of a settled frame scrolls its window and changes nothing else.
#[test]
fn a_scroll_by_script_of_a_frame_updates_the_frame_once() {
    let (mut state, _browser) =
        page("<iframe id=f srcdoc='<div style=\"height:3000px\">x</div>'></iframe>");
    eval(child(&mut state, "f"), "window.scrollTo(0, 100)");
    turn(&mut state);

    assert_eq!(take_updates(&mut state), (0, 1));
    assert!(child(&mut state, "f").display_list.iter().any(|item| {
        matches!(item, elidex_render::DisplayItem::PushScrollOffset { scroll_offset }
            if scroll_offset.y == 100.0)
    }));
    turn(&mut state);
    assert_eq!(take_updates(&mut state), (0, 0));
    assert_eq!(wait(&mut state), DEFAULT_POLL_INTERVAL);
}

/// U1: the version, a scroll by script and a canvas draw answer alike to both questions.
#[test]
fn render_changed_and_needs_update_give_the_same_answer() {
    let (mut state, _browser) =
        page("<canvas id=cv width=10 height=10></canvas><div style='height:3000px'></div>");
    eval(
        &mut state.pipeline,
        "const x = document.getElementById('cv').getContext('2d')",
    );
    for (script, changed) in [
        (
            "document.body.appendChild(document.createElement('p'))",
            true,
        ),
        ("window.scrollTo(0, 100)", true),
        ("x.fillRect(0, 0, 5, 5)", true),
        ("1", false),
    ] {
        state.page_changed();
        assert!(!state.pipeline.needs_update(), "settled before {script}");
        let before = state.pipeline.render_inputs();
        eval(&mut state.pipeline, script);
        assert_eq!(state.pipeline.render_changed(&before), changed, "{script}");
        assert_eq!(state.pipeline.needs_update(), changed, "{script}");
    }
}

/// Generated content, a form, a canvas, an image and a box for observers.
fn everything(style: &str) -> String {
    format!(
        "<style>p::before {{ content: \"a\" }} @keyframes k {{ to {{ opacity: 0 }} }} {style}</style>
         <p id=q>x</p><form><input value=v></form><canvas id=cv width=10 height=10></canvas>
         <img id=m><div id=t style=\"width:10px;height:10px\"></div>"
    )
}

fn set_up_everything(p: &mut crate::PipelineResult) {
    let image = p.dom.find_by_id(p.document, "m").unwrap();
    let data = elidex_ecs::ImageData {
        pixels: vec![255; 16].into(),
        width: 2,
        height: 2,
    };
    p.dom.set_image_fixture(image, Some(data));
    eval(
        p,
        "document.getElementById('cv').getContext('2d').fillRect(0, 0, 5, 5);
         const t = document.getElementById('t');
         new ResizeObserver(() => {}).observe(t);
         new IntersectionObserver(() => {}).observe(t);",
    );
}

/// U2: a page and a frame with all of these are idle once they have settled.
fn assert_idle(style: &str) {
    let inner = everything(style).replace('\'', "\"");
    let (mut state, browser): (ContentState, Browser) = page(&format!(
        "{}<iframe id=f srcdoc='{inner}'></iframe>",
        everything(style)
    ));
    set_up_everything(&mut state.pipeline);
    set_up_everything(child(&mut state, "f"));
    settle(&mut state, &browser);
    for _ in 0..5 {
        turn(&mut state);
        assert_eq!(take_updates(&mut state), (0, 0), "{style}");
    }
    assert!(sent(&browser).is_empty(), "{style}");
    assert_eq!(wait(&mut state), DEFAULT_POLL_INTERVAL, "{style}");
}

/// U2
#[test]
fn a_settled_page_with_generated_content_and_observers_stays_idle() {
    assert_idle("");
}

/// U2, with a paused animation beside the generated content.
#[test]
fn a_paused_animation_leaves_the_page_idle() {
    assert_idle("#q { animation: k 20s paused }");
}

/// U12: a page that loads background images has an observer that reads the layout in each
/// call. A paused animation keeps the boxes of an update from being used again, so each
/// read publishes boxes that the list does not have.
#[test]
fn an_observer_that_only_reads_the_layout_leaves_the_page_idle() {
    let _off = crate::screen::check::check_off();
    let (mut state, browser) = page(
        "<style>@keyframes k { to { opacity: 0 } } #a { animation: k 20s paused }</style>
         <div id=a>x</div><div id=t style='width:10px;height:10px'>x</div>",
    );
    state.pipeline.backgrounds = Some(Box::default());
    eval(
        &mut state.pipeline,
        "globalThis.n = 0; const t = document.getElementById('t');
         new ResizeObserver(() => { n++; t.innerText }).observe(t);",
    );
    settle(&mut state, &browser);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
    eval(
        &mut state.pipeline,
        "t.setAttribute('style', 'width:20px;height:10px')",
    );
    let before = SCREEN_PASSES.get();
    turn(&mut state);
    assert_eq!(take_updates(&mut state).0, 1);
    assert_eq!(number(&mut state.pipeline, "n"), 2.0);
    assert!(SCREEN_PASSES.get() > before + 1, "the read lays out");
    assert!(state.pipeline.background_current());
    for _ in 0..3 {
        turn(&mut state);
    }

    assert_eq!(take_updates(&mut state).0, 0);
}

/// U13: a page that loads background images has an observer that makes an element outside
/// the document and reads the layout. No version shows the element, and the list has other
/// boxes than those of the read, so its images are chosen in one more update.
#[test]
fn an_observer_that_changes_no_rendered_node_and_reads_gets_one_more_update() {
    let (mut state, browser) =
        page("<div id=t style='width:10px;height:10px;background:url(data:,bad)'>x</div>");
    state.pipeline.backgrounds = Some(Box::default());
    settle(&mut state, &browser);
    eval(
        &mut state.pipeline,
        "globalThis.n = 0; const t = document.getElementById('t');
         new ResizeObserver(() => {
             n++; document.createElement('p').setAttribute('class', 'c'); t.innerText;
         }).observe(t);",
    );
    turn(&mut state);
    assert_eq!(take_updates(&mut state).0, 1);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
    turn(&mut state);
    assert_eq!(take_updates(&mut state).0, 1);
    assert!(state.pipeline.background_current());
    for _ in 0..3 {
        turn(&mut state);
    }

    assert_eq!(take_updates(&mut state).0, 0);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
}

/// U4: a hidden tab whose page and frame need an update.
#[test]
fn a_hidden_tab_does_not_wait_less_for_an_update() {
    let (mut state, browser) = page("<div></div><iframe id=f srcdoc='<p></p>'></iframe>");
    visibility(&mut state, false);
    settle(&mut state, &browser);
    eval(
        &mut state.pipeline,
        "document.body.appendChild(document.createElement('p'))",
    );
    eval(
        child(&mut state, "f"),
        "document.body.appendChild(document.createElement('p'))",
    );
    assert!(state.pipeline.needs_update() && child(&mut state, "f").needs_update());
    assert_eq!(wait(&mut state), DEFAULT_POLL_INTERVAL);
}
