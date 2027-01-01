//! The controls whose entries a submission sends.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;

use super::error_document_tests::click;
use super::focus::set_focus;
use super::form_input::handle_form_submit;
use super::test_support::{
    build_test_content_state_with_url, by_id, eval, probe_body_attr, settle, url, user_key,
};
use super::ContentState;
use crate::net_test_support::sent_requests;

/// HTML §4.10.22.3 step 7: the entry list is made after the `submit` event, from the
/// controls that the form owns then. They are not validated again.
#[test]
fn a_submission_sends_the_controls_after_the_submit_event() {
    let html = "<body><input name=x value=0 form=f>\
         <form id=f action=/go><input id=a name=a value=1>\
         <button id=go style='display:block;height:20px'>Go</button></form>\
         <form id=g></form></body>";
    let (mut state, _browser) =
        build_test_content_state_with_url(html, url("https://example.com/p"));
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    settle(&mut state);
    eval(
        &mut state.pipeline,
        "document.getElementById('f').addEventListener('submit', function() { \
            document.getElementById('a').setAttribute('form', 'g'); \
            var n = document.createElement('input'); n.name = 'n'; n.required = true; \
            n.addEventListener('invalid', function() { \
                document.body.setAttribute('data-invalid', ''); }); \
            n.setAttribute('form', 'f'); document.body.appendChild(n); })",
    );
    click(&mut state, "go");
    settle(&mut state);
    assert_eq!(probe_body_attr(&state.pipeline, "data-invalid"), None);
    assert_eq!(
        sent_requests(&network),
        ["GET https://example.com/go?x=0&n="]
    );
}

/// Click `#go` in the form of `html` and give the requests that are sent.
fn sent_by_a_click(html: &str, on_submit: &str) -> Vec<String> {
    let (mut state, _browser) =
        build_test_content_state_with_url(html, url("https://example.com/p"));
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    settle(&mut state);
    eval(&mut state.pipeline, on_submit);
    click(&mut state, "go");
    settle(&mut state);
    sent_requests(&network)
}

const TWO_BUTTONS: &str = "<body><form id=f action=/go><input name=a value=1>\
     <button name=d value=no disabled style='display:block;height:20px'>No</button>\
     <button id=go name=s value=go style='display:block;height:20px'>Go</button>\
     <input name=b value=2></form><form id=g></form></body>";

/// HTML §4.10.22.4 step 5.1: the pressed button is the only one with an entry, at its
/// place among the controls.
#[test]
fn a_click_sends_the_entry_of_the_button_at_its_place() {
    assert_eq!(
        sent_by_a_click(TWO_BUTTONS, ""),
        ["GET https://example.com/go?a=1&s=go&b=2"]
    );
}

#[test]
fn a_button_that_a_submit_listener_moves_has_no_entry() {
    let on_submit = "document.getElementById('f').addEventListener('submit', function() { \
        document.getElementById('go').setAttribute('form', 'g'); })";
    assert_eq!(
        sent_by_a_click(TWO_BUTTONS, on_submit),
        ["GET https://example.com/go?a=1&b=2"]
    );
}

/// Press Enter in `#q` of `html` and give the requests that are sent.
fn sent_by_enter(html: &str, script: &str) -> Vec<String> {
    let (mut state, _browser) =
        build_test_content_state_with_url(html, url("https://example.com/p"));
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    settle(&mut state);
    eval(&mut state.pipeline, script);
    let field = by_id(&state.pipeline, "q");
    set_focus(&mut state.pipeline, field);
    user_key(&mut state, "Enter");
    settle(&mut state);
    sent_requests(&network)
}

/// HTML §4.10.22.2 step 1.2: the default button that Enter clicks is the submitter, with
/// its entry and its `formaction`.
#[test]
fn enter_submits_with_the_default_button() {
    let field = "<input id=q name=q value=x>";
    let button = "<button name=s value=1 formaction=/b>B</button>";
    let other = "<button name=s value=2 formaction=/c>C</button>";
    let image = "<input type=image>";
    for (form, expected) in [
        (format!("{field}{button}{other}"), "b?q=x&s=1"),
        (
            format!("{field}<button type=button>P</button>{other}"),
            "c?q=x&s=2",
        ),
        // An image button before it is the default button.
        (format!("{field}{image}{button}"), "a?q=x"),
    ] {
        assert_eq!(
            sent_by_enter(&format!("<body><form action=/a>{form}</form></body>"), ""),
            [format!("GET https://example.com/{expected}")],
            "{form}"
        );
    }
}

/// HTML §4.10.22.2 step 3: a form without a submit button is submitted from itself. The
/// text control in which Enter is pressed is no submitter, also if it is a button when
/// the entry list is made.
#[test]
fn an_implicit_submission_has_no_submitter() {
    for (on_submit, expected) in [
        ("", "q=x"),
        ("document.getElementById('q').type = 'reset'", ""),
    ] {
        let html = "<body><form id=f action=/go><input id=q name=q value=x></form></body>";
        let script = format!(
            "document.getElementById('f').addEventListener('submit', function() {{ {on_submit} }})"
        );
        assert_eq!(
            sent_by_enter(html, &script),
            [format!("GET https://example.com/go?{expected}")],
            "{on_submit}"
        );
    }
}

/// HTML §4.10.22.6: a textarea and the name of a field have CRLF newlines in the URL.
#[test]
fn a_submission_has_crlf_newlines() {
    let html = "<body><form id=f action=/go><textarea name=t>1\n2</textarea>\
         <input type=hidden id=h value=v>\
         <button id=go style='display:block;height:20px'>Go</button></form></body>";
    assert_eq!(
        sent_by_a_click(html, "document.getElementById('h').name = 'a\\nb';"),
        ["GET https://example.com/go?t=1%0D%0A2&a%0D%0Ab=v"]
    );
}

/// HTML §4.10.22.3 step 5.1: `requestSubmit()` in the `submit` event of a press does
/// nothing. The listener stops at its third run.
#[test]
fn a_press_is_not_submitted_again_by_its_listener() {
    assert_eq!(
        sent_by_a_click(
            TWO_BUTTONS,
            "var n = 0; var f = document.getElementById('f'); \
             f.addEventListener('submit', function() { \
                 n += 1; document.querySelector('[name=a]').value = n; \
                 if (n < 3) f.requestSubmit(); })"
        ),
        ["GET https://example.com/go?a=1&s=go&b=2"]
    );
}

/// The construction of an entry list whose `formdata` event presses the button.
struct PressInFormdata<'a> {
    state: &'a mut ContentState,
    button: elidex_ecs::Entity,
}

impl elidex_form::FormEventSink for PressInFormdata<'_> {
    type EntryList = ();
    type Error = std::convert::Infallible;

    fn dom(&mut self) -> &mut elidex_ecs::EcsDom {
        &mut self.state.pipeline.dom
    }

    fn fire_formdata(
        &mut self,
        _form: elidex_ecs::Entity,
        _entries: Vec<elidex_form::FormDataEntry>,
    ) -> Result<(), Self::Error> {
        handle_form_submit(self.state, self.button);
        Ok(())
    }

    fn fire_reset(&mut self, _form: elidex_ecs::Entity) -> Result<bool, Self::Error> {
        unreachable!("the test resets nothing")
    }
}

/// HTML §4.10.22.3 steps 2 and 5.1 for a press: no `submit` event and no request while the
/// form constructs its entry list or fires its submission events.
#[test]
fn a_press_reads_the_two_flags_of_the_form() {
    let (mut state, _browser) =
        build_test_content_state_with_url(TWO_BUTTONS, url("https://example.com/p"));
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    settle(&mut state);
    eval(
        &mut state.pipeline,
        "document.getElementById('f').addEventListener('submit', function() { \
             document.querySelector('[name=a]').value += '!'; })",
    );
    let form = by_id(&state.pipeline, "f");
    let button = by_id(&state.pipeline, "go");

    let fired = elidex_form::during_submission_events(
        &mut state,
        |state| &mut state.pipeline.dom,
        form,
        |state| handle_form_submit(state, button),
    );
    assert_eq!(fired, Some(()));
    let mut sink = PressInFormdata {
        state: &mut state,
        button,
    };
    let encoding = elidex_ecs::DocumentEncoding::default();
    let constructed = elidex_form::construct_entry_list(&mut sink, form, None, encoding);
    assert_eq!(constructed, Ok(Some(())));
    settle(&mut state);
    assert!(sent_requests(&network).is_empty());

    // The same press without a flag. Its `submit` event is the first one.
    handle_form_submit(&mut state, button);
    assert_eq!(
        sent_requests(&network),
        ["GET https://example.com/go?a=1%21&s=go&b=2"]
    );
}
