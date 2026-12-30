//! Keys that scroll the page.

use super::event_handlers::handle_key;
use super::focus::set_focus;
use super::page_scroll_tests::{offset, PAGE};
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, forget_sends, iframe_entity, take_sends,
    take_updates, user_key, Browser,
};
use super::ContentState;
use crate::ipc::ModifierState;

/// Room of 3000px over the viewport of 768px.
const TALL: &str = "<div style='height:3768px'></div>";
const END: f32 = 3000.;
/// The height of the viewport without a line of 40px.
const ONE_PAGE: f32 = 728.;

const NONE: ModifierState = ModifierState {
    alt: false,
    ctrl: false,
    meta: false,
    shift: false,
};
const SHIFT: ModifierState = ModifierState {
    shift: true,
    ..NONE
};

fn page(body: &str) -> (ContentState, Browser) {
    let html = format!("<!DOCTYPE html><body style='margin:0'>{body}</body>");
    let (mut state, browser) = build_test_content_state_with_url(&html, base());
    state.page_changed();
    (state, browser)
}

fn press(state: &mut ContentState, key: &str, mods: ModifierState) {
    handle_key(state, "keydown", key, "", false, mods);
}

fn scroll_to(state: &mut ContentState, y: f32) {
    eval(&mut state.pipeline, &format!("scrollTo(0, {y})"));
    state.page_changed();
    assert_eq!(offset(&mut state.pipeline), y);
}

/// Where each key leaves a page that is at 1000px, with and without a listener.
#[test]
fn keys_scroll_the_page() {
    for listener in [false, true] {
        let (mut state, _browser) = page(TALL);
        if listener {
            eval(&mut state.pipeline, "addEventListener('keydown', () => {})");
        }
        for (key, mods, expected) in [
            ("ArrowDown", NONE, 1040.),
            ("ArrowUp", NONE, 960.),
            ("PageDown", NONE, 1000. + ONE_PAGE),
            ("PageUp", NONE, 1000. - ONE_PAGE),
            (" ", NONE, 1000. + ONE_PAGE),
            (" ", SHIFT, 1000. - ONE_PAGE),
            ("End", NONE, END),
            ("Home", NONE, 0.),
            ("ArrowLeft", NONE, 1000.),
            ("ArrowRight", NONE, 1000.),
            ("a", NONE, 1000.),
            ("Enter", NONE, 1000.),
        ] {
            scroll_to(&mut state, 1000.);
            press(&mut state, key, mods);
            let at = offset(&mut state.pipeline);
            assert_eq!(at, expected, "{key:?} {mods:?} {listener}");
        }
    }
}

#[test]
fn a_modifier_leaves_the_key_to_others() {
    let (mut state, _browser) = page(TALL);
    scroll_to(&mut state, 1000.);
    for key in [
        "ArrowDown",
        "ArrowUp",
        "PageDown",
        "PageUp",
        "Home",
        "End",
        " ",
    ] {
        for mods in [
            SHIFT,
            ModifierState { ctrl: true, ..NONE },
            ModifierState { alt: true, ..NONE },
            ModifierState { meta: true, ..NONE },
        ] {
            if key == " " && mods.shift {
                continue;
            }
            press(&mut state, key, mods);
            assert_eq!(offset(&mut state.pipeline), 1000., "{key:?} {mods:?}");
        }
    }
}

#[test]
fn arrow_keys_scroll_a_wide_page_sideways() {
    let (mut state, _browser) = page("<div style='width:9000px;height:10px'></div>");
    for (key, expected) in [
        ("ArrowRight", 40.),
        ("ArrowRight", 80.),
        ("ArrowLeft", 40.),
        ("ArrowLeft", 0.),
        ("ArrowLeft", 0.),
        ("ArrowDown", 0.),
    ] {
        user_key(&mut state, key);
        let told = state.pipeline.runtime.eval_f64("scrollX");
        assert_eq!(told, expected, "{key}");
        let committed = state.pipeline.scroll_offset().x;
        assert_eq!(f64::from(committed), told, "{key}");
    }
}

/// A repeated `keydown` scrolls each time, a `keyup` does not.
#[test]
fn a_held_key_goes_on_until_the_end() {
    let (mut state, _browser) = build_test_content_state_with_url(PAGE, base());
    for expected in [40., 80., 100., 100.] {
        handle_key(&mut state, "keydown", "ArrowDown", "", true, NONE);
        assert_eq!(offset(&mut state.pipeline), expected);
    }
    handle_key(&mut state, "keyup", "ArrowUp", "", false, NONE);
    assert_eq!(offset(&mut state.pipeline), 100.);
}

/// No update of the page runs, and one picture is sent if the page moved.
#[test]
fn a_key_that_no_script_hears_only_scrolls() {
    let (mut state, _browser) = page(TALL);
    for (key, sends) in [("End", 1), ("End", 0), ("ArrowUp", 1), ("a", 0)] {
        take_updates(&mut state);
        forget_sends(&mut state);
        user_key(&mut state, key);
        assert_eq!(take_updates(&mut state).0, 0, "{key}");
        assert_eq!(take_sends(&mut state), sends, "{key}");
    }
}

/// After a dispatch the page is updated once, and the scroll is in the picture of the turn.
#[test]
fn a_key_that_a_script_hears_sends_one_picture() {
    let (mut state, _browser) = page(TALL);
    eval(&mut state.pipeline, "addEventListener('keydown', () => {})");
    for (key, expected) in [("End", END), ("ArrowUp", END - 40.)] {
        take_updates(&mut state);
        forget_sends(&mut state);
        user_key(&mut state, key);
        assert_eq!(take_updates(&mut state).0, 1, "{key}");
        assert_eq!(take_sends(&mut state), 1, "{key}");
        assert_eq!(offset(&mut state.pipeline), expected, "{key}");
    }
}

/// Each axis has its own overflow (CSS Overflow 3 §3.1).
#[test]
fn a_key_scrolls_only_the_axis_that_the_user_can_scroll() {
    let html = "<!DOCTYPE html><body style='margin:0;overflow-x:auto;overflow-y:hidden'>\
                <div style='width:9000px;height:3768px'></div></body>";
    let (mut state, _browser) = build_test_content_state_with_url(html, base());
    state.page_changed();
    for key in ["ArrowDown", "End", "ArrowRight"] {
        user_key(&mut state, key);
    }
    let at = state.pipeline.scroll_offset();
    assert_eq!((at.x, at.y), (40., 0.));
}

#[test]
fn a_page_that_the_user_cannot_scroll_stays() {
    let (mut state, _browser) = page("<p>short</p>");
    user_key(&mut state, "End");
    assert_eq!(offset(&mut state.pipeline), 0.);

    let html = format!("<!DOCTYPE html><html style='overflow:hidden'><body>{TALL}</body></html>");
    let (mut state, _browser) = build_test_content_state_with_url(&html, base());
    scroll_to(&mut state, 40.);
    user_key(&mut state, "End");
    assert_eq!(offset(&mut state.pipeline), 40.);
}

#[test]
fn a_canceled_key_does_not_scroll() {
    let (mut state, _browser) = page(TALL);
    eval(
        &mut state.pipeline,
        "addEventListener('keydown', e => { if (e.key !== 'End') e.preventDefault() })",
    );
    for (key, expected) in [("PageDown", 0.), (" ", 0.), ("End", END)] {
        user_key(&mut state, key);
        assert_eq!(offset(&mut state.pipeline), expected, "{key}");
    }
}

/// The key counts from the content and the offset that the listeners left.
#[test]
fn a_key_scrolls_the_page_that_its_listeners_made() {
    for (listener, key, expected) in [
        ("scrollTo(0, 100)", "ArrowDown", 140.),
        (
            "document.querySelector('div').style.height = '4768px'",
            "End",
            4000.,
        ),
    ] {
        let (mut state, _browser) = page(TALL);
        let script = format!("addEventListener('keydown', () => {{ {listener} }})");
        eval(&mut state.pipeline, &script);
        user_key(&mut state, key);
        assert_eq!(offset(&mut state.pipeline), expected, "{listener}");
    }
}

/// Where `keys` leave the page while the element `t` of `body` has focus.
fn with_focus(body: &str, keys: &[&str]) -> Vec<bool> {
    let (mut state, _browser) = page(&format!("{body}{TALL}"));
    let target = entity(&state, "t");
    keys.iter()
        .map(|key| {
            scroll_to(&mut state, 1000.);
            set_focus(&mut state.pipeline, target);
            user_key(&mut state, key);
            offset(&mut state.pipeline) != 1000.
        })
        .collect()
}

#[test]
fn the_focused_element_uses_its_keys() {
    const KEYS: [&str; 6] = ["ArrowDown", "PageDown", "PageUp", "Home", "End", " "];
    let all = [true; 6];
    let nothing = [false; 6];
    let not_space = [true, true, true, true, true, false];
    let not_arrows_nor_space = [false, true, true, true, true, false];
    for (body, scrolls) in [
        ("<input id=t value=text>", nothing),
        ("<input id=t readonly value=text>", nothing),
        ("<textarea id=t>text</textarea>", nothing),
        ("<div id=t contenteditable>text</div>", nothing),
        ("<select id=t><option>a<option>b</select>", nothing),
        ("<input id=t type=number>", nothing),
        ("<input id=t type=range>", nothing),
        ("<input id=t type=date>", nothing),
        ("<input id=t type=radio name=r>", not_arrows_nor_space),
        ("<input id=t type=checkbox>", not_space),
        ("<button type=button id=t>x</button>", not_space),
        ("<details><summary id=t>x</summary></details>", not_space),
        ("<a id=t href='#x'>x</a>", all),
        ("<div id=t tabindex=0>x</div>", all),
    ] {
        assert_eq!(with_focus(body, &KEYS), scrolls, "{body}");
    }
}

/// A key goes to the element that had focus before the dispatch.
#[test]
fn a_listener_that_moves_the_focus_does_not_change_whose_key_it_is() {
    let body = format!("<input id=t><div id=d tabindex=0>x</div>{TALL}");
    for (from, to, scrolls) in [("t", "d", false), ("d", "t", true)] {
        let (mut state, _browser) = page(&body);
        let script = format!(
            "addEventListener('keydown', () => {{ document.getElementById('{to}').focus() }})"
        );
        eval(&mut state.pipeline, &script);
        let target = entity(&state, from);
        set_focus(&mut state.pipeline, target);
        user_key(&mut state, "End");
        assert_eq!(offset(&mut state.pipeline) > 0., scrolls, "{from}");
    }
}

/// One key has one default action, whatever its listeners do to the focused element.
#[test]
fn a_key_that_its_element_used_does_not_scroll() {
    for (body, listener, key, done) in [
        // Space presses the summary, which is no summary of a `details` any more.
        (
            "<details><summary id=t>x</summary></details>",
            "addEventListener('keydown', () => t.remove())",
            " ",
            "t.parentNode === null",
        ),
        // The Space is typed, and then the control is no text field any more.
        (
            "<input id=t>",
            "addEventListener('input', () => t.setAttribute('type', 'hidden'))",
            " ",
            "t.value === ' ' && t.type === 'hidden'",
        ),
        // The control becomes one that uses the key, and gets it.
        (
            "<input id=t type=checkbox value=abc>",
            "addEventListener('keydown', () => {
                t.setAttribute('type', 'text');
                t.setSelectionRange(0, 0);
            })",
            "End",
            "t.selectionStart === 3",
        ),
    ] {
        let (mut state, _browser) = page(&format!("{body}{TALL}"));
        let script = format!("globalThis.t = document.getElementById('t'); {listener}");
        eval(&mut state.pipeline, &script);
        let target = entity(&state, "t");
        set_focus(&mut state.pipeline, target);
        user_key(&mut state, key);
        assert_eq!(offset(&mut state.pipeline), 0., "{listener}");
        eval(
            &mut state.pipeline,
            &format!("globalThis.done = Number({done})"),
        );
        assert_eq!(state.pipeline.runtime.eval_f64("done"), 1., "{done}");
    }
}

/// The key belongs to the document of the frame.
#[test]
fn a_key_in_a_frame_leaves_the_page() {
    let (mut state, _browser) = page(&format!("<iframe srcdoc='<p>x</p>'></iframe>{TALL}"));
    let frame = iframe_entity(&state);
    for focused_iframe in [None, Some(frame)] {
        set_focus(&mut state.pipeline, frame);
        state.focused_iframe = focused_iframe;
        user_key(&mut state, "End");
        assert_eq!(offset(&mut state.pipeline), 0., "{focused_iframe:?}");
    }
}

/// `scrollY` and the boxes that script reads follow the key.
#[test]
fn script_sees_the_offset_of_the_key() {
    let (mut state, _browser) = page(&format!("<p id=t style='margin:0'>x</p>{TALL}"));
    user_key(&mut state, "ArrowDown");
    eval(
        &mut state.pipeline,
        "globalThis.boxTop = document.getElementById('t').getBoundingClientRect().top",
    );
    assert_eq!(state.pipeline.runtime.eval_f64("boxTop"), -40.);
}
