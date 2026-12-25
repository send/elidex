//! What a frame's document takes from the browsing context: its URL, its
//! referrer source and its top-level creation URL.

use std::rc::Rc;
use std::time::{Duration, Instant};

use elidex_ecs::{AboutBaseUrl, SrcdocReferrerSource, TopLevelCreationUrl};
use elidex_net::broker::NetworkHandle;
use elidex_plugin::SecurityOrigin;
use elidex_script_session::HostDriver;

use super::iframe::{self, IframeHandle};
use super::test_support::{
    build_test_content_state_with_url, capture_routes, eval, iframe_entity, probe_attr,
    probe_body_attr, serve_page, url,
};
use super::{event_loop, ContentState};
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::net_test_support::page_with_headers;

const PARENT: &str = "https://parent.example/dir/page?q#f";

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

/// A document whose requests, and those of its frames, `network` records and
/// refuses.
struct Parent {
    state: ContentState,
    network: Rc<NetworkHandle>,
    _browser: Browser,
}

impl Parent {
    /// A document at [`PARENT`].
    fn new(html: &str) -> Self {
        Self::at(PARENT, html)
    }

    fn at(page: &str, html: &str) -> Self {
        let (mut state, browser) = build_test_content_state_with_url(html, url(page));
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
    fn append(&mut self, id: &str, setup: &str) {
        self.eval(&format!(
            "{{ const f = document.createElement('iframe'); f.id = '{id}'; {setup}
                document.body.appendChild(f); }}"
        ));
        self.rescan();
    }

    fn rescan(&mut self) {
        iframe::rescan_iframes_by_diff(&mut self.state);
    }

    fn frame(&mut self, id: &str) -> &mut crate::PipelineResult {
        let element = super::test_support::entity(&self.state, id);
        match &mut self.state.iframes.get_mut(element).unwrap().handle {
            IframeHandle::InProcess(ip) => &mut ip.pipeline,
            IframeHandle::OutOfProcess(_) => panic!("expected an in-process frame"),
        }
    }

    /// The `Referer` header of each request that `script` in the frame `id`
    /// makes.
    fn referers_of(&mut self, id: &str, script: &str) -> Vec<Option<String>> {
        let _ = self.network.drain_recorded_requests();
        eval(self.frame(id), script);
        referers(&self.network)
    }
}

const FETCH_X: &str = "fetch('x').catch(() => {});";

/// The `Referer` header of each request that `network` got since the last call.
fn referers(network: &NetworkHandle) -> Vec<Option<String>> {
    network
        .drain_recorded_requests()
        .iter()
        .map(|request| {
            request
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("referer"))
                .map(|(_, value)| value.clone())
        })
        .collect()
}

fn top_level_creation_url_of(pipeline: &crate::PipelineResult) -> Option<url::Url> {
    pipeline
        .dom
        .world()
        .get::<&TopLevelCreationUrl>(pipeline.document)
        .ok()
        .map(|c| c.0.clone())
}

#[test]
fn a_navigation_of_a_frame_thread_carries_the_top_level_creation_url() {
    let top = url("https://top.example/");
    let target = url("https://child.example/next");
    let (mut state, _browser) =
        build_test_content_state_with_url("<p></p>", url("https://child.example/"));
    let frame = &mut state.pipeline;
    elidex_dom_api::set_top_level_creation_url(&mut frame.dom, frame.document, top.clone());
    let (_parent, child) = crate::ipc::channel_pair();
    // The first build fails, the second succeeds.
    for (network, fails) in [
        (
            Rc::new(NetworkHandle::mock_with_responses(Vec::new())),
            true,
        ),
        (page_with_headers(&target, &[], "<p></p>"), false),
    ] {
        iframe::thread::handle_navigate(
            frame,
            &target,
            crate::DocumentActivation::new(false),
            &child,
            &capture_routes().0,
            &SecurityOrigin::from_url(&url("https://parent.example/")),
            |url, viewport, grant, inputs| {
                crate::document_activation::build_url_with_handle(
                    url,
                    viewport,
                    grant,
                    inputs,
                    Rc::clone(&network),
                    std::sync::Arc::default(),
                )
            },
        );
        assert_eq!(frame.is_error_document(), fails);
        assert_eq!(top_level_creation_url_of(frame), Some(top.clone()));
    }
}

#[test]
fn an_error_document_has_the_top_level_creation_url_only() {
    let mut parent = Parent::new("<body></body>");
    parent.append("failed", "f.src = 'missing.html';");
    let frame = parent.frame("failed");
    assert!(frame.is_error_document());
    assert_eq!(
        frame.runtime.current_url(),
        Some(elidex_ecs::about_blank_url())
    );
    assert_eq!(top_level_creation_url_of(frame), Some(url(PARENT)));
    assert!(frame
        .dom
        .world()
        .get::<&AboutBaseUrl>(frame.document)
        .is_err());
    assert!(frame
        .dom
        .world()
        .get::<&SrcdocReferrerSource>(frame.document)
        .is_err());
}

/// `self.isSecureContext` of a worker that `frame` makes.
fn worker_secure_context(frame: &mut crate::PipelineResult) -> String {
    eval(
        frame,
        "globalThis.w = new Worker('data:text/javascript,postMessage(self.isSecureContext)');
         w.onmessage = e => document.body.setAttribute('data-r', String(e.data));",
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        frame.drain_worker_messages();
        if let Some(flag) = probe_body_attr(frame, "data-r") {
            return flag;
        }
        assert!(Instant::now() < deadline, "no answer from the worker");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_worker_of_a_frame_takes_the_secure_context_of_the_top_level() {
    for (page, secure) in [
        (PARENT, "true"),
        ("http://parent.example/dir/page", "false"),
    ] {
        let mut parent = Parent::at(page, "<body></body>");
        parent.append("a", "f.srcdoc = '<p></p>';");
        assert_eq!(worker_secure_context(parent.frame("a")), secure, "{page}");
    }
}

/// The frame runs in a thread, which delivers no worker message, so the flag is
/// read from `register`, which rejects where it is false and waits where it is
/// true.
#[test]
fn a_frame_in_a_thread_takes_the_secure_context_of_the_top_level() {
    const CHILD: &str = "<script>navigator.serviceWorker.register('sw.js')\
        .catch(e => parent.postMessage(e.name, '*'));</script>";
    let (mut state, _browser) = build_test_content_state_with_url(
        "<div id='log' data-seen=''></div><script>onmessage = e => \
         document.getElementById('log').setAttribute('data-seen', e.data);</script>",
        url("http://parent.example/"),
    );
    let child = url("https://other.example/");
    serve_page(&mut state, &child, CHILD);
    eval(
        &mut state.pipeline,
        "{ const f = document.createElement('iframe'); f.src = 'https://other.example/';
           document.body.appendChild(f); }",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let entry = state.iframes.get(iframe_entity(&state)).unwrap();
    assert!(matches!(entry.handle, IframeHandle::OutOfProcess(_)));

    let mut last_frame = Instant::now();
    let deadline = last_frame + Duration::from_secs(5);
    let mut seen = String::new();
    while seen.is_empty() && Instant::now() < deadline {
        assert!(event_loop::pump_turn(&mut state, &mut last_frame).is_continue());
        seen = probe_attr(&state.pipeline, "log", "data-seen").unwrap();
    }
    state.iframes.shutdown_all();
    assert_eq!(seen, "SecurityError");
}

/// A frame with an opaque origin and an `about:blank` frame send no `Referer`;
/// a `srcdoc` frame with its parent's origin does.
#[test]
fn an_opaque_origin_and_an_about_blank_url_give_no_referrer() {
    let mut parent = Parent::new("<body></body>");
    parent.append("plain", "f.srcdoc = '<p></p>';");
    parent.append(
        "sandboxed",
        "f.setAttribute('sandbox', 'allow-scripts'); f.srcdoc = '<p></p>';",
    );
    parent.append("blank", "");
    assert_eq!(
        parent.referers_of("plain", FETCH_X),
        [Some("https://parent.example/dir/page?q".to_owned())]
    );
    for id in ["sandboxed", "blank"] {
        assert_eq!(parent.referers_of(id, FETCH_X), [None], "{id}");
    }
}
