//! Keys that click the focused element (UI Events §3.5.6.1, HTML §6.5).

use super::super::test_support::{
    base, build_test_content_state_with_url, drain_browser, entity, eval, event_log, forget_sends,
    log_listener_js, take_sends, take_updates, user_key, Browser,
};
use super::super::{iframe, ContentState};
use super::{handle_key, set_focus};
use crate::ipc::ModifierState;

/// Logs each event that reaches `document`, and cancels submissions and resets.
const LOGGER: &str = concat!(
    log_listener_js!(),
    "for (const t of ['click', 'submit', 'reset', 'input']) listen(document, t); \
    for (const t of ['submit', 'reset']) document.addEventListener(t, (e) => e.preventDefault()); \
    const t = document.getElementById('t');"
);

/// A page with `body` and the listeners of `script`, whose element `t` has focus.
fn setup(body: &str, script: &str) -> (ContentState, Browser) {
    let html = format!("<!DOCTYPE html><html><body>{body}</body></html>");
    let (mut state, browser) = build_test_content_state_with_url(&html, base());
    eval(&mut state.pipeline, LOGGER);
    eval(&mut state.pipeline, script);
    let target = entity(&state, "t");
    set_focus(&mut state.pipeline, target);
    state.page_changed();
    drain_browser(&browser);
    (state, browser)
}

/// The events that `key` on `t` causes.
fn events(body: &str, script: &str, key: &str) -> String {
    let (mut state, _browser) = setup(body, script);
    user_key(&mut state, key);
    event_log(&state.pipeline)
}

const LINK: &str = "<a id=t href='#there'>x</a>";
const SUBMIT: &str = "<form><button id=t>x</button></form>";

#[test]
fn enter_and_space_click_buttons_and_enter_clicks_links() {
    for (body, enter, space) in [
        (LINK, "click", ""),
        ("<a id=t tabindex=0>x</a>", "", ""),
        (SUBMIT, "click,submit", "click,submit"),
        (
            "<form><input type=submit id=t></form>",
            "click,submit",
            "click,submit",
        ),
        (
            "<form><button type=reset id=t>x</button></form>",
            "click,reset",
            "click,reset",
        ),
        (
            "<form><input type=reset id=t></form>",
            "click,reset",
            "click,reset",
        ),
        ("<button type=button id=t>x</button>", "click", "click"),
        ("<input type=button id=t>", "click", "click"),
        ("<div id=t tabindex=0>x</div>", "", ""),
    ] {
        assert_eq!(events(body, "", "Enter"), enter, "Enter {body}");
        assert_eq!(events(body, "", " "), space, "Space {body}");
        assert_eq!(events(body, "", "a"), "", "a {body}");
    }
}

#[test]
fn enter_follows_the_link() {
    let fragment = |state: &ContentState| {
        let url = state.pipeline.url.as_ref();
        url.and_then(url::Url::fragment).map(str::to_owned)
    };
    for (script, followed) in [
        ("", Some("there")),
        (
            "t.addEventListener('click', (e) => e.preventDefault());",
            None,
        ),
    ] {
        let (mut state, _browser) = setup(LINK, script);
        user_key(&mut state, "Enter");
        assert_eq!(fragment(&state).as_deref(), followed, "{script}");
    }
}

#[test]
fn a_canceled_keydown_clicks_nothing() {
    let script = "t.addEventListener('keydown', (e) => e.preventDefault());";
    for (body, key) in [(LINK, "Enter"), (SUBMIT, "Enter"), (SUBMIT, " ")] {
        assert_eq!(events(body, script, key), "", "{key} {body}");
    }
}

#[test]
fn a_canceled_click_has_no_default_action() {
    let script = "t.addEventListener('click', (e) => e.preventDefault());";
    for key in ["Enter", " "] {
        assert_eq!(events(SUBMIT, script, key), "click", "{key}");
    }
}

#[test]
fn a_disabled_button_gets_no_click() {
    let script = "t.addEventListener('keydown', () => { t.disabled = true; });";
    for key in ["Enter", " "] {
        assert_eq!(events(SUBMIT, script, key), "", "{key}");
    }
}

/// The key that fired the click has no second default action, whatever the element is now:
/// Enter submits nothing implicitly and Space types nothing.
#[test]
fn a_key_that_clicked_does_not_edit() {
    let body = "<form><input type=submit id=t value=v></form>";
    for cancel in ["", " e.preventDefault();"] {
        let script = format!("t.addEventListener('click', (e) => {{ t.type = 'text';{cancel} }});");
        for key in ["Enter", " "] {
            let (mut state, _browser) = setup(body, &script);
            user_key(&mut state, key);
            assert_eq!(event_log(&state.pipeline), "click", "{key:?} {cancel}");
            eval(
                &mut state.pipeline,
                "document.body.setAttribute('data-log', t.value)",
            );
            assert_eq!(event_log(&state.pipeline), "v", "{key:?} {cancel}");
        }
    }
}

#[test]
fn a_repeated_key_clicks_again() {
    let (mut state, _browser) = setup(SUBMIT, "");
    for repeat in [false, true] {
        let mods = ModifierState::default();
        handle_key(&mut state, "keydown", "Enter", "", repeat, mods);
    }
    let mods = ModifierState::default();
    handle_key(&mut state, "keyup", "Enter", "", false, mods);
    assert_eq!(event_log(&state.pipeline), "click,submit,click,submit");
}

/// The click goes to the element that had focus when the key went down.
#[test]
fn a_keydown_listener_may_move_focus_or_remove_the_element() {
    let clicks = "t.addEventListener('click', () => __log.push('t')); \
        document.getElementById('u').addEventListener('click', () => __log.push('u')); \
        t.addEventListener('keydown', () => CHANGE); \
        document.addEventListener('keyup', () => \
            document.body.setAttribute('data-log', __log.join()));";
    let body = "<button type=button id=t>x</button><button type=button id=u>y</button>";
    for (change, expected) in [
        ("document.getElementById('u').focus()", "t,click"),
        ("t.remove()", "t"),
    ] {
        let (mut state, _browser) = setup(body, &clicks.replace("CHANGE", change));
        user_key(&mut state, "Enter");
        let mods = ModifierState::default();
        handle_key(&mut state, "keyup", "Enter", "", false, mods);
        assert_eq!(event_log(&state.pipeline), expected, "{change}");
    }
}

#[test]
fn the_click_carries_the_modifier_keys() {
    let script = "t.addEventListener('click', (e) => { \
        __log.push([e.shiftKey, e.ctrlKey, e.altKey, e.metaKey, e.button, e.bubbles, \
            e.cancelable, e.composed].map(Number).join('')); });";
    let (mut state, _browser) = setup("<button type=button id=t>x</button>", script);
    let mods = ModifierState {
        shift: true,
        ..Default::default()
    };
    handle_key(&mut state, "keydown", "Enter", "", false, mods);
    assert_eq!(event_log(&state.pipeline), "10000111,click");
}

#[test]
fn a_click_by_a_key_ships_one_picture() {
    let script = "t.addEventListener('click', () => { t.textContent = 'pressed'; });";
    for body in [SUBMIT, "<button type=button id=t>x</button>"] {
        let (mut state, _browser) = setup(body, script);
        take_updates(&mut state);
        forget_sends(&mut state);
        user_key(&mut state, "Enter");
        assert_eq!(take_sends(&mut state), 1, "{body}");
    }
}

/// A frame thread takes its keys through the same dispatch.
#[test]
fn a_key_clicks_in_a_frame_thread() {
    let (mut state, _browser) = setup("<button type=button id=t>x</button>", "");
    let mods = ModifierState::default();
    iframe::dispatch_key_in_pipeline(&mut state.pipeline, "keydown", " ", "", false, mods);
    assert_eq!(event_log(&state.pipeline), "click");
}
