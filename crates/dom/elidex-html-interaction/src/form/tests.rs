//! The activation of buttons over a host that holds a parsed page and one listener.

use std::cell::{Cell, RefCell};

use elidex_ecs::{DialogReturnValue, DocumentLoading, EcsDom};
use elidex_html_parser::{parse_html, ParseDocumentOptions};
use elidex_plugin::{parse_sandboxing_directive, DomString, SandboxingFlagSet};
use elidex_script_session::{has_outbound_requests, take_form_request, MutationRecord};
use url::Url;

use super::*;

thread_local! {
    /// How often the entries were encoded.
    pub(super) static ENCODINGS: Cell<usize> = const { Cell::new(0) };
}

/// Gets the type of the event. False cancels it.
type Listener = fn(&mut Page, &str) -> bool;

/// The page `https://example.com/a/p?old=1#here`.
struct Page {
    dom: EcsDom,
    document: Entity,
    url: Url,
    sandbox: SandboxingFlagSet,
    listener: Listener,
    /// Type and target of each event.
    fired: Vec<String>,
    /// The URLs that [`ActivationHost::allows_navigation`] was asked about.
    asked: RefCell<Vec<Url>>,
    /// The number of records of each delivery.
    delivered: Vec<usize>,
}

impl ActivationHost for Page {
    fn dom(&mut self) -> &mut EcsDom {
        &mut self.dom
    }

    fn document(&self) -> Entity {
        self.document
    }

    fn fire(&mut self, event: &mut DispatchEvent) -> bool {
        let name = event.event_type.clone();
        let is_close = name == "close";
        assert_eq!(event.bubbles, !is_close, "{name}");
        assert_eq!(event.cancelable, !is_close, "{name}");
        let target = self.dom.get_attribute(event.target, "id").expect("an id");
        self.fired.push(format!("{name} {}", target.to_scalar()));
        let listener = self.listener;
        listener(self, &name)
    }

    fn deliver_records(&mut self, records: &[MutationRecord]) {
        self.delivered.push(records.len());
    }

    fn sandbox_flags(&self) -> SandboxingFlagSet {
        self.sandbox
    }

    fn document_url(&self) -> Url {
        self.url.clone()
    }

    fn allows_navigation(&self, url: &Url) -> bool {
        self.asked.borrow_mut().push(url.clone());
        url.scheme() != "refused"
    }
}

impl Page {
    /// A page that is not completely loaded.
    fn loading(html: &str) -> Self {
        let url = Url::parse("https://example.com/a/p?old=1#here").unwrap();
        let parsed = parse_html(ParseDocumentOptions::PAGE, html);
        let (mut dom, document) = (parsed.dom, parsed.document);
        elidex_dom_api::finish_parsed_document(&mut dom, document, None, &url);
        elidex_form::init_form_controls(&mut dom);
        assert!(dom.advance_document_loading(document, DocumentLoading::Building));
        assert!(!dom.is_completely_loaded(document));
        Self {
            dom,
            document,
            url,
            sandbox: SandboxingFlagSet::unsandboxed(),
            listener: |_, _| true,
            fired: Vec::new(),
            asked: RefCell::default(),
            delivered: Vec::new(),
        }
    }

    fn new(html: &str) -> Self {
        let mut page = Self::loading(html);
        page.finish_loading();
        page
    }

    fn finish_loading(&mut self) {
        for step in [
            DocumentLoading::Parsing,
            DocumentLoading::Deferred,
            DocumentLoading::Waiting,
            DocumentLoading::LoadQueued,
            DocumentLoading::Notifying,
            DocumentLoading::Showing,
            DocumentLoading::Finished,
        ] {
            assert!(self.dom.advance_document_loading(self.document, step));
        }
        assert!(self.dom.is_completely_loaded(self.document));
    }

    fn listening(mut self, listener: Listener) -> Self {
        self.listener = listener;
        self
    }

    fn by_id(&self, id: &str) -> Entity {
        let found = self.dom.find_by_id(self.document, id);
        found.unwrap_or_else(|| panic!("no element #{id}"))
    }

    /// The activation behavior of `#b`.
    fn press(&mut self) {
        let button = self.by_id("b");
        activate_button(self, button);
    }

    /// Take `#f` out of the document.
    fn remove_form(&mut self) {
        let form = self.by_id("f");
        let parent = self.dom.get_parent(form).expect("a parent");
        assert!(self.dom.remove_child(parent, form));
        assert!(!self.dom.is_connected(form));
    }

    fn type_into(&mut self, id: &str, text: &str) {
        let control = self.by_id(id);
        let world = self.dom.world_mut();
        let mut state = world.get::<&mut FormControlState>(control).unwrap();
        state.set_value(text.to_owned());
    }

    fn value(&self, id: &str) -> String {
        let control = self.by_id(id);
        let world = self.dom.world();
        let state = world.get::<&FormControlState>(control).unwrap();
        state.value().into_owned()
    }

    /// Take the request of the form: history handling, method, URL, and the type and the
    /// body of a POST.
    fn request(&mut self) -> Option<String> {
        let form = take_form_request(&mut self.dom, self.document)?;
        assert!(!has_outbound_requests(&self.dom, self.document));
        assert_eq!(form.navigation.document_url, self.url);
        let (handling, url) = (form.navigation.nav_type, form.navigation.url);
        Some(match form.post {
            None => format!("{handling:?} GET {url}"),
            Some(post) => {
                let body = String::from_utf8(post.bytes).unwrap();
                format!("{handling:?} POST {url} {} {body}", post.content_type)
            }
        })
    }
}

/// A page with the form `#f`, the field `a=1` and the submit button `#b`.
fn page_with_form(attributes: &str) -> Page {
    Page::new(&format!(
        "<body><form id=f {attributes}><input name=a value=1><button id=b>B</button></form>"
    ))
}

#[test]
fn get_replaces_the_query_and_keeps_the_fragment() {
    let mut page = page_with_form("action='/go?x=1#part'");
    page.press();
    assert_eq!(page.fired, ["submit f"]);
    assert_eq!(
        page.request().as_deref(),
        Some("Push GET https://example.com/go?a=1#part")
    );

    let mut page = Page::new("<form id=f action='/go?x=1#part'><button id=b>B</button></form>");
    page.press();
    assert_eq!(
        page.request().as_deref(),
        Some("Push GET https://example.com/go?#part")
    );
}

#[test]
fn post_sends_the_entries_as_the_body_and_keeps_the_url() {
    let mut page = page_with_form("method=post action='/go?x=1#part'");
    page.press();
    assert_eq!(
        page.request().as_deref(),
        Some(
            "Push POST https://example.com/go?x=1#part \
             application/x-www-form-urlencoded a=1"
        )
    );
}

/// The submit button is the submitter: its entry and its `formaction` count.
#[test]
fn a_submit_button_is_the_submitter() {
    for button in [
        "<button id=b name=b value=2 formaction=/other>B</button>",
        "<input type=submit id=b name=b value=2 formaction=/other>",
    ] {
        let mut page = Page::new(&format!("<form id=f action=/go>{button}</form>"));
        page.press();
        assert_eq!(
            page.request().as_deref(),
            Some("Push GET https://example.com/other?b=2"),
            "{button}"
        );
    }
}

/// HTML §4.10.22.3 step 11: a dialog is closed and nothing navigates. `close` fires only if
/// it was open.
#[test]
fn the_method_dialog_closes_the_dialog() {
    for (open, fired) in [
        ("open", vec!["submit f", "close d"]),
        ("", vec!["submit f"]),
    ] {
        let mut page = Page::new(&format!(
            "<dialog id=d {open}><form id=f method=dialog><button id=b value=ok>B</button></form></dialog>"
        ));
        let dialog = page.by_id("d");
        assert_eq!(page.dom.has_attribute(dialog, "open"), !open.is_empty());
        page.press();
        assert_eq!(page.fired, fired);
        assert!(!page.dom.has_attribute(dialog, "open"));
        let result = page.dom.world().get::<&DialogReturnValue>(dialog);
        let result = result.ok().map(|value| value.0.clone());
        let expected = (!open.is_empty()).then(|| DomString::from("ok"));
        assert_eq!(result, expected, "the value of the button");
        assert_eq!(page.request(), None);
    }

    let mut page = page_with_form("method=dialog action=/go");
    page.press();
    assert_eq!(page.fired, ["submit f"]);
    assert_eq!(page.request(), None, "no dialog around the form");
}

/// HTML §4.10.22.3 step 5.8. The form can be submitted again afterwards.
#[test]
fn a_canceled_submit_event_ends_the_submission() {
    for method in ["get", "post"] {
        let mut page = page_with_form(&format!("method={method} action=/go"));
        page.listener = |_, _| false;
        page.press();
        assert_eq!(page.fired, ["submit f"], "{method}");
        assert_eq!(page.request(), None, "{method}");

        page.listener = |_, _| true;
        page.press();
        assert_eq!(page.fired, ["submit f", "submit f"], "{method}");
        assert!(page.request().is_some(), "{method}");
    }
}

/// HTML §4.10.22.3 step 4 comes before the `submit` event.
#[test]
fn a_sandboxed_document_submits_only_with_allow_forms() {
    let mut page = page_with_form("action=/go");
    page.sandbox = parse_sandboxing_directive("allow-scripts");
    page.press();
    assert!(page.fired.is_empty());
    assert_eq!(page.request(), None);

    page.sandbox = parse_sandboxing_directive("allow-forms");
    page.press();
    assert_eq!(page.fired, ["submit f"]);
    assert!(page.request().is_some());
}

/// HTML §4.10.22.3 step 1.
#[test]
fn a_form_outside_the_document_fires_nothing() {
    let mut page = page_with_form("action=/go");
    let (form, button) = (page.by_id("f"), page.by_id("b"));
    page.remove_form();
    assert_eq!(
        elidex_form::resolve_form_owner(&page.dom, button),
        Some(form)
    );
    activate_button(&mut page, button);
    assert!(page.fired.is_empty());
    assert_eq!(page.request(), None);
}

/// HTML §4.10.22.3 step 5.9.
#[test]
fn a_form_that_its_submit_event_removes_is_not_sent() {
    let mut page = page_with_form("action=/go").listening(|page, _| {
        page.remove_form();
        true
    });
    page.press();
    assert_eq!(page.fired, ["submit f"]);
    assert_eq!(page.request(), None);
}

/// HTML §4.10.22.3 step 5.1.
#[test]
fn a_press_in_the_submit_event_does_nothing() {
    let mut page = page_with_form("action=/go").listening(|page, _| {
        page.press();
        true
    });
    page.press();
    assert_eq!(page.fired, ["submit f"]);
    assert!(page.request().is_some());
    assert_eq!(page.request(), None);
}

#[test]
fn a_disabled_button_and_other_controls_do_nothing() {
    for control in [
        "<button id=b disabled>B</button>",
        "<input type=submit id=b disabled>",
        "<input type=image id=b disabled>",
        "<button type=reset id=b disabled>B</button>",
        "<fieldset disabled><button id=b>B</button></fieldset>",
        "<button type=button id=b>B</button>",
        "<input id=b>",
        "</form><button id=b>B</button>",
        "</form><button type=reset id=b>B</button>",
    ] {
        let mut page = Page::new(&format!("<form id=f action=/go>{control}</form>"));
        page.press();
        assert!(page.fired.is_empty(), "{control}");
        assert_eq!(page.request(), None, "{control}");
    }
}

/// HTML §4.10.22.2 step 3: the form is submitted from itself. No button has an entry.
#[test]
fn a_form_submitted_from_itself_has_no_submitter() {
    let mut page = Page::new(
        "<form id=f action=/go><input name=q value=x>\
         <button name=s value=1 formaction=/other>B</button></form>",
    );
    let form = page.by_id("f");
    submit_form(&mut page, form, None);
    assert_eq!(
        page.request().as_deref(),
        Some("Push GET https://example.com/go?q=x")
    );
}

/// An image button submits without a submitter, also if it is a submit button when the
/// action is read.
#[test]
fn an_image_button_is_no_submitter() {
    let html = "<form id=f action=/go><input name=a value=1>\
                <input type=image id=b formaction=/other></form>";
    let become_submit_button: Listener = |page, _| {
        let button = page.by_id("b");
        page.dom.set_attribute(button, "type", "submit");
        assert!(elidex_form::create_form_control_state(
            &mut page.dom,
            button
        ));
        assert!(elidex_form::is_submit_button(&page.dom, button));
        true
    };
    let stay: Listener = |_, _| true;
    for listener in [stay, become_submit_button] {
        let mut page = Page::new(html).listening(listener);
        page.press();
        assert_eq!(page.fired, ["submit f"]);
        assert_eq!(
            page.request().as_deref(),
            Some("Push GET https://example.com/go?a=1")
        );
    }
}

/// The scheme is asked about once, with the action as it was parsed. Nothing is encoded
/// for one that is refused.
#[test]
fn a_refused_scheme_encodes_nothing_and_leaves_no_request() {
    for method in ["get", "post"] {
        for (action, allowed) in [("refused:/x?y=1", false), ("other:/x?y=1", true)] {
            let mut page = page_with_form(&format!("method={method} action='{action}'"));
            let before = ENCODINGS.get();
            page.press();
            assert_eq!(page.fired, ["submit f"]);
            let asked = page.asked.take();
            assert_eq!(asked, [Url::parse(action).unwrap()], "{method}");
            let encodings = ENCODINGS.get() - before;
            assert_eq!(encodings, usize::from(allowed), "{method} {action}");
            assert_eq!(page.request().is_some(), allowed, "{method} {action}");
        }
    }
}

#[test]
fn an_action_that_does_not_parse_leaves_no_request() {
    let mut page = page_with_form("action='https://['");
    page.press();
    assert_eq!(page.fired, ["submit f"]);
    assert!(page.asked.take().is_empty());
    assert_eq!(page.request(), None);
}

/// HTML §4.10.22.3 steps 13 and 14: the base URL is for an action that is not empty.
#[test]
fn an_empty_action_is_the_url_of_the_document_and_not_its_base_url() {
    for (action, expected) in [
        ("", "https://example.com/a/p?a=1#here"),
        ("action=''", "https://example.com/a/p?a=1#here"),
        ("action=go", "https://example.com/b/go?a=1"),
    ] {
        let mut page = Page::new(&format!(
            "<head><base href=/b/></head><body><form id=f {action}>\
             <input name=a value=1><button id=b>B</button></form>"
        ));
        page.press();
        assert_eq!(page.request(), Some(format!("Push GET {expected}")));
    }
}

/// The URL of the document is read after the `submit` event.
#[test]
fn a_submit_listener_can_change_the_url_of_the_document() {
    let mut page = page_with_form("").listening(|page, _| {
        page.url = Url::parse("https://example.com/pushed").unwrap();
        true
    });
    page.press();
    assert_eq!(
        page.request().as_deref(),
        Some("Push GET https://example.com/pushed?a=1")
    );
}

const FORM: &str = "<form id=f action=/go><button id=b>B</button></form>";

/// HTML §4.10.22.3 steps 24 and 25, which are decided at the submission. What the document
/// is when the request is taken does not count.
#[test]
fn a_submission_while_the_document_loads_is_a_replace() {
    let mut page = Page::loading(FORM);
    page.press();
    page.finish_loading();
    assert_eq!(
        page.request().as_deref(),
        Some("Replace GET https://example.com/go?")
    );
    page.press();
    assert_eq!(
        page.request().as_deref(),
        Some("Push GET https://example.com/go?")
    );

    let mut page = Page::loading(FORM).listening(|page, _| {
        page.finish_loading();
        true
    });
    page.press();
    assert_eq!(
        page.request().as_deref(),
        Some("Push GET https://example.com/go?"),
        "loaded in the submit event"
    );
}

/// HTML §4.10.23. The reset of an output gives a record, and the one of an input none.
#[test]
fn a_reset_that_is_not_canceled_resets_and_delivers_its_records() {
    for (output, records) in [("<output id=o><b>x</b></output>", vec![1]), ("", vec![])] {
        for button in [
            "<button type=reset id=b>B</button>",
            "<input type=reset id=b>",
        ] {
            let mut page = Page::new(&format!(
                "<form id=f><input id=i value=old>{output}{button}</form>"
            ));
            page.type_into("i", "typed");
            page.listener = |_, _| false;
            page.press();
            assert_eq!(page.fired, ["reset f"]);
            assert_eq!(page.value("i"), "typed");
            assert!(page.delivered.is_empty());

            page.listener = |_, _| true;
            page.press();
            assert_eq!(page.fired, ["reset f", "reset f"]);
            assert_eq!(page.value("i"), "old");
            assert_eq!(page.delivered, records);
            assert_eq!(page.request(), None);
        }
    }
}
