//! The about base URL of an `about:blank` frame (HTML §3.1.1): what its
//! document and its relative URLs take from the creator.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use elidex_plugin::SecurityOrigin;
use elidex_script_session::HostDriver;

use super::iframe::{self, IframeHandle};
use super::test_support::{build_test_content_state_with_url, entity, eval, probe_body_attr, url};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::net_test_support::{page_with_headers, sent_requests};

pub(super) const PARENT: &str = "https://parent.example/dir/page?q#f";

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

/// A document at [`PARENT`] whose requests, and those of its frames, `network`
/// records and refuses.
pub(super) struct Parent {
    pub(super) state: ContentState,
    network: Rc<NetworkHandle>,
    _browser: Browser,
}

impl Parent {
    pub(super) fn new(html: &str) -> Self {
        let (mut state, browser) = build_test_content_state_with_url(html, url(PARENT));
        let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
        state.pipeline.network_handle = Rc::clone(&network);
        Self {
            state,
            network,
            _browser: browser,
        }
    }

    fn eval(&mut self, script: &str) {
        eval(&mut self.state.pipeline, script);
    }

    /// Appends a frame `id`, running `setup` on the element `f` first, and
    /// loads it.
    pub(super) fn append(&mut self, id: &str, setup: &str) {
        self.eval(&format!(
            "{{ const f = document.createElement('iframe'); f.id = '{id}'; {setup}
                document.body.appendChild(f); }}"
        ));
        self.rescan();
    }

    fn rescan(&mut self) {
        iframe::rescan_iframes_by_diff(&mut self.state);
    }

    pub(super) fn frame(&mut self, id: &str) -> &mut crate::PipelineResult {
        let element = entity(&self.state, id);
        match &mut self.state.iframes.get_mut(element).unwrap().handle {
            IframeHandle::InProcess(ip) => &mut ip.pipeline,
            IframeHandle::OutOfProcess(_) => panic!("expected an in-process frame"),
        }
    }

    /// The value of `expression` in the frame `id`, as a string.
    pub(super) fn read(&mut self, id: &str, expression: &str) -> String {
        let frame = self.frame(id);
        eval(
            frame,
            &format!("document.body.setAttribute('data-r', String({expression}))"),
        );
        probe_body_attr(frame, "data-r").unwrap()
    }

    /// The requests that `script` in the frame `id` makes.
    fn requests_of(&mut self, id: &str, script: &str) -> Vec<String> {
        let _ = sent_requests(&self.network);
        eval(self.frame(id), script);
        sent_requests(&self.network)
    }
}

const FETCH_X: &str = "fetch('x').catch(() => {});";

/// Every reader of a base URL that a script has, with the input `x`.
const BASES: &str = "(() => {
    const a = document.createElement('a'); a.href = 'x';
    const source = new EventSource('x'); const sourceUrl = source.url; source.close();
    return [document.baseURI, a.href, new Request('x').url,
        Response.redirect('x').headers.get('location'), sourceUrl].join(' ');
})()";

/// What [`BASES`] reads in a frame of [`PARENT`].
fn on_the_parent() -> String {
    let x = "https://parent.example/dir/x";
    [PARENT, x, x, x, x].join(" ")
}

#[test]
fn a_blank_frame_parses_relative_urls_on_the_creator_base() {
    let mut parent = Parent::new("<body></body>");
    parent.append("none", "");
    parent.append("blank", "f.src = 'about:blank';");
    for id in ["none", "blank"] {
        assert_eq!(parent.read(id, BASES), on_the_parent(), "{id}");
        assert_eq!(
            parent.requests_of(id, FETCH_X),
            ["GET https://parent.example/dir/x"],
            "{id}"
        );
    }
}

#[test]
fn a_base_element_in_a_blank_frame_resolves_on_the_creator_base() {
    let mut parent = Parent::new("<body></body>");
    parent.append("a", "");
    eval(
        parent.frame("a"),
        "{ const b = document.createElement('base'); b.setAttribute('href', 'sub/');
         document.head.appendChild(b); }",
    );
    let sub = "https://parent.example/dir/sub/";
    assert_eq!(
        parent.read(
            "a",
            "[document.baseURI, document.querySelector('base').href].join(' ')"
        ),
        format!("{sub} {sub}")
    );
    assert_eq!(parent.requests_of("a", FETCH_X), [format!("GET {sub}x")]);

    eval(
        parent.frame("a"),
        "document.querySelector('base').remove();",
    );
    assert_eq!(parent.read("a", "document.baseURI"), PARENT);
    eval(
        parent.frame("a"),
        "{ const b = document.createElement('base'); b.setAttribute('href', 'other/');
         document.head.appendChild(b); }",
    );
    assert_eq!(
        parent.read("a", "document.baseURI"),
        "https://parent.example/dir/other/"
    );
    eval(
        parent.frame("a"),
        "document.querySelector('base').setAttribute('href', 'third/');",
    );
    assert_eq!(
        parent.read("a", "document.baseURI"),
        "https://parent.example/dir/third/"
    );
}

#[test]
fn a_frame_with_an_opaque_origin_still_has_the_creator_base() {
    let mut parent = Parent::new("<body></body>");
    parent.append("sandboxed", "f.setAttribute('sandbox', 'allow-scripts');");
    parent.append("credentialless", "f.setAttribute('credentialless', '');");
    for id in ["sandboxed", "credentialless"] {
        assert!(
            matches!(parent.frame(id).runtime.origin(), SecurityOrigin::Opaque(_)),
            "{id}"
        );
        assert_eq!(parent.read(id, BASES), on_the_parent(), "{id}");
    }
}

#[test]
fn a_frame_takes_the_url_that_push_state_gave_the_creator() {
    let mut parent = Parent::new("<body></body>");
    parent.eval("history.pushState(null, '', '/new/p');");
    parent.append("a", "");
    assert_eq!(
        parent.read("a", "document.baseURI"),
        "https://parent.example/new/p"
    );
}

#[test]
fn a_frame_keeps_its_base_when_the_creator_url_changes() {
    let mut parent = Parent::new("<body></body>");
    parent.append("a", "");
    parent.eval("history.pushState(null, '', '/new/p');");
    assert_eq!(
        parent.requests_of("a", FETCH_X),
        ["GET https://parent.example/dir/x"]
    );
}

/// The `src` of a lazy frame is parsed when the frame resumes. Changes with PR F
/// of `docs/plans/2026-12-window-load-waits.md`, which parses it when it is set.
#[test]
fn a_lazy_frame_reads_the_creator_base_when_it_resumes() {
    let mut parent = Parent::new("<body></body>");
    parent.append("a", "f.loading = 'lazy'; f.src = 'f.html';");
    assert!(sent_requests(&parent.network).is_empty());
    parent.eval("history.pushState(null, '', '/new/p');");
    parent.eval("document.getElementById('a').loading = 'eager';");
    parent.rescan();
    assert_eq!(
        sent_requests(&parent.network),
        ["GET https://parent.example/new/f.html"]
    );
}

#[test]
fn a_frame_takes_the_base_element_of_the_creator() {
    let mut parent = Parent::new("<head><base href='https://cdn.example/a/'></head><body></body>");
    parent.append("a", "");
    assert_eq!(
        parent.read("a", "document.baseURI"),
        "https://cdn.example/a/"
    );
    assert_eq!(
        parent.requests_of("a", FETCH_X),
        ["GET https://cdn.example/a/x"]
    );
    parent.append("b", "f.src = 'f.html';");
    assert_eq!(
        sent_requests(&parent.network),
        ["GET https://cdn.example/a/f.html"]
    );
}

/// A relative `<base href>` of a creator that was loaded from a URL is frozen
/// against that URL, and its frames take the result.
#[test]
fn a_creator_with_a_relative_base_hands_down_its_url() {
    let mut parent = Parent::new("<head><base href='sub/'></head><body></body>");
    parent.append("a", "");
    assert_eq!(
        parent.read("a", "document.baseURI"),
        "https://parent.example/dir/sub/"
    );
    parent.append("b", "f.src = 'f.html';");
    assert_eq!(
        sent_requests(&parent.network),
        ["GET https://parent.example/dir/sub/f.html"]
    );
}

#[test]
fn only_an_about_document_has_an_about_base_url() {
    let page = url("https://parent.example/dir/f.html");
    let mut parent = Parent::new("<body></body>");
    parent.state.pipeline.network_handle = page_with_headers(&page, &[], "<p></p>");
    parent.append("srcdoc", "f.srcdoc = '<p></p>';");
    parent.append("loaded", "f.src = 'f.html';");
    parent.append("failed", "f.src = 'missing.html';");
    assert!(parent.frame("failed").is_error_document());
    let frame = parent.frame("srcdoc");
    assert!(frame
        .dom
        .world()
        .get::<&elidex_ecs::AboutBaseUrl>(frame.document)
        .is_ok());
    for id in ["loaded", "failed"] {
        let frame = parent.frame(id);
        assert!(
            frame
                .dom
                .world()
                .get::<&elidex_ecs::AboutBaseUrl>(frame.document)
                .is_err(),
            "{id}"
        );
    }
}

#[test]
fn a_srcdoc_frame_has_its_base_in_the_first_cascade() {
    let mut parent = Parent::new("<body></body>");
    for (id, base, expected) in [
        ("a", "", "https://parent.example/dir/i.png"),
        (
            "b",
            "<base href=sub/>",
            "https://parent.example/dir/sub/i.png",
        ),
    ] {
        let html = format!(
            "{base}<body style=background-image:url(i.png)><script>\
             document.body.setAttribute(`data-first`, \
             getComputedStyle(document.body).getPropertyValue(`background-image`))</script>"
        );
        parent.append(id, &format!("f.srcdoc = '{html}';"));
        assert_eq!(
            probe_body_attr(parent.frame(id), "data-first"),
            Some(format!("url(\"{expected}\")"))
        );
    }
}

/// HTML §4.12.1.1: the `src` of a script is parsed at its element, and a failure is an
/// `error` event.
#[test]
fn a_script_of_a_srcdoc_frame_takes_the_base_of_its_time() {
    let mut parent = Parent::new("<head><base href=mailto:x></head><body></body>");
    for (id, scripts, expected) in [
        ("none", "<script src=s></script>", "1"),
        (
            "before",
            "<script src=s></script><base href=https://o.example/>",
            "1",
        ),
        (
            "after",
            "<base href=https://o.example/><script src=s></script>",
            "0",
        ),
    ] {
        let html = format!(
            "<body><script>var n = 0; addEventListener(`error`, () => {{ n++ }}, true)</script>\
             {scripts}"
        );
        parent.append(id, &format!("f.srcdoc = '{html}';"));
        let _ = parent.frame(id).pump_host_turn();
        assert_eq!(parent.read(id, "n"), expected, "{id}");
    }
}
