//! A page whose script fills a select or chooses an option: what a script reads, what is
//! shown, whether the form is valid, and what is sent.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;

use super::error_document_tests::click;
use super::test_support::{
    build_test_content_state_with_url, entity, eval, glyphs, probe_body_attr, settle, url, user_key,
};
use super::{focus::set_focus, ContentState};
use crate::net_test_support::sent_requests;

/// The default family `serif` has no font on the Linux CI.
const FONTS: &str = "Arial, Liberation Sans, DejaVu Sans, Noto Sans";
/// The glyphs of the page without the label: the arrow of the select and the button.
const OTHERS: usize = 1 + "Go".len();
const OPTIONS: &str = "<option value=tokyo>Tokyo</option><option value=osaka>Osaka</option>\
    <option value=kanazawa>Kanazawa</option>";
const GETTERS: &str = "[s.value, s.selectedIndex, s.selectedOptions.length, \
    s.options[s.selectedIndex].selected, s.querySelectorAll(':checked').length].join()";

/// The glyphs of the page after its next update.
fn shown_glyphs(state: &mut ContentState) -> usize {
    state.paint_documents();
    glyphs(&state.pipeline.display_list)
}

struct Page {
    state: ContentState,
    network: Rc<NetworkHandle>,
    _browser: super::test_support::Browser,
}

impl Page {
    fn new(options: &str) -> Self {
        let html = format!(
            "<style>select, button {{ font-family: {FONTS} }}</style>\
             <body><form action=/go><select id=city name=city required>{options}</select>\
             <button id=go style='display:block;height:20px'>Go</button></form></body>"
        );
        let (mut state, browser) =
            build_test_content_state_with_url(&html, url("https://example.com/p"));
        let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
        state.pipeline.network_handle = Rc::clone(&network);
        settle(&mut state);
        eval(
            &mut state.pipeline,
            "globalThis.s = document.getElementById('city')",
        );
        Self {
            state,
            network,
            _browser: browser,
        }
    }

    fn read(&mut self, script: &str, expression: &str) -> String {
        eval(
            &mut self.state.pipeline,
            &format!("{script}; document.body.setAttribute('data-v', String({expression}))"),
        );
        probe_body_attr(&self.state.pipeline, "data-v").unwrap()
    }

    /// The page is as with the option `name` at `index` chosen: right after `script` and
    /// after the page settled.
    #[track_caller]
    fn shows_and_sends(mut self, script: &str, name: &str, index: usize) {
        let getters = format!("{name},{index},1,true,1");
        assert_eq!(self.read(script, GETTERS), getters, "in the task");
        settle(&mut self.state);
        assert_eq!(self.read("", GETTERS), getters, "after the task");
        assert_eq!(shown_glyphs(&mut self.state), name.len() + OTHERS);
        assert_eq!(self.read("", "document.forms[0].checkValidity()"), "true");
        click(&mut self.state, "go");
        settle(&mut self.state);
        assert_eq!(
            sent_requests(&self.network),
            [format!("GET https://example.com/go?city={name}")]
        );
    }
}

#[test]
fn a_parsed_select() {
    Page::new(OPTIONS).shows_and_sends("", "tokyo", 0);
}

#[test]
fn a_select_that_a_script_fills() {
    Page::new("").shows_and_sends(
        "['Kanazawa', 'Osaka'].forEach(function(text) { \
            var o = document.createElement('option'); o.value = text.toLowerCase(); \
            o.textContent = text; s.appendChild(o); })",
        "kanazawa",
        0,
    );
}

#[test]
fn a_select_whose_options_a_script_replaces() {
    Page::new("<option value=paris>Paris (France)</option>").shows_and_sends(
        &format!("s.innerHTML = '{OPTIONS}'"),
        "tokyo",
        0,
    );
}

#[test]
fn a_script_that_chooses_an_option() {
    for choose in [
        "s.selectedIndex = 2",
        "s.options.selectedIndex = 2",
        "s.value = 'kanazawa'",
        "s.options[2].selected = true",
        "s.options[2].setAttribute('selected', '')",
        "s.remove(0); s.remove(0); \
         [1, 2].forEach(function() { s.add(document.createElement('option'), 0); })",
    ] {
        Page::new(OPTIONS).shows_and_sends(choose, "kanazawa", 2);
    }
}

#[test]
fn a_reset_and_the_arrow_keys() {
    let mut page = Page::new(OPTIONS);
    page.read("s.selectedIndex = 2; document.forms[0].reset()", "0");
    let select = entity(&page.state, "city");
    set_focus(&mut page.state.pipeline, select);
    user_key(&mut page.state, "ArrowDown");
    user_key(&mut page.state, "ArrowDown");
    page.shows_and_sends("", "kanazawa", 2);
}

/// Nothing is selected: an empty label, an invalid form, and no request.
#[test]
fn a_select_without_a_selection_is_missing() {
    let mut page = Page::new(OPTIONS);
    let read = "[s.value, s.selectedIndex, s.selectedOptions.length, \
        document.forms[0].checkValidity()].join()";
    assert_eq!(page.read("s.selectedIndex = -1", read), ",-1,0,false");
    settle(&mut page.state);
    assert_eq!(shown_glyphs(&mut page.state), OTHERS);
    click(&mut page.state, "go");
    settle(&mut page.state);
    assert!(sent_requests(&page.network).is_empty());
}

/// HTML §4.10.23: a form in template contents resets its select too.
#[test]
fn a_reset_in_template_contents() {
    let mut page = Page::new(OPTIONS);
    let read = page.read(
        "var t = document.createElement('template'); \
         t.innerHTML = '<form><select><option>A</option><option>B</option></select></form>'; \
         var f = t.content.firstChild, c = f.firstChild; c.selectedIndex = -1; \
         f.reset(); document.body.appendChild(f)",
        "c.selectedIndex",
    );
    assert_eq!(read, "0");
}
