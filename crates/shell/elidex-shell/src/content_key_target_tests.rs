//! Key events in a content document (HTML §6.6.4, "When a key event is to be
//! routed in a top-level traversable", and §6.6.5 for Tab).

use elidex_dom_api::focus::current_focus;
use elidex_ecs::Entity;

use super::event_handlers::{handle_key, try_route_click_to_iframe};
use super::focus::set_focus;
use super::test_support::{
    base, build_test_content_state, build_test_content_state_with_url, drain_browser, entity, eval,
    event_log, fire_frame_loads, forget_sends, iframe_entity, log_listener_js, take_sends,
    take_updates, user_key, Browser,
};
use super::{iframe, ContentState};
use crate::ipc::ModifierState;

/// Logs `type@where` for each key event that reaches `document` or `window`.
const LOGGER: &str = concat!(
    log_listener_js!(),
    "const at = (t, e) => t + '@' + (e.target === document.body ? 'body' : e.target.id); \
    for (const t of ['keydown', 'keyup']) { listen(document, t, at); listen(window, t, at); }"
);

const BOTH: &str = "keydown@body,keydown@body,keyup@body,keyup@body";

fn setup(body: &str) -> (ContentState, Browser) {
    let html = format!("<!DOCTYPE html><html><body>{body}</body></html>");
    let (mut state, browser) = build_test_content_state(&html, "");
    state.page_changed();
    drain_browser(&browser);
    (state, browser)
}

fn keyup(state: &mut ContentState, k: &str) {
    handle_key(state, "keyup", k, "", false, ModifierState::default());
}

/// A parent with a clicked in-process frame whose document is `body`.
fn setup_frame(body: &str) -> (ContentState, Browser, Entity) {
    let (mut state, browser) = build_test_content_state_with_url(
        "<body style='margin:0'><iframe></iframe></body>",
        base(),
    );
    let frame = iframe_entity(&state);
    state
        .pipeline
        .dom
        .set_attribute(frame, "srcdoc", format!("<body>{body}</body>"));
    iframe::rescan_iframes_by_diff(&mut state);
    fire_frame_loads(&mut state);
    state.page_changed();
    let click = crate::ipc::MouseClickEvent {
        point: elidex_plugin::Point::new(5.0, 5.0),
        client_point: elidex_plugin::Point::new(5.0, 5.0),
        button: 0,
        mods: ModifierState::default(),
        placement_seq: 0,
    };
    let hit = state.pipeline.hit_test(click.point).unwrap();
    assert_eq!(hit.target.entity(), frame);
    assert!(try_route_click_to_iframe(&mut state, &hit, &click));
    state.page_changed();
    drain_browser(&browser);
    (state, browser, frame)
}

fn frame_pipeline(state: &mut ContentState, frame: Entity) -> &mut crate::PipelineResult {
    let iframe::IframeHandle::InProcess(ip) = &mut state.iframes.get_mut(frame).unwrap().handle
    else {
        panic!("the frame is in-process")
    };
    &mut ip.pipeline
}

/// The updates of the page and of its frame, and the messages, that `run` causes.
fn cost(state: &mut ContentState, run: impl FnOnce(&mut ContentState)) -> ((u32, u32), usize) {
    take_updates(state);
    forget_sends(state);
    run(state);
    (take_updates(state), take_sends(state))
}

#[test]
fn keys_reach_listeners_at_the_body_when_nothing_has_focus() {
    let (mut state, _browser) = setup("");
    eval(&mut state.pipeline, LOGGER);
    user_key(&mut state, "a");
    keyup(&mut state, "a");
    assert_eq!(event_log(&state.pipeline), BOTH);
}

#[test]
fn keys_reach_listeners_in_a_clicked_frame() {
    let (mut state, _browser, frame) = setup_frame("");
    eval(frame_pipeline(&mut state, frame), LOGGER);
    user_key(&mut state, "a");
    keyup(&mut state, "a");
    assert_eq!(event_log(frame_pipeline(&mut state, frame)), BOTH);
}

#[test]
fn keys_reach_listeners_in_a_frame_thread() {
    let (mut state, _browser) = setup("");
    eval(&mut state.pipeline, LOGGER);
    for t in ["keydown", "keyup"] {
        let mods = ModifierState::default();
        iframe::dispatch_key_in_pipeline(&mut state.pipeline, t, "a", "", false, mods);
    }
    assert_eq!(event_log(&state.pipeline), BOTH);
}

#[test]
fn event_handlers_are_listeners() {
    let mark = "document.body.setAttribute('data-log','called')";
    for (body_attr, script) in [
        (format!("onkeydown=\"{mark}\""), String::new()),
        (
            String::new(),
            format!("document.onkeydown = () => {{ {mark} }};"),
        ),
        (
            String::new(),
            format!("window.onkeydown = () => {{ {mark} }};"),
        ),
    ] {
        let html = format!("<!DOCTYPE html><html><body {body_attr}></body></html>");
        let (mut state, _browser) = build_test_content_state(&html, "");
        eval(&mut state.pipeline, &script);
        user_key(&mut state, "a");
        assert_eq!(event_log(&state.pipeline), "called", "{body_attr}{script}");
    }
}

#[test]
fn a_key_that_nothing_hears_costs_nothing() {
    let (mut state, _browser) = setup("<input>");
    assert_eq!(cost(&mut state, |state| user_key(state, "a")), ((0, 0), 0));

    let (mut state, _browser, _) = setup_frame("<input>");
    assert_eq!(cost(&mut state, |state| user_key(state, "a")), ((0, 0), 0));
}

#[test]
fn a_listeners_change_is_shipped() {
    let change = "window.addEventListener('keydown', () => \
        document.body.setAttribute('class', 'x'), true)";
    let (mut state, _browser) = setup("");
    eval(&mut state.pipeline, change);
    assert_eq!(cost(&mut state, |state| user_key(state, "a")).1, 1);

    let (mut state, _browser, frame) = setup_frame("");
    eval(frame_pipeline(&mut state, frame), change);
    assert_eq!(cost(&mut state, |state| user_key(state, "a")).1, 1);
}

#[test]
fn tab_from_the_document_takes_the_first_or_last_area() {
    for (shift, prevent, expected) in [
        (false, false, Some("a")),
        (true, false, Some("c")),
        (false, true, None),
        (true, true, None),
    ] {
        let (mut state, _browser) = setup("<input id=a><input id=b><input id=c>");
        if prevent {
            eval(
                &mut state.pipeline,
                "document.addEventListener('keydown', e => e.preventDefault())",
            );
        }
        let mods = ModifierState {
            shift,
            ..ModifierState::default()
        };
        let shipped = cost(&mut state, |state| {
            handle_key(state, "keydown", "Tab", "", false, mods);
        })
        .1;
        let focused = current_focus(&state.pipeline.dom, state.pipeline.document);
        assert_eq!(focused, expected.map(|id| entity(&state, id)));
        assert_eq!(shipped, 1);
    }
}

fn value(state: &ContentState, id: &str) -> String {
    state
        .pipeline
        .dom
        .world()
        .get::<&elidex_form::FormControlState>(entity(state, id))
        .expect("form control state")
        .value()
        .to_string()
}

#[test]
fn a_key_does_not_type_into_what_its_listener_focuses() {
    let (mut state, _browser) = setup("<input id=i>");
    eval(
        &mut state.pipeline,
        "document.addEventListener('keydown', () => document.getElementById('i').focus())",
    );
    user_key(&mut state, "a");
    assert_eq!(
        current_focus(&state.pipeline.dom, state.pipeline.document),
        Some(entity(&state, "i"))
    );
    assert_eq!(value(&state, "i"), "");
}

#[test]
fn a_key_types_into_the_focused_input() {
    let (mut state, _browser) = setup("<input id=i>");
    eval(&mut state.pipeline, LOGGER);
    let input = entity(&state, "i");
    set_focus(&mut state.pipeline, input);
    user_key(&mut state, "a");
    assert_eq!(value(&state, "i"), "a");
    assert_eq!(event_log(&state.pipeline), "keydown@i,keydown@i");
}

#[test]
fn passive_keydown_promise_cannot_cancel_tab_but_a_later_listener_can() {
    let (mut state, _browser) = setup("<input id=a><input id=b>");
    eval(
        &mut state.pipeline,
        r"
        document.addEventListener('keydown', e => Promise.resolve().then(() => {
            e.preventDefault();
            document.body.setAttribute('data-log', String(e.defaultPrevented));
        }), {passive:true});
    ",
    );
    handle_key(
        &mut state,
        "keydown",
        "Tab",
        "",
        false,
        ModifierState::default(),
    );
    let first = Some(entity(&state, "a"));
    assert_eq!(event_log(&state.pipeline), "false");
    assert_eq!(
        current_focus(&state.pipeline.dom, state.pipeline.document),
        first
    );
    eval(
        &mut state.pipeline,
        "document.addEventListener('keydown',e=>e.preventDefault());",
    );
    handle_key(
        &mut state,
        "keydown",
        "Tab",
        "",
        false,
        ModifierState::default(),
    );
    assert_eq!(
        current_focus(&state.pipeline.dom, state.pipeline.document),
        first
    );
}
