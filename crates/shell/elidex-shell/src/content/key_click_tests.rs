//! Keys that click the focused element (UI Events §3.5.6.1, HTML §6.5).

use super::super::test_support::{
    base, build_test_content_state_with_url, drain_browser, entity, eval, event_log, forget_sends,
    log_listener_js, serve_page, take_sends, take_updates, user_key, Browser,
};
use super::super::{error_document_tests::click, iframe, ContentState};
use super::{handle_key, set_focus};
use crate::ipc::ModifierState;
use elidex_form::FormControlState;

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

/// HTML §4.10.22.2: Enter in a text control clicks the default button of its form, or
/// without one submits the form from itself if the control is its only such field.
#[test]
fn enter_in_a_text_control_submits_implicitly() {
    let form = |inner: &str| format!("<form id=f>{inner}</form>");
    let field = "<input id=t>";
    for (body, expected) in [
        (form(field), "submit"),
        (form("<input id=t><input>"), ""),
        (form("<input id=t><input type=checkbox>"), "submit"),
        (form("<input id=t><button id=b>x</button>"), "click,submit"),
        (
            form("<input id=t><input><button id=b>x</button>"),
            "click,submit",
        ),
        (
            form("<input id=t><button disabled>x</button><button>y</button>"),
            "",
        ),
        (form("<input id=t><button type=button>x</button>"), "submit"),
        (
            form("<input id=t>") + "<button form=f>x</button>",
            "click,submit",
        ),
        (field.to_owned(), ""),
    ] {
        assert_eq!(events(&body, "", "Enter"), expected, "{body}");
    }
}

#[test]
fn the_default_button_is_the_submitter_and_its_click_can_be_canceled() {
    let body = "<form><input id=t><button id=b>x</button><button id=c>y</button></form>";
    let script = "listen(document, 'click', (t, e) => e.target.id); \
        document.getElementById('b').addEventListener('click', (e) => { CHANGE });";
    for (change, expected) in [
        ("", "click,b,submit"),
        ("e.preventDefault();", "click,b"),
        // What the button is after the listeners decides, as for a pressed one.
        ("e.target.type = 'button';", "click,b"),
        ("e.target.type = 'reset';", "click,b,reset"),
    ] {
        let script = script.replace("CHANGE", change);
        assert_eq!(events(body, &script, "Enter"), expected, "{change}");
    }
}

/// An image button submits (HTML §4.10.5.1.19 step 4), also if a listener of the click
/// made the button one.
#[test]
fn a_button_that_is_an_image_button_after_the_click_submits() {
    let script = "document.getElementById('b').addEventListener('click', \
        (e) => e.target.setAttribute('type', 'image'));";
    for kind in ["submit", "reset", "button"] {
        let body = format!("<form><input id=t><input type={kind} id=b></form>");
        if kind == "submit" {
            assert_eq!(events(&body, script, "Enter"), "click,submit");
        }
        let (mut state, _browser) = setup(&body, script);
        click(&mut state, "b");
        assert_eq!(event_log(&state.pipeline), "click,submit", "{kind}");
    }
    for (attrs, submits) in [("", true), ("disabled", false)] {
        let body = format!("<form><input id=t><input type=image {attrs} id=b></form>");
        let (mut state, _browser) = setup(&body, "");
        click(&mut state, "b");
        assert_eq!(
            event_log(&state.pipeline).contains("submit"),
            submits,
            "{attrs}"
        );
    }
}

#[test]
fn an_implicit_submission_ships_one_picture() {
    let script = "document.addEventListener('click', () => { t.value = 'pressed'; });";
    let body = "<form><input id=t><button>x</button></form>";
    let (mut state, _browser) = setup(body, script);
    take_updates(&mut state);
    forget_sends(&mut state);
    user_key(&mut state, "Enter");
    assert_eq!(take_sends(&mut state), 1);
}

/// The default button is the activation target of its own click (DOM §2.9): a label or a
/// link around it does nothing, also if the submission is canceled.
#[test]
fn only_the_default_button_acts_on_its_implicit_click() {
    let script = "listen(document, 'focusin'); listen(document, 'click', (t, e) => e.target.id);";
    for (open, close) in [("<label>", "</label>"), ("<a href='#other'>", "</a>")] {
        let body = format!("<form><input id=t>{open}<button id=b>x</button>{close}</form>");
        for cancel in [
            "",
            " document.getElementById('b').addEventListener('click', (e) => e.preventDefault());",
        ] {
            let (mut state, _browser) = setup(&body, &format!("{script}{cancel}"));
            user_key(&mut state, "Enter");
            let expected = if cancel.is_empty() {
                "focusin,click,b,submit"
            } else {
                "focusin,click,b"
            };
            assert_eq!(event_log(&state.pipeline), expected, "{open}{cancel}");
            assert_eq!(state.pipeline.url, Some(base()), "{open}{cancel}");
        }
    }
}

/// The submission of an implicit click replaces the document. Nothing of the old one is
/// looked up in the new one, whose elements can have the same entities.
#[test]
fn nothing_of_the_old_document_acts_after_an_implicit_submission() {
    let field = "<input id=t>";
    for form in [
        format!("<form action=/next>{field}</form>"),
        format!("<form action=/next>{field}<label><button id=b>x</button></label></form>"),
    ] {
        let html = format!("<!DOCTYPE html><html><body>{form}</body></html>");
        let (mut state, _browser) = build_test_content_state_with_url(&html, base());
        let next = base().join("/next?").unwrap();
        serve_page(
            &mut state,
            &next,
            "<!DOCTYPE html><html><body><form id=f><input id=t><label><button id=b>x</button>\
             </label></form><script>document.addEventListener('click', () => \
             document.body.setAttribute('data-log', 'click')); \
             const t = document.getElementById('t'); t.value = 'i'.repeat(200); \
             t.setSelectionRange(200, 200);</script></body></html>",
        );
        let target = entity(&state, "t");
        set_focus(&mut state.pipeline, target);
        // A listener, so that the key is dispatched.
        eval(
            &mut state.pipeline,
            "document.addEventListener('keydown', () => {});",
        );
        user_key(&mut state, "Enter");
        assert_eq!(state.pipeline.url, Some(next), "{form}");
        assert_eq!(event_log(&state.pipeline), "", "{form}");
        // The key scrolls only the control of the old document to its cursor.
        let field = entity(&state, "t");
        assert_eq!(field, target, "{form}");
        let world = state.pipeline.dom.world();
        let control = world.get::<&FormControlState>(field).unwrap();
        assert_eq!(control.cursor_pos(), 200, "{form}");
        assert_eq!(control.scroll_offset_x, 0., "{form}");
        drop(control);
        let dom = &state.pipeline.dom;
        assert_eq!(
            elidex_dom_api::focus::current_focus(dom, state.pipeline.document),
            None
        );
    }
}
