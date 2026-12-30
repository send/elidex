//! What a click on a check box or a radio button, and Space, do to its state.

use super::super::error_document_tests::click;
use super::super::form_input::handle_label_click;
use super::super::test_support::{
    base, build_test_content_state_with_url, entity, eval, probe_body_attr, Browser,
};
use super::super::ContentState;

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
    eval(
        &mut state.pipeline,
        &format!("document.body.setAttribute('data-log', [{expression}].join())"),
    );
    probe_body_attr(&state.pipeline, "data-log").expect("a log")
}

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
    let ways: [(&str, &dyn Fn(&mut ContentState), &str); 3] = [
        ("mouse", &mouse, "false,true"),
        ("label", &label, "false,true"),
        ("control", &nothing, "true,true"),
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
