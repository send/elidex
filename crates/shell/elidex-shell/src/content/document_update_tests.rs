//! The updates of a page and its frames
//! (`docs/plans/2026-12-frame-display-lists.md` §9, PR 3). The cells are split by subject
//! into the modules below; what they share is here.

#[cfg(test)]
mod focus;
#[cfg(test)]
mod order;
#[cfg(test)]
mod script;
#[cfg(test)]
mod wait;
#[cfg(test)]
mod wheel;

use std::time::Instant;

use elidex_plugin::{CssColor, Point, Vector};
use elidex_render::{DisplayItem, DisplayList};

use super::test_support::{
    base, build_test_content_state, build_test_content_state_with_url, drain_browser, entity, eval,
    iframe_entity, in_process_entry, run_oop_and_collect_posts, synth_loaded, take_updates,
    Browser,
};
use super::{event_handlers, iframe, ContentState, FRAME_INTERVAL};
use crate::ipc::BrowserToContent;

/// An `<input>` with a font that the test machines have, so that its value paints glyphs.
const FONT: &str = "<style>* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans }
    </style>";

/// One turn, with a frame interval gone since the last frame.
fn turn(state: &mut ContentState) {
    let mut last = Instant::now().checked_sub(FRAME_INTERVAL).unwrap();
    assert!(super::event_loop::pump_turn(state, &mut last).is_continue());
}

/// Run turns until the loads have ended, then forget the messages and counts.
fn settle(state: &mut ContentState, browser: &Browser) {
    for _ in 0..4 {
        turn(state);
    }
    state.send_picture();
    drain_browser(browser);
    take_updates(state);
}

/// A settled page.
fn page(html: &str) -> (ContentState, Browser) {
    let (mut state, browser) = build_test_content_state_with_url(html, base());
    settle(&mut state, &browser);
    (state, browser)
}

/// The document of the frame in the page's thread whose element has `id`.
fn child<'a>(state: &'a mut ContentState, id: &str) -> &'a mut crate::PipelineResult {
    let element = entity(state, id);
    match &mut state.iframes.get_mut(element).unwrap().handle {
        iframe::IframeHandle::InProcess(ip) => &mut ip.pipeline,
        iframe::IframeHandle::OutOfProcess(_) => panic!("expected an in-process frame"),
    }
}

/// The number that `expression` has in the document.
fn number(p: &mut crate::PipelineResult, expression: &str) -> f64 {
    p.runtime.eval_f64(expression)
}

/// The text that the document has stored for its origin under `log`, checked against `want`.
#[track_caller]
fn assert_log(p: &mut crate::PipelineResult, want: &str) {
    eval(
        p,
        &format!(
            "{{ const got = localStorage.getItem('log') || '';
                if (got !== '{want}') throw Error(got) }}"
        ),
    );
}

/// Script that appends `item` to the log of the origin, which the page and its frames share.
fn log(item: &str) -> String {
    format!("localStorage.setItem('log', (localStorage.getItem('log') || '') + '{item};')")
}

fn click(state: &mut ContentState, x: f32, y: f32) {
    let click = crate::ipc::MouseClickEvent {
        point: Point::new(x, y),
        client_point: Point::new(f64::from(x), f64::from(y)),
        button: 0,
        mods: crate::ipc::ModifierState::default(),
        placement_seq: 0,
    };
    event_handlers::handle_click(state, &click);
}

/// Put a wheel scroll down by `delta` in the channel, for the next turn.
fn wheel(browser: &Browser, delta: f64) {
    browser
        .send(BrowserToContent::MouseWheel {
            delta: Vector::new(0.0, delta),
            point: Point::new(5.0, 5.0),
            placement_seq: 0,
        })
        .unwrap();
}

fn has_rect(list: &DisplayList, wanted: CssColor) -> bool {
    super::picture_tests::paints(list, wanted)
}

/// Whether the list draws an image whose first pixel is `rgba`.
fn has_pixel(list: &DisplayList, rgba: [u8; 4]) -> bool {
    list.iter().any(|item| {
        matches!(item, DisplayItem::Image { pixels, .. } if pixels.data().starts_with(&rgba))
    })
}

fn frame(state: &mut ContentState) -> &mut crate::PipelineResult {
    let entity = iframe_entity(state);
    match &mut state.iframes.get_mut(entity).unwrap().handle {
        iframe::IframeHandle::InProcess(ip) => &mut ip.pipeline,
        iframe::IframeHandle::OutOfProcess(_) => panic!("expected an in-process frame"),
    }
}

fn turns(state: &mut ContentState) {
    let mut last = std::time::Instant::now();
    for _ in 0..3 {
        assert!(super::event_loop::pump_turn(state, &mut last).is_continue());
    }
}

/// T4
#[test]
fn a_resize_in_a_frame_calls_the_observer_of_the_frame() {
    let (mut state, _browser) = build_test_content_state(
        r#"<iframe srcdoc="<div id=box style='width:10px;height:10px'></div>"></iframe>"#,
        "",
    );
    turns(&mut state);
    eval(
        frame(&mut state),
        "globalThis.widths = '';
         const box = document.getElementById('box');
         new ResizeObserver(es => es.forEach(e => { widths += e.contentRect.width + ' ' }))
             .observe(box);
         setTimeout(() => {}, 0);",
    );
    turns(&mut state);
    eval(
        frame(&mut state),
        "if (widths !== '10 ') throw Error('first: ' + widths);
         box.setAttribute('style', 'width:20px;height:10px');
         setTimeout(() => {}, 0);",
    );
    turns(&mut state);
    eval(
        frame(&mut state),
        "if (widths !== '10 20 ') throw Error('second: ' + widths)",
    );
    assert!(in_process_entry(&state).pipeline.is_visible());
}

/// T23
#[test]
fn an_intersection_in_a_frame_with_its_own_thread_calls_the_observer_of_the_frame() {
    let loaded = synth_loaded(
        "<div id=root style='width:50px;height:50px'>
           <div id=box style='width:10px;height:10px'></div></div>
         <script>
           new IntersectionObserver(
             es => es.forEach(e => parent.postMessage('seen:' + e.isIntersecting, '*')),
             { root: document.getElementById('root') },
           ).observe(document.getElementById('box'));
         </script>",
        "https://other.example/",
    );
    let entry = iframe::make_out_of_process_entry(
        loaded,
        crate::PreEvalFrameState {
            origin: elidex_plugin::SecurityOrigin::opaque(),
            sandbox_flags: elidex_plugin::parse_sandboxing_directive("allow-scripts"),
            iframe_depth: 1,
            credentialless: false,
            referrer: None,
            about_base_url: None,
            top_level_creation_url: None,
            srcdoc_referrer_source: None,
        },
        crate::ipc::DeviceFacts::default(),
        std::sync::Arc::default(),
        crate::DocumentActivation::new(true),
        elidex_plugin::SecurityOrigin::opaque(),
    );
    let posts: Vec<_> = run_oop_and_collect_posts(entry)
        .into_iter()
        .map(|(data, _)| data)
        .collect();
    assert_eq!(posts.len(), 1, "{posts:?}");
    assert!(posts[0].contains("seen:true"), "{posts:?}");
}
