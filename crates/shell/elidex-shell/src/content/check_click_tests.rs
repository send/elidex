//! What a click on a check box or a radio button, and Space, do to its state.

use super::super::error_document_tests::click;
use super::super::form_input::handle_label_click;
use super::super::iframe::{dispatch_click_in_pipeline, IframeHandle};
use super::super::test_support::{
    base, build_test_content_state_with_url, by_id, entity, eval, probe_body_attr, user_key,
    Browser,
};
use super::super::ContentState;
use super::{handle_click, set_focus};
use crate::ipc::{ModifierState, MouseClickEvent};
use crate::PipelineResult;

fn page(body: &str, script: &str) -> (ContentState, Browser) {
    let html = format!("<!DOCTYPE html><html><body>{body}</body></html>");
    let (mut state, browser) = build_test_content_state_with_url(&html, base());
    eval(
        &mut state.pipeline,
        "globalThis.t = document.getElementById('t'); globalThis.seen = '';",
    );
    eval(&mut state.pipeline, script);
    (state, browser)
}

fn logged(state: &mut ContentState, expression: &str) -> String {
    logged_in(&mut state.pipeline, expression)
}

fn logged_in(pipeline: &mut PipelineResult, expression: &str) -> String {
    eval(
        pipeline,
        &format!("document.body.setAttribute('data-log', [{expression}].join())"),
    );
    probe_body_attr(pipeline, "data-log").expect("a log")
}

/// The middle of the box of `#id`.
fn middle(pipeline: &PipelineResult, id: &str) -> elidex_plugin::Point {
    pipeline
        .dom
        .world()
        .get::<&elidex_plugin::LayoutBox>(by_id(pipeline, id))
        .expect("a layout box")
        .border_box()
        .center()
}

fn press(point: elidex_plugin::Point) -> MouseClickEvent {
    MouseClickEvent {
        point,
        client_point: point.to_f64(),
        button: 0,
        mods: ModifierState::default(),
        placement_seq: 0,
    }
}

/// What a test does to the page.
type Act = fn(&mut ContentState);

/// HTML §4.10.5: the click changed the checkedness before its listeners, so the dirty
/// checkedness flag is set, and canceling the click does not clear it.
#[test]
fn a_canceled_click_sets_the_dirty_checkedness_flag() {
    let label = |state: &mut ContentState| {
        let label = entity(state, "l");
        handle_label_click(state, label, false);
    };
    let mouse = |state: &mut ContentState| click(state, "t");
    let nothing = |_: &mut ContentState| {};
    let ways: [(&str, Act, &str); 3] = [
        ("mouse", mouse, "false,true"),
        ("label", label, "false,true"),
        ("control", nothing, "true,true"),
    ];
    for kind in ["checkbox", "radio"] {
        for (name, act, expected) in ways {
            let (mut state, _browser) = page(
                &format!("<label id=l for=t>x</label><input type={kind} id=t>"),
                "t.addEventListener('click', (e) => e.preventDefault())",
            );
            act(&mut state);
            eval(&mut state.pipeline, "t.defaultChecked = true");
            assert_eq!(
                logged(&mut state, "t.checked, t.defaultChecked"),
                expected,
                "{kind} {name}"
            );
        }
    }
}

const CANCEL: &str = "globalThis.t = document.getElementById('t'); globalThis.seen = 0; \
    t.addEventListener('click', (e) => { seen++; e.preventDefault(); })";
const LATER: &str = "t.defaultChecked = true";

/// The same in a frame, which shares the thread of the page or has its own.
#[test]
fn a_canceled_click_in_a_frame_sets_the_dirty_checkedness_flag() {
    let (mut state, _browser) = page(
        "<iframe id=frame srcdoc='<body><input type=checkbox id=t>'></iframe>",
        "",
    );
    let element = entity(&state, "frame");
    let frame =
        |state: &mut ContentState, run: &mut dyn FnMut(&mut PipelineResult)| match &mut state
            .iframes
            .get_mut(element)
            .expect("a frame")
            .handle
        {
            IframeHandle::InProcess(frame) => run(&mut frame.pipeline),
            IframeHandle::OutOfProcess(_) => panic!("the frame has its own thread"),
        };
    let mut inner = elidex_plugin::Point::default();
    frame(&mut state, &mut |p| {
        eval(p, CANCEL);
        inner = middle(p, "t");
    });
    let origin = state
        .pipeline
        .dom
        .world()
        .get::<&elidex_plugin::LayoutBox>(element)
        .expect("a layout box")
        .content
        .origin;
    let point = elidex_plugin::Point::new(origin.x + inner.x, origin.y + inner.y);
    handle_click(&mut state, &press(point));
    frame(&mut state, &mut |p| {
        eval(p, LATER);
        assert_eq!(logged_in(p, "seen, t.checked"), "1,false");
    });

    let (mut thread, _browser) = page("<input type=checkbox id=t>", CANCEL);
    let point = middle(&thread.pipeline, "t");
    dispatch_click_in_pipeline(&mut thread.pipeline, &press(point));
    eval(&mut thread.pipeline, LATER);
    assert_eq!(logged(&mut thread, "seen, t.checked"), "1,false");
}

/// After Space the `checked` attribute does not change the checkedness.
#[test]
fn space_sets_the_dirty_checkedness_flag() {
    for kind in ["checkbox", "radio"] {
        let (mut state, _browser) = page(&format!("<input type={kind} id=t>"), "");
        let target = entity(&state, "t");
        set_focus(&mut state.pipeline, target);
        user_key(&mut state, " ");
        assert_eq!(logged(&mut state, "t.checked"), "true", "{kind}");
        eval(
            &mut state.pipeline,
            "t.defaultChecked = true; t.defaultChecked = false",
        );
        assert_eq!(logged(&mut state, "t.checked"), "true", "{kind}");
    }
}
